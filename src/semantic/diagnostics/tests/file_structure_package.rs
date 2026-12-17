use super::*;
use crate::semantic::{
    completion::render::package_name, inference_memo::without_memo, package_index::without_index,
};

const ORIGINAL: &str = "package main\n\npackage ugc";
const DUPLICATE: &str = "Expected declaration, found 'package'";
const BLANK: &str = "Invalid package name";
const LATE_IMPORT: &str = "Imports must appear before other declarations";
const NO_PACKAGE: &str = "Expected 'package', found 'EOF'";

fn main_workspace(project: &TestProject) -> Workspace {
    let listing = json!({
        "Dir": project.root, "ImportPath": "example.test/main", "Name": "main", "GoFiles": ["main.go"]
    });
    Workspace::from_test_listing(
        std::slice::from_ref(&project.root),
        &listing.to_string(),
        false,
    )
}

fn preview(engine: &mut Engine, path: &Path) -> DiagnosticReport {
    first_stage(engine, path, None, &mut HashSet::new())
}

fn syntax_items(report: &DiagnosticReport) -> Vec<&DiagnosticItem> {
    report
        .items
        .iter()
        .filter(|item| item.code == SyntaxError)
        .collect()
}

fn check_structure(text: &str, expected: &[(u32, u32, u32, &str)]) {
    let project = TestProject::new();
    let path = project.write("main.go", text);
    let mut engine = Engine::new(project.root.clone());
    engine.open(path.clone(), text.into(), 1).unwrap();
    let cold = preview(&mut engine, &path);
    assert_eq!(cold.context_completeness, ContextCompleteness::Partial);
    assert!(engine.install_workspace(engine.workspace_load(), main_workspace(&project)));
    let fast = preview(&mut engine, &path);
    let full = analyze_file(&mut engine, &path);
    assert_eq!(fast.diagnostic_stage, DiagnosticStage::Stage1);
    assert_eq!(full.diagnostic_stage, DiagnosticStage::Stage2);
    let errors = syntax_items(&full);
    assert_eq!(syntax_items(&cold), errors, "{text:?}");
    assert_eq!(syntax_items(&fast), errors, "{text:?}");
    assert_eq!(errors.len(), expected.len(), "{text:?}: {:#?}", full.items);
    for (item, &(line, start, end, message)) in errors.iter().zip(expected) {
        assert_eq!(item.severity, DiagnosticSeverity::Error);
        assert_eq!(item.source, "rs-gopls");
        assert_eq!(item.message, message, "{text:?}");
        assert_eq!(
            item.range,
            Range::new(Position::new(line, start), Position::new(line, end)),
            "{text:?}"
        );
    }
}

#[test]
fn repeated_clauses_are_independent_in_both_stages() {
    check_structure(ORIGINAL, &[(2, 0, 11, DUPLICATE)]);
    check_structure("package main\npackage main", &[(1, 0, 12, DUPLICATE)]);
    check_structure(
        "package main\npackage a\npackage b",
        &[(1, 0, 9, DUPLICATE), (2, 0, 9, DUPLICATE)],
    );
    check_structure(
        "package main; package a; package b;",
        &[(0, 14, 23, DUPLICATE), (0, 25, 34, DUPLICATE)],
    );
    check_structure(
        "package main\r\n\r\n/*🙂*/ package ugc\r\n",
        &[(2, 7, 18, DUPLICATE)],
    );
    for middle in [
        "import \"fmt\"",
        "func f() {}",
        "var v int",
        "type T int",
        "const c = 1",
        "func (t T) f() {}",
    ] {
        check_structure(
            &format!("package main\n{middle}\npackage ugc"),
            &[(2, 0, 11, DUPLICATE)],
        );
    }
}

