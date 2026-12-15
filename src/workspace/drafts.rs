use super::*;

// These views belong to the graph's lifetime, but never enter go list's file
// owners, import targets, reverse edges, or the set of importable packages.
#[derive(Default)]
pub(super) struct TestViews {
    internal: OnceLock<Box<Package>>,
    external: OnceLock<Box<Package>>,
}

impl Workspace {
    pub(crate) fn package_of_draft(&self, path: &Path, name: &str, test: bool) -> Option<&Package> {
        if test && !self.includes_tests() {
            return None;
        }
        let directory = path_key(path.parent()?);
        let group = self.group_scope_for_path(path);
        let local = |p: &&Package| {
            *p.directory == directory && group.is_none_or(|g| self.package_in_group(p, g))
        };
        let mut bases = self.navigation_packages().filter(local).filter(|p| {
            p.is_production()
                && (p.name() == name || test && name.strip_suffix("_test") == Some(p.name()))
                // The generated test main has the same Dir but lives in the Go build cache.
                && p.file_ids().iter().any(|&file| self.file_key_arc(file).parent() == Some(&directory))
        });
        let base = bases.next();
        if bases.next().is_some() {
            return None;
        }
        if !test {
            return base;
        }
        let mut variants = self.navigation_packages().filter(local).filter(|p| {
            p.name() == name
                && p.test_of().is_some_and(|tested| {
                    let internal = p.import_path() == tested;
                    (internal || p.import_path().strip_suffix("_test") == Some(tested))
                        && base.is_none_or(|base| {
                            p.for_test.as_deref() == Some(base.id())
                                && internal == (name == base.name())
                        })
                })
        });
        if let Some(variant) = variants.next() {
            return variants.next().is_none().then_some(variant);
        }

        let base = base?;
        let group = group.or_else(|| (base.groups.len() == 1).then(|| base.group_id()))?;
        let views = self.draft_tests.get_or_init(|| {
            (0..self.packages.len())
                .map(|_| TestViews::default())
                .collect()
        });
        let views = &views[base.number?.index()];
        let (slot, prefix) = if base.name() == name {
            (&views.internal, "draft-test")
        } else {
            (&views.external, "draft-xtest")
        };
        Some(slot.get_or_init(|| {
            let mut view = base.clone();
            view.number = None;
            view.groups = vec![group];
            view.id = format!("{prefix}:{}", base.id()).into();
            view.for_test = Some(base.id.clone());
            view.raw_for_test = Some(base.import_path.clone());
            if base.name() != name {
                view.name = name.into();
                view.import_path = format!("{}_test", base.import_path()).into();
                view.files = Box::default();
                view.import_map = Box::default();
                view.load_error = false;
            }
            view.raw_import_path = view.id.clone();
            Box::new(view)
        }))
    }

    pub(super) fn draft_test_by_id(&self, id: &str) -> Option<&Package> {
        let (kind, base) = id.split_once(':')?;
        let number = self.names.package(*self.names.ids.get(base)?)?;
        let views = &self.draft_tests.get()?[number.index()];
        match kind {
            "draft-test" => views.internal.get(),
            "draft-xtest" => views.external.get(),
            _ => None,
        }
        .map(Box::as_ref)
    }

    pub(super) fn include_draft_tests(&self, id: PackageId, affected: &mut HashSet<String>) {
        if let Some(views) = self.draft_tests.get() {
            let views = &views[id.index()];
            for view in [views.internal.get(), views.external.get()]
                .into_iter()
                .flatten()
            {
                affected.insert(view.id().to_owned());
            }
        }
    }
}

impl Package {
    pub(crate) fn draft_test_base(&self) -> Option<&Arc<str>> {
        self.for_test.as_ref().filter(|_| self.number.is_none())
    }

    pub(crate) fn ordinary_draft_owner(&self) -> Option<&Arc<str>> {
        self.for_test
            .as_ref()
            .filter(|_| self.test_of() == Some(self.import_path()))
    }

    // A test draft belongs to exactly one variant. Ordinary drafts are also
    // visible in the in-package test build of that production package.
    pub(crate) fn draft_owners(&self) -> impl Iterator<Item = &Arc<str>> {
        self.ordinary_draft_owner()
            .into_iter()
            .chain(std::iter::once(&self.id))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::test_support::TestProject;
    use serde_json::json;

    #[test]
    fn draft_test_selection_uses_the_scoped_build_and_remapped_production_id() {
        let project = TestProject::new();
        let dir = project.root.join("shared");
        let path = dir.join("draft_test.go");
        let mut listing = PackageListing::default();
        let mut scopes = Vec::new();
        for (i, root) in [&project.root, &dir].into_iter().enumerate() {
            let file = format!("selected{i}.go");
            let base =
                json!({"Dir":dir,"ImportPath":"example.test/foo","Name":"foo","GoFiles":[file]});
            let tests = json!({"Dir":dir,"ImportPath":"example.test/foo [example.test/foo.test]",
                "Name":"foo","ForTest":"example.test/foo","GoFiles":[file, "old_test.go"]});
            let records = format!("{base}\n{tests}");
            listing
                .add_group(root, read_packages(records.as_bytes()).unwrap(), None)
                .unwrap();
            scopes.push(GroupScope {
                folders: vec![path_key(root)],
                roots: Vec::new(),
            });
        }
        let graph = Workspace::from_listing(
            vec![path_key(&project.root)],
            scopes,
            listing,
            true,
            &GoEnvironment::capture(),
            SystemTime::now(),
            None,
        )
        .unwrap();
        let base = graph.package("1:example.test/foo").unwrap();
        let internal = graph.package_of_draft(&path, "foo", true).unwrap();
        let external = graph.package_of_draft(&path, "foo_test", true).unwrap();
        assert_eq!(internal.private_name_owner(), base.id());
        assert_eq!(internal.group_id(), 1);
        assert_eq!(external.group_id(), 1);
        assert_eq!(
            graph
                .resolve_import(external, "example.test/foo")
                .unwrap()
                .id(),
            base.id()
        );
        assert!(graph.package_files(external).next().is_none());
        assert!(graph.direct_importers(external).next().is_none());
        assert!(std::ptr::eq(
            external,
            graph.package(external.id()).unwrap()
        ));
    }

    #[test]
    fn ambiguous_test_drafts_do_not_fall_back_to_a_synthetic_package() {
        let project = TestProject::new();
        let path = project.root.join("draft_test.go");
        let base =
            json!({"Dir":project.root,"ImportPath":"foo","Name":"foo","GoFiles":["base.go"]});
        let tests = |id| {
            json!({"Dir":project.root,"ImportPath":id,"Name":"foo",
            "ForTest":"foo","GoFiles":["base.go","old_test.go"]})
        };
        let graph = Workspace::from_test_listing(
            std::slice::from_ref(&project.root),
            &format!(
                "{base}\n{}\n{}",
                tests("foo [foo.test]"),
                tests("foo [other.test]")
            ),
            true,
        );
        assert!(graph.package_of_draft(&path, "foo", true).is_none());
        assert!(graph.package_of_draft(&path, "foo_test", true).is_some());
        assert!(graph.package_of_draft(&path, "unrelated", true).is_none());
    }
}
