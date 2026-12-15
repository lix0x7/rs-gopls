use std::env;
use std::fs;
use std::io::BufReader;
use std::path::PathBuf;
use std::process::{Child, ChildStdin, Command, Stdio};
use std::sync::mpsc::{self, Receiver};
use std::thread;
use std::time::{Duration, Instant};

use lsp_server::{Message, Notification, Request, Response};
use serde_json::{Value, json};
use url::Url;

#[path = "../src/test_support/directory.rs"]
mod test_directory;

const TIMEOUT: Duration = Duration::from_secs(30);
const BASE: &str = "package foo\nvar Production int\nvar _ = Production\n";
const PRODUCT: &str = "
func reproduce() {
    var f float32 = 1
    var i = 10
    var r int
    r = i * (10 - f)
    println(r)
}
";

struct Project(PathBuf);

impl Project {
    fn new(with_tests: bool) -> Self {
        let project = Self(test_directory::create_test_directory("rs-gopls-expression"));
        project.write("go.mod", "module example.test/foo\n\ngo 1.24\n");
        project.write("base.go", BASE);
        if with_tests {
            project.write("old_test.go", "package foo\nvar OldInternal int\n");
            project.write("outside_test.go", "package foo_test\nvar OldExternal int\n");
        }
        project
    }

    fn write(&self, file: &str, text: &str) {
        fs::write(self.0.join(file), text).unwrap();
    }

    fn uri(&self, file: &str) -> String {
        Url::from_file_path(self.0.join(file)).unwrap().into()
    }
}

impl Drop for Project {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum Mode {
    Pull,
    Refresh,
    Push,
}

struct Client {
    child: Child,
    input: ChildStdin,
    messages: Receiver<Message>,
    id: i32,
}

impl Client {
    fn start(project: &Project, mode: Mode) -> Self {
        let mut command = Command::new(env!("CARGO_BIN_EXE_rs-gopls"));
        let gate = project.0.join("_gate");
        if gate.exists() {
            let path = env::var_os("PATH").unwrap();
            let paths = std::iter::once(gate).chain(env::split_paths(&path));
            command
                .env("PATH", env::join_paths(paths).unwrap())
                .env("RS_GOPLS_TEST_PATH", path);
        }
        let mut child = command
            .current_dir(&project.0)
            .env_remove("RS_GOPLS_LOG_FILE")
            .env_remove("RS_GOPLS_COMPLETION_PROFILE")
            .env("GO111MODULE", "on")
            .env("GOENV", "off")
            .env("GOWORK", "off")
            .env("GOPROXY", "off")
            .env("GOFLAGS", "")
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .spawn()
            .unwrap();
        let input = child.stdin.take().unwrap();
        let mut output = BufReader::new(child.stdout.take().unwrap());
        let (sender, messages) = mpsc::channel();
        thread::spawn(move || {
            while let Some(message) = Message::read(&mut output).unwrap() {
                if sender.send(message).is_err() {
                    break;
                }
            }
        });
        let mut client = Self {
            child,
            input,
            messages,
            id: 0,
        };
        // Advertise Push even in Pull mode to exercise capability precedence.
        let mut caps = json!({"textDocument": {"publishDiagnostics": {"versionSupport": true}}});
        if mode != Mode::Push {
            caps["textDocument"]["diagnostic"] = json!({});
            caps["workspace"] = json!({"diagnostics": {"refreshSupport": mode == Mode::Refresh}});
        }
        let root = Url::from_directory_path(&project.0).unwrap();
        let result = client.request(
            "initialize",
            json!({
                "rootUri": root.as_str(),
                "workspaceFolders": [{"uri": root.as_str(), "name": "foo"}],
                "capabilities": caps,
            }),
        );
        let provider = &result["capabilities"]["diagnosticProvider"];
        if mode != Mode::Push {
            assert_eq!(provider["identifier"], "rs-gopls");
            assert_eq!(provider["interFileDependencies"], true);
        }
        client.notify("initialized", json!({}));
        client
    }