#[test]
fn missing_and_misplaced_headers_recover_at_the_first_clause() {
    let missing_func = "Expected 'package', found 'func'";
    for text in [
        "func f() {}",
        "func f() {}\npackage main",
        "func f() {}\nfunc g() {}",
    ] {
        check_structure(text, &[(0, 0, 4, missing_func)]);
    }
    check_structure(
        "// comment\n/*🙂*/ func f() {}\npackage main\npackage ugc",
        &[(1, 7, 11, missing_func), (3, 0, 11, DUPLICATE)],
    );
    check_structure(
        "func f() {}\npackage _",
        &[(0, 0, 4, missing_func), (1, 8, 9, BLANK)],
    );
    check_structure(
        "import \"fmt\"",
        &[(0, 0, 6, "Expected 'package', found 'import'")],
    );
    check_structure("var x int", &[(0, 0, 3, "Expected 'package', found 'var'")]);
    check_structure(
        "// comment\nvar x int",
        &[(1, 0, 3, "Expected 'package', found 'var'")],
    );
    check_structure(
        "var x int\n",
        &[(0, 0, 3, "Expected 'package', found 'var'")],
    );
    check_structure(
        "type T int",
        &[(0, 0, 4, "Expected 'package', found 'type'")],
    );
    check_structure(
        "const n = 1",
        &[(0, 0, 5, "Expected 'package', found 'const'")],
    );
}

#[test]
fn empty_files_whitespace_comments_and_build_tags_start_at_zero() {
    check_structure("", &[(0, 0, 0, NO_PACKAGE)]);
    for text in [
        " \t\r\n",
        "// 注释🙂\n",
        "/* 注释 */",
        "//go:build linux\n\n",
        "\u{feff}//🙂",
        "\u{feff}",
    ] {
        check_structure(text, &[(0, 0, 1, NO_PACKAGE)]);
    }
    for text in [
        "",
        " \t\r\n",
        "// 注释🙂\n",
        "/* 注释 */",
        "//go:build linux\n\n",
        "\u{feff}",
    ] {
        check_structure(&format!("{text}package main"), &[]);
    }
}

#[test]
fn blank_names_and_import_order_have_token_ranges() {
    check_structure("package _", &[(0, 8, 9, BLANK)]);
    check_structure("package /*🙂*/ _", &[(0, 15, 16, BLANK)]);
    check_structure(
        "package main\npackage _",
        &[(1, 0, 9, DUPLICATE), (1, 8, 9, BLANK)],
    );
    for declaration in [
        "func f() {}",
        "func (t T) f() {}",
        "var v int",
        "type T int",
        "const c = 1",
    ] {
        check_structure(
            &format!("package main\n{declaration}\nimport \"fmt\""),
            &[(2, 0, 6, LATE_IMPORT)],
        );
    }
    check_structure(
        "package main\nfunc f() {}\n/*🙂*/ import (\n \"fmt\"\n)\nimport \"io\"",
        &[(2, 7, 13, LATE_IMPORT), (5, 0, 6, LATE_IMPORT)],
    );
}

#[test]
fn valid_file_with_comments_and_separate_import_groups_is_clean() {
    let project = TestProject::new();
    project.write("go.mod", "module example.test/main\n\ngo 1.24\n");
    let text = r#"//go:build windows || !windows

// Package main demonstrates imports. package ugc
package /*comment*/ main
import "fmt"
import (
    "strings"
)
func f() { fmt.Println(strings.TrimSpace("package ugc")) }
"#;
    let path = project.write("main.go", text);
    let mut engine = Engine::new(project.root.clone());
    let graph = Workspace::load(&project.root, false).unwrap();
    assert_eq!(graph.package_of_file(&path).unwrap().name(), "main");
    assert!(engine.install_workspace(engine.workspace_load(), graph));
    engine.open(path.clone(), text.into(), 1).unwrap();
    for report in [
        preview(&mut engine, &path),
        analyze_file(&mut engine, &path),
    ] {
        assert_eq!(report.context_completeness, ContextCompleteness::Complete);
        assert!(report.items.is_empty(), "{:#?}", report.items);
    }

    // Keep the real fmt import edge in the graph while editing the header.
    for (version, broken, keyword, message) in [
        (
            2,
            "package main\nimport \"fmt\"\npackage ugc",
            "package ugc",
            DUPLICATE,
        ),
        (
            3,
            "package main\nfunc f() {}\nimport \"fmt\"",
            "import",
            LATE_IMPORT,
        ),
    ] {
        replace(&mut engine, &path, broken, version);
        let fast = preview(&mut engine, &path);
        let full = analyze_file(&mut engine, &path);
        assert_eq!(syntax_items(&fast), syntax_items(&full));
        assert_eq!(full.items.len(), 2, "{:#?}", full.items);
        assert_eq!(
            item_at(&full, broken, SyntaxError, keyword, keyword).message,
            message
        );
        item_at(&full, broken, ImportUnused, "\"fmt\"", "\"fmt\"");
    }
    let fixed = "package main\nimport \"fmt\"\nfunc f() { fmt.Println() }\n";
    replace(&mut engine, &path, fixed, 4);
    assert!(preview(&mut engine, &path).items.is_empty());
    assert!(analyze_file(&mut engine, &path).items.is_empty());
}

