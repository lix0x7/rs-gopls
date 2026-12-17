use serde_json::{Value, json};

mod support;
use support::{Client, Mode, Project};

const ORIGINAL: &str = "package foo

func f() {
	a := ReturnTwo()
	_ = a
	a[0] = 1
}

func ReturnTwo() (uint32, uint32) {
	return 0, 0
}
";

fn assert_report(items: &Value, count: usize, column: u32) {
    let items = items.as_array().unwrap();
    assert_eq!(items.len(), count, "{items:#?}");
    let expected = [
        (
            "assignment.count_mismatch",
            "Assignment count mismatch: 1 = 2",
            3,
            16,
        ),
        (
            "type.invalid_index",
            "Invalid operation: 'a[0]' (type 'uint32' does not support indexing)",
            5,
            1,
        ),
        ("assign.not_assignable", "Cannot assign to a[0]", 5, 4),
    ];
    for (item, (code, message, line, width)) in items.iter().zip(&expected[3 - count..]) {
        assert_eq!(item["source"], "rs-gopls");
        assert_eq!(item["severity"], 1);
        assert_eq!(item["code"], *code);
        assert_eq!(item["message"], *message);
        assert_eq!(
            item["range"],
            json!({
                "start": {"line": line, "character": column},
                "end": {"line": line, "character": column + width},
            })
        );
    }
}

fn matrix(mode: Mode) {
    for file in ["sample.go", "sample_test.go", "draft.go", "draft_test.go"] {
        let project = Project::new(false);
        let uri = project.uri(file);
        let saved = file.starts_with("sample");
        let (text, column) = if file == "draft_test.go" {
            (
                ORIGINAL.replace("\ta", "\t/*🙂*/ a").replace('\n', "\r\n"),
                8,
            )
        } else {
            (ORIGINAL.to_owned(), 1)
        };
        if saved {
            project.write(file, &text);
        }
        let pair = text.replace("a :=", "a, _ :=");
        let fixed = pair.replace("a[0] = 1", "a = 1");
        let mut client = Client::start(&project, mode);
        let mut previous = None;
        for (version, source, count) in [
            (1, &text, 3),
            (2, &pair, 2),
            (3, &fixed, 0),
            (4, &pair, 2),
            (5, &text, 3),
        ] {
            if version == 1 {
                client.open(&uri, source);
            } else {
                client.change(&uri, version, source);
            }
            if mode == Mode::Pull {
                let report = client.pull(&uri, previous.as_deref());
                assert_eq!(report["kind"], "full", "{report}");
                let id = report["resultId"].as_str().unwrap();
                assert!(!id.is_empty());
                assert_ne!(previous.as_deref(), Some(id));
                assert_report(&report["items"], count, column);
                client.unchanged(&uri, id);
                previous = Some(id.to_owned());
            } else {
                let mut items = client.publication(&uri, Some(version));
                if items == json!([]) && count > 0 {
                    items = client.publication(&uri, Some(version));
                }
                assert_report(&items, count, column);
                if count == 0 {
                    // Wait for a completed semantic report before undoing an
                    // edit whose empty preview may equal the final result.
                    let point = json!({"line": 5, "character": column});
                    let actions = client.request(
                        "textDocument/codeAction",
                        json!({
                            "textDocument": {"uri": uri},
                            "range": {"start": point, "end": point},
                            "context": {"diagnostics": [], "only": ["quickfix"]},
                        }),
                    );
                    assert_eq!(actions, json!([]));
                }
            }
        }
        client.close(&uri);
        if mode == Mode::Pull {
            let closed = client.pull(&uri, previous.as_deref());
            assert_eq!(closed["kind"], "full", "{closed}");
            assert_report(&closed["items"], if saved { 3 } else { 0 }, column);
            client.unchanged(&uri, closed["resultId"].as_str().unwrap());
        } else {
            assert_report(&client.publication(&uri, None), 0, column);
        }
        client.finish();
        assert_eq!(project.0.join(file).exists(), saved);
    }
}

#[test]
fn pull_saved_and_draft_files() {
    matrix(Mode::Pull);
}

#[test]
fn push_saved_and_draft_files() {
    matrix(Mode::Push);
}
