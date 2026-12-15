use super::*;
use lsp_types::FileChangeType;

const PRODUCT: &str = "
func reproduce() {
    var f float32 = 1
    var i = 10
    var r int
    r = i * (10 - f)
    println(r)
}
";

fn project(with_tests: bool) -> (TestProject, Engine) {
    let project = TestProject::new();
    project.write("go.mod", "module example.test/foo\n\ngo 1.24\n");
    project.write("foo.go", "package foo\nvar private, Exported int\n");
    if with_tests {
        project.write("old_test.go", "package foo\nvar oldInternal int\n");
        project.write(
            "outside_test.go",
            "package foo_test\nimport \"example.test/foo\"\nvar oldExternal = foo.Exported\n",
        );
    }
    let mut engine = Engine::new(project.root.clone());
    let graph = Workspace::load(&project.root, true).unwrap();
    assert!(engine.install_workspace(engine.workspace_load(), graph));
    (project, engine)
}

fn worker(engine: &mut Engine, path: &Path, stage: DiagnosticStage) -> DiagnosticReport {
    let key = current_key(engine, path);
    assert!(!key.partial);
    let report = engine
        .capture_diagnostics(path, key)
        .analyze_at_stage(stage, &AtomicBool::new(false))
        .unwrap()
        .unwrap();
    assert_eq!(report.diagnostic_stage, stage);
    assert_eq!(report.context_completeness, ContextCompleteness::Complete);
    report
}

fn clean(engine: &mut Engine, path: &Path) {
    let report = worker(engine, path, DiagnosticStage::Stage2);
    assert!(report.items.is_empty(), "{path:?}: {:#?}", report.items);
}

#[test]
fn test_drafts_check_operations_and_siblings_with_or_without_installed_variants() {
    for existing in [false, true] {
        let (project, mut engine) = project(existing);
        for (file, text) in [
            ("ordinary.go", "package foo\nvar Ordinary int\n"),
            ("peer_test.go", "package foo\nvar Internal int\n"),
            ("peer_ext_test.go", "package foo_test\nvar External int\n"),
        ] {
            engine
                .open(project.root.join(file), text.into(), 1)
                .unwrap();
        }
        for (file, header, sibling) in [
            (
                "new_test.go",
                "package foo\nvar _ = private + Ordinary + Internal\n",
                "oldInternal",
            ),
            (
                "new_ext_test.go",
                "package foo_test\nimport \"example.test/foo\"\nvar _ = foo.Exported + foo.Ordinary + External\n",
                "oldExternal",
            ),
        ] {
            let path = project.root.join(file);
            let disk = if existing {
                format!("var _ = {sibling}\n")
            } else {
                String::new()
            };
            let text = format!("{header}{disk}{PRODUCT}");
            engine.open(path.clone(), text.clone(), 1).unwrap();
            for version in [1, 3] {
                if version > 1 {
                    replace(&mut engine, &path, &text, version);
                }
                let report = worker(&mut engine, &path, DiagnosticStage::Stage2);
                assert_eq!(
                    report.items.len(),
                    1,
                    "{file} existing={existing}: {:#?}",
                    report.items
                );
                let item = item_at(&report, &text, TypeInvalidOperation, "i * (10", "*");
                assert!(item.message.contains("int") && item.message.contains("float32"));
                assert_eq!(report, worker(&mut engine, &path, DiagnosticStage::Stage2));
                let preview = worker(&mut engine, &path, DiagnosticStage::Stage1);
                assert!(preview.items.is_empty(), "{:#?}", preview.items);
                replace(
                    &mut engine,
                    &path,
                    &text.replace("10 - f", "10 - int(f)"),
                    version + 1,
                );
                clean(&mut engine, &path);
            }
        }
    }
}

#[test]
fn test_drafts_have_separate_names_and_imports() {
    for existing in [false, true] {
        let (project, mut engine) = project(existing);
        let inside = project.root.join("a_test.go");
        let outside = project.root.join("b_test.go");
        let internal = "package foo\nvar Internal int\nvar _ = External\n";
        let external = "package foo_test\nimport \"example.test/foo\"\nvar External int\nvar _ = private\nvar _ = Exported\nvar _ = Internal\nvar _ = foo.private\nvar _ = foo.Internal\n";
        engine.open(inside.clone(), internal.into(), 1).unwrap();
        engine.open(outside.clone(), external.into(), 1).unwrap();
        let report = worker(&mut engine, &outside, DiagnosticStage::Stage2);
        assert_eq!(report.items.len(), 5, "{:#?}", report.items);
        for name in ["private", "Exported", "Internal"] {
            item_at(
                &report,
                external,
                NameUnresolved,
                &format!("= {name}"),
                name,
            );
        }
        item_at(&report, external, NameUnexported, "foo.private", "private");
        item_at(
            &report,
            external,
            NameUnresolved,
            "foo.Internal",
            "Internal",
        );
        for stage in [DiagnosticStage::Stage2, DiagnosticStage::Stage1] {
            let report = worker(&mut engine, &inside, stage);
            assert_eq!(report.items.len(), 1, "{:#?}", report.items);
            item_at(&report, internal, NameUnresolved, "= External", "External");
        }
    }
}