#[test]
fn damaged_headers_do_not_duplicate_parser_errors() {
    let project = TestProject::new();
    let path = project.write("main.go", "package main\n");
    let mut engine = Engine::new(project.root.clone());
    assert!(engine.install_workspace(engine.workspace_load(), main_workspace(&project)));
    engine
        .open(path.clone(), "package main\n".into(), 1)
        .unwrap();
    for (i, text) in [
        "package main\npackage",
        "package",
        "package 123\n",
        "package @\nfunc f() {}",
        "package main\npackage @@ x",
    ]
    .into_iter()
    .enumerate()
    {
        replace(&mut engine, &path, text, i as i32 + 2);
        let report = analyze_file(&mut engine, &path);
        let errors = syntax_items(&report);
        assert_eq!(errors.len(), 1, "{text:?}: {errors:#?}");
        assert!(
            errors[0].message.starts_with("Unexpected"),
            "{text:?}: {errors:#?}"
        );
    }
}

#[test]
fn duplicate_and_damaged_body_preserve_checks_in_intact_functions() {
    let project = TestProject::new();
    let path = project.write("main.go", "package main\n");
    let mut engine = Engine::new(project.root.clone());
    assert!(engine.install_workspace(engine.workspace_load(), main_workspace(&project)));
    let text = "package main\npackage ugc\nfunc broken() { var x = }\n\
                func f() { _ = missing }\nfunc g() { f() }";
    engine.open(path.clone(), text.into(), 1).unwrap();
    let fast = preview(&mut engine, &path);
    let report = analyze_file(&mut engine, &path);
    assert_eq!(report.diagnostic_stage, DiagnosticStage::Stage2);
    assert_eq!(report.context_completeness, ContextCompleteness::Complete);
    assert_eq!(report.items.len(), 3, "{:#?}", report.items);
    let errors = syntax_items(&report);
    assert_eq!(syntax_items(&fast), errors);
    assert_eq!(errors.len(), 2, "{errors:#?}");
    assert_eq!(errors[0].message, DUPLICATE);
    assert_eq!(errors[1].range.start.line, 2);
    assert_eq!(errors[1].message, "Expected an identifier or expression");
    item_at(&report, text, NameUnresolved, "= missing", "missing");
}

#[test]
fn first_valid_name_controls_the_outline_completion_and_draft_membership() {
    let project = TestProject::new();
    project.write("main.go", "package main\n");
    let path = project.root.join("draft.go");
    let mut engine = Engine::new(project.root.clone());
    assert!(engine.install_workspace(engine.workspace_load(), main_workspace(&project)));
    for (i, (text, name, reliable)) in [
        ("package /*comment*/ main", Some("main"), true),
        ("package /*comment*/ main\npackage ugc", Some("main"), false),
        ("package _\npackage main", Some("main"), false),
        ("package ugc\npackage main", Some("ugc"), false),
        ("func f() {}\npackage main", Some("main"), false),
        ("func f() {}", None, false),
        ("// comment", None, false),
        ("", None, false),
    ]
    .into_iter()
    .enumerate()
    {
        if i == 0 {
            engine.open(path.clone(), text.into(), 1).unwrap();
        } else {
            replace(&mut engine, &path, text, i as i32 + 1);
        }
        let mut snapshot = engine.snapshot();
        let doc = snapshot.document(&path).unwrap().unwrap();
        assert_eq!(package_name(doc.indexed()), name, "{text}");
        assert_eq!(doc.outline().package.as_deref(), name, "{text}");
        let owner = snapshot.active_package(snapshot.workspace().unwrap(), doc.indexed());
        assert_eq!(
            owner.map(Package::name),
            name.filter(|&n| n == "main"),
            "{text}"
        );
        assert_eq!(
            has_reliable_package_scope(doc.root_node(), None).unwrap(),
            reliable,
            "{text}"
        );
        assert_eq!(
            doc.indexed().declaration_summary().is_some(),
            reliable,
            "{text}"
        );
    }
}