    fn send(&mut self, message: impl Into<Message>) {
        message.into().write(&mut self.input).unwrap();
    }

    fn next(&self) -> Message {
        self.messages
            .recv_timeout(TIMEOUT)
            .expect("expected LSP message")
    }

    fn request(&mut self, method: &str, params: Value) -> Value {
        self.id += 1;
        self.send(Request::new(self.id.into(), method.into(), params));
        // Never discard unexpected publications, including during shutdown.
        match self.next() {
            Message::Response(reply) => {
                assert_eq!(reply.id, self.id.into());
                assert!(reply.error.is_none(), "{method}: {:?}", reply.error);
                reply.result.unwrap_or(Value::Null)
            }
            other => panic!("unexpected message during {method}: {other:?}"),
        }
    }

    fn notify(&mut self, method: &str, params: Value) {
        self.send(Notification::new(method.into(), params));
    }

    fn open(&mut self, uri: &str, text: &str) {
        self.notify(
            "textDocument/didOpen",
            json!({"textDocument": {
                "uri": uri, "languageId": "go", "version": 1, "text": text,
            }}),
        );
    }

    fn change(&mut self, uri: &str, version: i32, text: &str) {
        self.notify(
            "textDocument/didChange",
            json!({
                "textDocument": {"uri": uri, "version": version},
                "contentChanges": [{"text": text}],
            }),
        );
    }

    fn close(&mut self, uri: &str) {
        self.notify(
            "textDocument/didClose",
            json!({"textDocument": {"uri": uri}}),
        );
    }

    fn pull(&mut self, uri: &str, previous: Option<&str>) -> Value {
        let mut params = json!({"textDocument": {"uri": uri}});
        if let Some(id) = previous {
            params["previousResultId"] = json!(id);
        }
        self.request("textDocument/diagnostic", params)
    }

    fn unchanged(&mut self, uri: &str, id: &str) {
        assert_eq!(
            self.pull(uri, Some(id)),
            json!({"kind": "unchanged", "resultId": id})
        );
    }

    fn full(&mut self, uri: &str, previous: Option<&str>, column: Option<u32>) -> String {
        let report = self.pull(uri, previous);
        assert_eq!(report["kind"], "full", "{report}");
        let id = report["resultId"].as_str().unwrap();
        assert!(!id.is_empty());
        assert_ne!(Some(id), previous);
        assert_items(&report["items"], column);
        self.unchanged(uri, id);
        id.to_owned()
    }

    fn publication(&self, uri: &str, version: Option<i32>) -> Value {
        let message = self.next();
        let Message::Notification(notification) = message else {
            panic!("expected a diagnostic publication, got {message:?}");
        };
        assert_eq!(notification.method, "textDocument/publishDiagnostics");
        let params = notification.params;
        assert_eq!(params["uri"], uri);
        assert_eq!(params["version"], json!(version), "{params}");
        params["diagnostics"].clone()
    }

    fn push_error(&self, uri: &str, version: i32, column: u32) {
        let mut items = self.publication(uri, Some(version));
        if items == json!([]) {
            // A fast preview can precede the same version's semantic result.
            items = self.publication(uri, Some(version));
        }
        assert_items(&items, Some(column));
    }