#[test]
fn test_draft_membership_changes_only_refresh_the_affected_views() {
    for existing in [false, true] {
        let (project, mut engine) = project(existing);
        let production = project.root.join("foo.go");
        let ordinary = project.root.join("ordinary.go");
        let inside = project.root.join("inside_test.go");
        let outside = project.root.join("external_test.go");
        let draft = project.root.join("new_test.go");
        let main = "package foo\nvar private, Exported int\nvar _ = Ordinary\nvar _ = Moved\n";
        engine.open(production.clone(), main.into(), 1).unwrap();
        engine
            .open(
                ordinary.clone(),
                "package foo\nvar Ordinary int\n".into(),
                1,
            )
            .unwrap();
        engine
            .open(
                inside.clone(),
                "package foo\nvar _ = Moved + Ordinary + private\n".into(),
                1,
            )
            .unwrap();
        engine
            .open(
                outside.clone(),
                "package foo_test\nimport \"example.test/foo\"\nvar _ = Moved + foo.Ordinary\n"
                    .into(),
                1,
            )
            .unwrap();
        let initial = engine.diagnostics_report(&production).unwrap().0.clone();
        assert_eq!(initial.items.len(), 1);
        item_at(&initial, main, NameUnresolved, "= Moved", "Moved");
        let check = |engine: &mut Engine, visible: Option<&Path>| {
            let computations = engine.state.diagnostic_keys.borrow().computations();
            assert_eq!(engine.diagnostics_report(&production).unwrap().0, &initial);
            assert_eq!(
                engine.state.diagnostic_keys.borrow().computations(),
                computations
            );
            for path in [&production, &inside, &outside] {
                let expected = usize::from(visible != Some(path.as_path()));
                let cached = engine.diagnostics_report(path).unwrap().0.clone();
                assert_eq!(cached.items.len(), expected, "{path:?}: {:?}", cached.items);
                for stage in [DiagnosticStage::Stage2, DiagnosticStage::Stage1] {
                    let report = worker(engine, path, stage);
                    assert_eq!(report.items, cached.items, "{path:?}: {stage:?}");
                }
                let mut snapshot = engine.snapshot();
                let graph = snapshot.workspace().unwrap();
                let doc = snapshot.document(path).unwrap().unwrap();
                let package = snapshot.active_package(graph, doc.indexed()).unwrap();
                let mut resolver = snapshot.resolver(graph);
                assert_eq!(
                    resolver.has_symbol(package, "Moved").unwrap(),
                    expected == 0
                );
                assert_eq!(
                    resolver.has_symbol(package, "Ordinary").unwrap(),
                    path != &outside
                );
            }
        };
        check(&mut engine, None);
        let external_key = current_key(&mut engine, &outside);
        let captured = engine.capture_diagnostics(&outside, external_key.clone());
        let internal = "package foo\nvar Moved int\n";
        let external = "package foo_test\nvar Moved int\n";
        engine.open(draft.clone(), internal.into(), 1).unwrap();
        check(&mut engine, Some(&inside));
        assert_eq!(external_key, current_key(&mut engine, &outside));
        replace(&mut engine, &draft, "package foo\nvar Other int\n", 2);
        check(&mut engine, None);
        replace(&mut engine, &draft, internal, 3);
        check(&mut engine, Some(&inside));
        replace(&mut engine, &draft, external, 4);
        check(&mut engine, Some(&outside));
        assert_ne!(external_key, current_key(&mut engine, &outside));
        let old = captured.analyze(&AtomicBool::new(false)).unwrap().unwrap();
        assert_eq!(old.items.len(), 1);
        assert_eq!(old.snapshot, external_key);
        engine.close(&draft);
        check(&mut engine, None);
        engine.open(draft.clone(), internal.into(), 1).unwrap();
        check(&mut engine, Some(&inside));
        engine.close(&ordinary);
        for path in [&production, &inside] {
            let report = worker(&mut engine, path, DiagnosticStage::Stage2);
            assert!(
                report
                    .items
                    .iter()
                    .any(|item| item.message == "Undefined Ordinary")
            );
        }
    }
}

