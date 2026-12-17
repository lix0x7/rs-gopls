use serde_json::{Value, json};

mod support;
use support::{Client, Mode, Project};

fn assert_report(items: &Value, duplicate: bool, column: u32) {
    if !duplicate {
        assert_eq!(items, &json!([]));
        return;
    }
    assert_eq!(items.as_array().unwrap().len(), 1, "{items:#?}");
    let error = &items[0];
    assert_eq!(error["source"], "rs-gopls");
    assert_eq!(error["severity"], 1);
    assert_eq!(error["code"], "syntax.error");
    assert_eq!(error["message"], "Expected declaration, found 'package'");
    assert_eq!(
        error["range"],
        json!({
            "start": {"line": 2, "character": column},
            "end": {"line": 2, "character": column + 11}
        })
    );
}

fn matrix(mode: Mode) {
    for (original, fixed, column) in [
        ("package main\n\npackage ugc", "package main\n\n", 0),
        (
            "package main\r\n\r\n/*🙂*/ package ugc\r\n",
            "package main\r\n\r\n/*🙂*/ \r\n",
            7,
        ),
    ] {
        for (file, saved) in [("sample.go", true), ("draft.go", false)] {
            let project = Project::new(false);
            project.write("base.go", "package main\nfunc main() {}\n");
            if saved {
                project.write(file, original);
            }
            let uri = project.uri(file);
            let mut client = Client::start(&project, mode);
            let mut previous = None;
            for (version, text, duplicate) in
                [(1, original, true), (2, fixed, false), (3, original, true)]
            {
                if version == 1 {
                    client.open(&uri, text);
                } else {
                    client.change(&uri, version, text);
                }
                if mode == Mode::Pull {
                    let report = client.pull(&uri, previous.as_deref());
                    assert_eq!(report["kind"], "full", "{report}");
                    let id = report["resultId"].as_str().unwrap();
                    assert!(!id.is_empty());
                    assert_ne!(previous.as_deref(), Some(id));
                    assert_report(&report["items"], duplicate, column);
                    client.unchanged(&uri, id);
                    previous = Some(id.to_owned());
                } else {
                    assert_report(&client.publication(&uri, Some(version)), duplicate, column);
                }
            }
            client.close(&uri);
            if mode == Mode::Pull {
                let report = client.pull(&uri, previous.as_deref());
                assert_eq!(report["kind"], "full", "{report}");
                assert_report(&report["items"], saved, column);
                client.unchanged(&uri, report["resultId"].as_str().unwrap());
            } else {
                assert_report(&client.publication(&uri, None), false, column);
            }
            client.finish();
            assert_eq!(project.0.join(file).exists(), saved);
        }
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