#[test]
fn valid_declarations_after_a_duplicate_are_still_checked_with_or_without_caches() {
    let project = TestProject::new();
    let path = project.write("main.go", "package main\n");
    let mut engine = Engine::new(project.root.clone());
    assert!(engine.install_workspace(engine.workspace_load(), main_workspace(&project)));
    let text = "package main\npackage ugc\nfunc f() { _ = missing }\nfunc g() { f() }";
    engine.open(path.clone(), text.into(), 1).unwrap();
    let fast = preview(&mut engine, &path);
    assert_eq!(fast.context_completeness, ContextCompleteness::Partial);
    assert_eq!(fast.items.len(), 1);
    let full = analyze_file(&mut engine, &path);
    assert_eq!(syntax_items(&fast), syntax_items(&full));
    assert_eq!(full.items.len(), 2, "{:#?}", full.items);
    item_at(&full, text, SyntaxError, "package ugc", "package ugc");
    item_at(&full, text, NameUnresolved, "= missing", "missing");
    assert_eq!(
        full,
        without_index(|| without_memo(|| analyze_file(&mut engine, &path)))
    );
    replace(&mut engine, &path, &text.replace("package ugc\n", ""), 2);
    let repaired = analyze_file(&mut engine, &path);
    assert_eq!(repaired.items.len(), 1);
    assert_eq!(repaired.items[0].code, NameUnresolved);
    replace(
        &mut engine,
        &path,
        "package main\npackage ugc\nfunc f() {}",
        3,
    );
    let restored = analyze_file(&mut engine, &path);
    assert_eq!(restored.items, fast.items);
}

#[test]
fn edits_undo_and_reopen_recompute_structure_without_stale_items() {
    let project = TestProject::new();
    let path = project.write("main.go", "package main\n");
    let mut engine = Engine::new(project.root.clone());
    assert!(engine.install_workspace(engine.workspace_load(), main_workspace(&project)));
    engine.open(path.clone(), ORIGINAL.into(), 1).unwrap();
    let opened = current_key(&mut engine, &path);
    let mut previous = None;
    for (i, (text, expected)) in [
        (ORIGINAL, vec![DUPLICATE]),
        ("package main\n", vec![]),
        (ORIGINAL, vec![DUPLICATE]),
        (
            "package main\npackage a\npackage b",
            vec![DUPLICATE, DUPLICATE],
        ),
        ("package main\npackage b", vec![DUPLICATE]),
        (
            "func f() {}\npackage main",
            vec!["Expected 'package', found 'func'"],
        ),
        ("package main\nfunc f() {}\n", vec![]),
        ("", vec![NO_PACKAGE]),
        ("package main\n", vec![]),
        ("", vec![NO_PACKAGE]),
        ("// comment\n", vec![NO_PACKAGE]),
        ("// comment\npackage main\n", vec![]),
        ("// comment\n", vec![NO_PACKAGE]),
    ]
    .into_iter()
    .enumerate()
    {
        if i != 0 {
            replace(&mut engine, &path, text, i as i32 + 1);
        }
        let fast = preview(&mut engine, &path);
        let full = engine.diagnostics_report(&path).unwrap().0.clone();
        assert_eq!(fast.items, full.items, "{text:?}");
        assert_eq!(
            full.items
                .iter()
                .map(|item| item.message.as_str())
                .collect::<Vec<_>>(),
            expected
        );
        assert_eq!(full, *engine.diagnostics_report(&path).unwrap().0);
        assert_ne!(previous.as_ref(), Some(&full.result_id));
        previous = Some(full.result_id);
    }
    engine.close(&path);
    engine
        .open(path.clone(), "package main\n".into(), 1)
        .unwrap();
    assert!(!current_key(&mut engine, &path).same_document(&opened));
    assert!(engine.diagnostics_report(&path).unwrap().0.items.is_empty());
}