#[test]
fn saving_the_first_test_replaces_the_draft_without_changing_production() {
    for name in ["foo", "foo_test"] {
        let (project, mut engine) = project(false);
        let production = project.root.join("foo.go");
        let draft = project.root.join("new_test.go");
        let peer = project.root.join("peer_test.go");
        let initial = engine.diagnostics_report(&production).unwrap().0.clone();
        let source = format!("package {name}\nvar Shared int\n{PRODUCT}");
        engine.open(draft.clone(), source.clone(), 1).unwrap();
        engine
            .open(peer.clone(), format!("package {name}\nvar _ = Shared\n"), 1)
            .unwrap();
        let before = engine.diagnostics_report(&draft).unwrap().0.clone();
        assert_eq!(before.items.len(), 1);
        item_at(&before, &source, TypeInvalidOperation, "i *", "*");
        clean(&mut engine, &peer);
        let fixed = source.replace("10 - f", "10 - int(f)");
        replace(&mut engine, &draft, &fixed, 2);
        project.write("new_test.go", &fixed);
        engine.file_changed(&draft, FileChangeType::CREATED);
        assert!(current_key(&mut engine, &draft).partial);
        assert!(current_key(&mut engine, &peer).partial);
        assert_eq!(engine.diagnostics_report(&production).unwrap().0, &initial);
        assert!(engine.install_workspace(
            engine.workspace_load(),
            Workspace::load(&project.root, true).unwrap()
        ));
        assert_eq!(engine.diagnostics_report(&production).unwrap().0, &initial);
        for path in [&draft, &peer] {
            clean(&mut engine, path);
            let mut snapshot = engine.snapshot();
            let graph = snapshot.workspace().unwrap();
            let doc = snapshot.document(path).unwrap().unwrap();
            let package = snapshot.active_package(graph, doc.indexed()).unwrap();
            assert!(std::ptr::eq(
                package,
                graph.package_of_file(&draft).unwrap()
            ));
            let files = snapshot.resolver(graph).indexes.files(package).into_owned();
            assert_eq!(
                files
                    .iter()
                    .filter(|file| path_key(file) == path_key(&draft))
                    .count(),
                1
            );
        }
        engine.close(&draft);
        clean(&mut engine, &peer);
        clean(&mut engine, &draft);
    }
}

#[test]
fn test_drafts_wait_for_the_test_graph_and_reject_constrained_files() {
    let project = TestProject::new();
    project.write("sample.go", "package sample\n");
    let mut engine = Engine::new(project.root.clone());
    assert!(engine.install_workspace(
        engine.workspace_load(),
        project.workspace(&["sample.go"], false)
    ));
    let active = project.root.join("valid_test.go");
    engine
        .open(
            active.clone(),
            format!("package sample\nvar _ = Hidden\n{PRODUCT}"),
            1,
        )
        .unwrap();
    let (preview, load) = engine.diagnostics_report(&active).unwrap();
    assert_eq!(preview.context_completeness, ContextCompleteness::Partial);
    assert!(load.unwrap().include_tests);
    assert!(engine.install_workspace(
        engine.workspace_load(),
        project.workspace(&["sample.go"], true)
    ));
    let initial = current_key(&mut engine, &active);
    for (file, header) in [
        ("foo_linux_test.go", "package sample"),
        ("foo_linux_amd64_test.go", "package sample"),
        ("foo_amd64_test.go", "package sample"),
        (".hidden_test.go", "package sample"),
        ("_hidden_test.go", "package sample"),
        ("new_test.go", "//go:build custom\n\npackage sample"),
        ("legacy_test.go", "// +build custom\n\npackage sample"),
        ("cgo_test.go", "package sample\nimport \"C\""),
        ("other_test.go", "package unrelated"),
    ] {
        let path = project.root.join(file);
        engine
            .open(path.clone(), format!("{header}\nvar Hidden int\n"), 1)
            .unwrap();
        let mut snapshot = engine.snapshot();
        let doc = snapshot.document(&path).unwrap().unwrap();
        assert!(
            snapshot
                .active_package(snapshot.workspace().unwrap(), doc.indexed())
                .is_none(),
            "{file}"
        );
        assert_eq!(current_key(&mut engine, &active), initial);
    }
    let report = worker(&mut engine, &active, DiagnosticStage::Stage2);
    assert_eq!(report.items.len(), 2, "{:?}", report.items);
    assert_eq!(report.items[0].code, NameUnresolved);
    assert_eq!(report.items[1].code, TypeInvalidOperation);
}