    fn finish(mut self) {
        self.request("shutdown", Value::Null);
        self.notify("exit", Value::Null);
        let deadline = Instant::now() + TIMEOUT;
        loop {
            if let Some(status) = self.child.try_wait().unwrap() {
                assert!(status.success(), "server exited with {status}");
                break;
            }
            assert!(Instant::now() < deadline, "server did not exit");
            thread::sleep(Duration::from_millis(5));
        }
        assert!(matches!(
            self.messages.recv_timeout(TIMEOUT),
            Err(mpsc::RecvTimeoutError::Disconnected)
        ));
    }
}

impl Drop for Client {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

fn assert_items(items: &Value, column: Option<u32>) {
    let Some(column) = column else {
        assert_eq!(items, &json!([]));
        return;
    };
    assert_eq!(items.as_array().unwrap().len(), 1, "{items}");
    let item = &items[0];
    assert_eq!(item["source"], "rs-gopls");
    assert_eq!(item["severity"], 1);
    assert_eq!(item["code"], "type.invalid_operation");
    let message = item["message"].as_str().unwrap();
    assert!(
        message.contains("int") && message.contains("float32"),
        "{message}"
    );
    assert_eq!(
        item["range"],
        json!({
            "start": {"line": 6, "character": column},
            "end": {"line": 6, "character": column + 1},
        })
    );
}

fn matrix(mode: Mode) {
    for (file, package, with_tests) in [
        ("sample.go", "foo", false),
        ("sample_test.go", "foo", false),
        ("sample_test.go", "foo_test", false),
        ("draft.go", "foo", false),
        ("draft_test.go", "foo", true),
        ("draft_test.go", "foo_test", true),
        ("draft_test.go", "foo", false),
        ("draft_test.go", "foo_test", false),
    ] {
        eprintln!("{mode:?} {file} package {package}, existing siblings={with_tests}");
        let project = Project::new(with_tests);
        let uri = project.uri(file);
        let mut text = format!("package {package}\n{PRODUCT}");
        let mut column = 10;
        if file == "sample.go" {
            text = text.replace("r = i", "/*🙂*/ r = i").replace('\n', "\r\n");
            column = 17;
        }
        let fixed = text.replace("10 - f", "10 - int(f)");
        let saved = file.starts_with("sample");
        if saved {
            project.write(file, &text);
        }
        let mut client = Client::start(&project, mode);
        client.open(&uri, &text);
        if mode == Mode::Pull {
            let original = client.full(&uri, None, Some(column));
            client.change(&uri, 2, &fixed);
            let clean = client.full(&uri, Some(&original), None);
            client.change(&uri, 3, &text);
            let undone = client.full(&uri, Some(&clean), Some(column));
            client.close(&uri);
            // Clients with inter-file dependencies can pull once more on
            // close. Only the saved source still exists at that point.
            let closed = client.full(&uri, Some(&undone), saved.then_some(column));
            if !saved {
                client.open(&uri, &text);
                client.full(&uri, Some(&closed), Some(column));
                client.close(&uri);
            }
        } else {
            client.push_error(&uri, 1, column);
            client.change(&uri, 2, &fixed);
            client.change(&uri, 1, &text); // An out-of-order edit must not undo the fix.
            assert_items(&client.publication(&uri, Some(2)), None);
            // Equal empty preview and final reports are deduplicated. Quickfix
            // discovery with an empty context waits for Stage 2 before undo.
            let point = json!({"line": 6, "character": column});
            let actions = client.request(
                "textDocument/codeAction",
                json!({
                    "textDocument": {"uri": uri},
                    "range": {"start": point, "end": point},
                    "context": {"diagnostics": [], "only": ["quickfix"]},
                }),
            );
            assert_eq!(actions, json!([]));
            client.change(&uri, 3, &text);
            client.push_error(&uri, 3, column);
            client.close(&uri);
            assert_items(&client.publication(&uri, None), None);
        }
        client.finish();
        assert_eq!(project.0.join(file).exists(), saved);
    }
}

#[test]
fn pull_existing_and_unsaved_files() {
    matrix(Mode::Pull);
}

#[test]
fn push_existing_and_unsaved_files() {
    matrix(Mode::Push);
}

#[test]
fn test_drafts_leave_production_diagnostics_and_completions_unchanged() {
    for with_tests in [false, true] {
        let project = Project::new(with_tests);
        let base = project.uri("base.go");
        let draft = project.uri("draft_test.go");
        let mut client = Client::start(&project, Mode::Pull);
        client.open(&base, BASE);
        let id = client.full(&base, None, None);
        let check_production = |client: &mut Client| {
            client.unchanged(&base, &id);
            // Complete after "Pro" in "var _ = Production".
            let items = client.request(
                "textDocument/completion",
                json!({
                    "textDocument": {"uri": base}, "position": {"line": 2, "character": 11},
                }),
            );
            let labels: Vec<_> = items
                .as_array()
                .unwrap()
                .iter()
                .filter_map(|item| item["label"].as_str())
                .filter(|name| name.starts_with("Production"))
                .collect();
            assert_eq!(labels, ["Production"]);
        };
        check_production(&mut client);
        for package in ["foo", "foo_test"] {
            let text = format!("package {package}\n{PRODUCT}var ProductionTestOnly int\n");
            client.open(&draft, &text);
            let error = client.full(&draft, None, Some(10));
            check_production(&mut client);
            let edited = text
                .replace("10 - f", "10 - int(f)")
                .replace("TestOnly", "Edited");
            client.change(&draft, 2, &edited);
            client.full(&draft, Some(&error), None);
            check_production(&mut client);
            client.close(&draft);
            check_production(&mut client);
        }
        assert_eq!(client.full(&base, None, None), id);
        client.close(&base);
        client.finish();
        assert!(!project.0.join("draft_test.go").exists());
    }
}

// Like PausedGoList in tools/lsp_harness.py, hold the real package load
// until the client sees a preview. No assumptions about go list latency.
fn install_go_list_gate(project: &Project) {
    let gate = project.0.join("_gate");
    fs::create_dir(&gate).unwrap();
    project.write(
        "_gate/relay.go",
        r#"package main
import ("os"; "os/exec"; "path/filepath"; "time")
func main() {
    if len(os.Args) > 1 && os.Args[1] == "list" {
        exe, err := os.Executable()
        if err != nil { panic(err) }
        hold := filepath.Join(filepath.Dir(exe), "hold")
        deadline := time.Now().Add(30*time.Second)
        for {
            if _, err := os.Stat(hold); os.IsNotExist(err) { break }
            if time.Now().After(deadline) { panic("go list was not released") }
            time.Sleep(10*time.Millisecond)
        }
    }
    os.Setenv("PATH", os.Getenv("RS_GOPLS_TEST_PATH"))
    cmd := exec.Command("go", os.Args[1:]...)
    cmd.Stdin, cmd.Stdout, cmd.Stderr = os.Stdin, os.Stdout, os.Stderr
    if err := cmd.Run(); err != nil { panic(err) }
}
"#,
    );
    let status = Command::new("go")
        .current_dir(&gate)
        .env("GOWORK", "off")
        .env("GOFLAGS", "")
        .args([
            "build",
            "-o",
            &format!("go{}", env::consts::EXE_SUFFIX),
            "relay.go",
        ])
        .status()
        .unwrap();
    assert!(status.success());
}

#[test]
fn cold_graph_replaces_the_same_version_preview_via_refresh_or_push() {
    let project = Project::new(false);
    install_go_list_gate(&project);
    let uri = project.uri("draft_test.go");
    let text = format!("package foo_test\n{PRODUCT}");
    for mode in [Mode::Refresh, Mode::Push] {
        project.write("_gate/hold", "");
        let mut client = Client::start(&project, mode);
        client.open(&uri, &text);
        let preview = if mode == Mode::Refresh {
            Some(client.full(&uri, None, None))
        } else {
            assert_items(&client.publication(&uri, Some(1)), None);
            None
        };
        fs::remove_file(project.0.join("_gate/hold")).unwrap();
        if let Some(preview) = preview {
            let message = client.next();
            let Message::Request(refresh) = message else {
                panic!("expected diagnostic refresh, got {message:?}");
            };
            assert_eq!(refresh.method, "workspace/diagnostic/refresh");
            assert!(refresh.params.is_null());
            client.send(Response::new_ok(refresh.id, Value::Null));
            client.full(&uri, Some(&preview), Some(10));
        } else {
            assert_items(&client.publication(&uri, Some(1)), Some(10));
        }
        client.close(&uri);
        if mode == Mode::Push {
            assert_items(&client.publication(&uri, None), None);
        }
        client.finish();
    }
}