#[test]
fn unrelated_structure_does_not_confirm_an_old_disk_parse_error() {
    let project = TestProject::new();
    let path = project.write("main.go", "package main\npackage 123\n");
    let listing = json!({
        "Dir":project.root, "ImportPath":"example.test/main", "Name":"main", "GoFiles":["main.go"],
        "Error":{"Err":"expected identifier, found 123","Pos":"main.go:2:9"},
        "DepsErrors":[{"Err":"dependency metadata unavailable"}, {"Err":"dep/bad.go:1:1: expected 'package', found 'EOF'"}]
    });
    let mut engine = Engine::new(project.root.clone());
    let graph = Workspace::from_test_listing(
        std::slice::from_ref(&project.root),
        &listing.to_string(),
        false,
    );
    assert!(engine.install_workspace(engine.workspace_load(), graph));
    let disk = analyze_file(&mut engine, &path);
    assert_eq!(
        disk.items
            .iter()
            .filter(|item| item.code == PackageLoad)
            .count(),
        3
    );
    // Even a duplicate at the exact go-list position cannot confirm a stale
    // parser error. A separate broken function must not confirm it either.
    for (i, (text, syntax_count)) in [
        ("package main\npackage ugc\n", 1),
        ("package main\npackage ugc\nfunc f() { var x = }", 2),
        ("package main\nfunc f() { var x = }", 1),
        ("package main\n", 0),
    ]
    .into_iter()
    .enumerate()
    {
        if i == 0 {
            engine.open(path.clone(), text.into(), 1).unwrap();
        } else {
            replace(&mut engine, &path, text, i as i32 + 1);
        }
        for report in [
            preview(&mut engine, &path),
            analyze_file(&mut engine, &path),
        ] {
            let loads = report
                .items
                .iter()
                .filter(|item| item.code == PackageLoad)
                .map(|item| item.message.as_str())
                .collect::<Vec<_>>();
            assert_eq!(
                loads,
                [
                    "dep/bad.go:1:1: expected 'package', found 'EOF'",
                    "dependency metadata unavailable"
                ],
                "{text}: {:#?}",
                report.items
            );
            assert_eq!(syntax_items(&report).len(), syntax_count);
        }
    }
}

#[test]
fn adjacent_parser_error_does_not_confirm_an_old_disk_position() {
    let project = TestProject::new();
    let path = project.write("main.go", "package 123\n");
    let listing = json!({
        "Dir":project.root, "ImportPath":"example.test/main", "Name":"main", "GoFiles":["main.go"],
        "Error":{"Err":"expected identifier, found 123","Pos":"main.go:1:9"}
    });
    let graph = Workspace::from_test_listing(
        std::slice::from_ref(&project.root),
        &listing.to_string(),
        false,
    );
    let mut engine = Engine::new(project.root.clone());
    assert!(engine.install_workspace(engine.workspace_load(), graph));
    let disk = analyze_file(&mut engine, &path);
    let position = item_at(&disk, "package 123\n", PackageLoad, "123", "1").range;
    let text = "package _@";
    engine.open(path.clone(), text.into(), 1).unwrap();
    for report in [
        preview(&mut engine, &path),
        analyze_file(&mut engine, &path),
    ] {
        let blank = item_at(&report, text, SyntaxError, "_", "_");
        assert_eq!(blank.message, BLANK);
        assert_eq!(blank.range, position);
        let parser = item_at(&report, text, SyntaxError, "@", "@");
        assert_eq!(parser.range.start, position.end);
        assert_eq!(report.items.len(), 2, "{:#?}", report.items);
    }
}

#[test]
fn structure_scan_honors_cancellation_on_a_clean_tree() {
    let project = TestProject::new();
    let path = project.write("main.go", ORIGINAL);
    let mut engine = Engine::new(project.root.clone());
    let mut snapshot = engine.snapshot();
    let doc = snapshot.document(&path).unwrap().unwrap();
    assert!(!doc.root_node().has_error());
    assert!(syntax::collect_syntax_diagnostics(&doc, Some(&AtomicBool::new(true))).is_err());
}
