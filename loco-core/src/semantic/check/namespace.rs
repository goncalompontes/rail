//! Namespace — module-level symbol tables for types, procs, and imports.
use std::collections::HashMap;

use lasso::Spur;

use crate::core::id::Id;
use crate::core::id_vec::IdVec;
use crate::parser::ast::{self, PathIdent};
use crate::semantic::check::module_tree::{ModuleId, ModuleKind};
use crate::semantic::ir::ty::{ProcDef, Ty};
use crate::shared::interner;

#[derive(Debug)]
pub struct Namespace<'prog> {
    types: HashMap<Spur, Ty>,
    procs: HashMap<Spur, (Id<ProcDef>, ast::Visibility)>,
    /// Keyed by the imported module's `ModuleId`; the `Spur` is the name
    /// the import was bound under (the last segment of the import path,
    /// e.g. `sub` for `import sub` or `import sub::*`). A `File` module
    /// self-identifies via `rel_path`'s stem, but a `Folder` module has no
    /// path of its own — this is the only way to know what name a folder
    /// import was referenced by, needed for qualified calls into it
    /// (`sub::helper::bar()`).
    imports: HashMap<ModuleId<'prog>, (Spur, ImportKind<'prog>)>,
}

#[derive(Debug, Clone, Copy)]
pub enum ImportKind<'prog> {
    Wildcard,
    Selected(&'prog [Spur]),
}

impl<'prog> Namespace<'prog> {
    #[must_use]
    pub fn builtins() -> [(Spur, Ty); 6] {
        [
            (interner::intern("Float"), Ty::Float),
            (interner::intern("Bool"), Ty::Bool),
            (interner::intern("Int"), Ty::Int),
            (interner::intern("String"), Ty::String),
            (interner::intern("Char"), Ty::Char),
            (interner::intern("Unit"), Ty::Unit),
        ]
    }

    #[must_use]
    pub fn with_builtins() -> Self {
        Self {
            imports: HashMap::new(),
            types: HashMap::from(Self::builtins()),
            procs: HashMap::new(),
        }
    }

    pub fn insert_type(&mut self, name: Spur, ty: Ty) {
        self.types.insert(name, ty);
    }

    pub fn lookup_type(&self, name: Spur) -> Option<Ty> {
        self.types.get(&name).copied()
    }

    pub fn insert_proc(&mut self, name: Spur, id: Id<ProcDef>, vis: ast::Visibility) {
        self.procs.insert(name, (id, vis));
    }

    pub fn lookup_proc(&self, name: Spur) -> Option<&Id<ProcDef>> {
        self.procs.get(&name).map(|(id, _)| id)
    }

    pub fn lookup_proc_visibility(&self, name: Spur) -> Option<ast::Visibility> {
        self.procs.get(&name).map(|(_, vis)| *vis)
    }

    /// Binds `module_id` to `name` in this namespace's import table.
    ///
    /// Returns `Some(existing_module_id)` if `name` is already bound to a
    /// *different* module — the caller is responsible for turning this
    /// into a diagnostic. Re-binding the same `module_id` under the same
    /// `name` is not a collision and always succeeds silently.
    pub fn insert_import(
        &mut self,
        module_id: ModuleId<'prog>,
        name: Spur,
        kind: ImportKind<'prog>,
    ) -> Option<ModuleId<'prog>> {
        if let Some(existing_id) = self
            .imports
            .iter()
            .find_map(|(id, (n, _))| (*n == name && *id != module_id).then_some(*id))
        {
            return Some(existing_id);
        }
        self.imports.insert(module_id, (name, kind));
        None
    }

    /// Resolve a possibly multi-segment path to a proc ID.
    /// - Single segment: check local names, then imported names
    /// - Multi-segment: walk the import tree
    pub fn resolve_proc(
        &self,
        path: &PathIdent<'prog>,
        modules: &IdVec<ModuleKind<'prog>>,
        root_id: ModuleId<'prog>,
    ) -> Option<Id<ProcDef>> {
        let segments: Vec<Spur> = path.segments.iter().map(|s| s.name).collect();
        if segments.len() == 1 {
            let name = segments[0];
            // Check local procs first
            if let Some(id) = self.lookup_proc(name) {
                return Some(*id);
            }
            // Then check each import
            for (imported_id, (_bound_name, kind)) in &self.imports {
                let ModuleKind::File(imported) = &modules[*imported_id] else {
                    continue;
                };
                match kind {
                    ImportKind::Wildcard => {
                        if let Some(id) = imported.namespace.lookup_proc(name) {
                            if imported.namespace.lookup_proc_visibility(name)
                                != Some(ast::Visibility::Private)
                            {
                                return Some(*id);
                            }
                        }
                    }
                    ImportKind::Selected(names) => {
                        if names.contains(&name) {
                            if let Some(id) = imported.namespace.lookup_proc(name) {
                                if imported.namespace.lookup_proc_visibility(name)
                                    != Some(ast::Visibility::Private)
                                {
                                    return Some(*id);
                                }
                            }
                        }
                    }
                }
            }
            None
        } else if segments.len() >= 2 {
            // Multi-segment: first segment is the name the import was
            // bound under — could be a `File` (module re-export chains)
            // or a `Folder` (a directory of `.rail` files), so descend via
            // the shared `resolve_through_module` helper, which handles
            // both and recurses to arbitrary depth.
            let module_name = segments[0];
            for (imported_id, (bound_name, _kind)) in &self.imports {
                if *bound_name != module_name {
                    continue;
                }
                let remaining = PathIdent {
                    segments: &path.segments[1..],
                    span: path.span,
                    id: path.segments[1].id,
                };
                return resolve_through_module(*imported_id, &remaining, modules, root_id);
            }
            None
        } else {
            None
        }
    }

    /// Resolve a path to a type, used during definition (type annotations).
    pub fn lookup_type_path(
        &self,
        path: &PathIdent<'prog>,
        modules: &IdVec<ModuleKind<'prog>>,
        root_id: ModuleId<'prog>,
    ) -> Option<Ty> {
        let segments: Vec<Spur> = path.segments.iter().map(|s| s.name).collect();
        if segments.len() == 1 {
            let name = segments[0];
            if let Some(ty) = self.lookup_type(name) {
                return Some(ty);
            }
            // Check imports
            for (imported_id, (_bound_name, kind)) in &self.imports {
                let ModuleKind::File(imported) = &modules[*imported_id] else {
                    continue;
                };
                match kind {
                    ImportKind::Wildcard => {
                        if let Some(ty) = imported.namespace.lookup_type(name) {
                            return Some(ty);
                        }
                    }
                    ImportKind::Selected(names) => {
                        if names.contains(&name) {
                            if let Some(ty) = imported.namespace.lookup_type(name) {
                                return Some(ty);
                            }
                        }
                    }
                }
            }
            None
        } else {
            let _module_name = segments[0];
            // Multi-segment type resolution would go here (future)
            None
        }
    }
}

/// Resolve `remaining` (a path with its first, module-selecting segment
/// already peeled off) starting from `module_id`. Handles both `File`
/// modules (bottoms out directly, or recurses through the file's own
/// imports for re-export chains) and `Folder` modules (peels one more
/// segment via `children` and recurses) — this is what lets a qualified
/// call reach into an imported folder's contents
/// (`sub::helper::bar()`, `sub::helper::deeper::bar()`, ...) to arbitrary
/// depth: each step consumes exactly one path segment, so recursion always
/// terminates.
fn resolve_through_module<'prog>(
    module_id: ModuleId<'prog>,
    remaining: &PathIdent<'prog>,
    modules: &IdVec<ModuleKind<'prog>>,
    root_id: ModuleId<'prog>,
) -> Option<Id<ProcDef>> {
    match &modules[module_id] {
        ModuleKind::File(imported) => {
            if remaining.segments.len() == 1 {
                // Direct qualified call (`module::proc()`) — check
                // visibility here explicitly, since a same-module local
                // lookup (where Private is fine) can't be distinguished
                // from an external qualified access any other way.
                let name = remaining.segments[0].name;
                imported.namespace.lookup_proc(name).copied().filter(|_| {
                    imported.namespace.lookup_proc_visibility(name)
                        != Some(ast::Visibility::Private)
                })
            } else {
                // Imports are never transitive: a qualified path may not
                // continue past a `File` import into *that file's own*
                // imports (§2.6) — only the file's own items are exposed.
                // `Folder` nesting below is unrelated and unaffected: it
                // consumes path segments to reach real files/subfolders,
                // it never re-exports another module's imports.
                None
            }
        }
        ModuleKind::Folder(folder) => {
            let next_name = remaining.segments[0].name;
            let next_id = *folder.children.get(&next_name)?;
            if remaining.segments.len() == 1 {
                // e.g. `sub::helper` with no further segment — a module
                // reference, not a proc call.
                None
            } else {
                let next_remaining = PathIdent {
                    segments: &remaining.segments[1..],
                    span: remaining.span,
                    id: remaining.segments[1].id,
                };
                resolve_through_module(next_id, &next_remaining, modules, root_id)
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use crate::semantic::env::Env;
    use bumpalo::Bump;
    use std::path::Path;
    use std::sync::atomic::{AtomicU32, Ordering};

    static TEST_DIR_COUNTER: AtomicU32 = AtomicU32::new(0);

    struct TestDir {
        path: std::path::PathBuf,
    }

    impl TestDir {
        fn new() -> Self {
            let n = TEST_DIR_COUNTER.fetch_add(1, Ordering::Relaxed);
            let path = std::env::temp_dir().join(format!("rail_namespace_{n}"));
            std::fs::create_dir_all(&path)
                .unwrap_or_else(|e| panic!("failed to create temp dir {path:?}: {e}"));
            Self { path }
        }

        fn write_file(&self, name: &str, source: &str) {
            let file = self.path.join(name);
            std::fs::write(&file, source)
                .unwrap_or_else(|e| panic!("failed to write {file:?}: {e}"));
        }

        fn path(&self) -> &Path {
            &self.path
        }
    }

    impl Drop for TestDir {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.path);
        }
    }

    /// §2.13 regression: a qualified call must be able to reach into a
    /// folder import's contents (`sub::helper::bar()`, `sub` being a
    /// directory of `.rail` files, not a single file) — previously
    /// silently unresolvable no matter how the target was imported.
    #[test]
    fn qualified_call_through_folder_import_resolves() {
        let dir = TestDir::new();
        std::fs::create_dir_all(dir.path().join("sub"))
            .unwrap_or_else(|e| panic!("failed to create sub dir: {e}"));
        std::fs::write(dir.path().join("sub/helper.rail"), "pub proc bar() {}\n")
            .unwrap_or_else(|e| panic!("failed to write sub/helper.rail: {e}"));
        dir.write_file(
            "test.rail",
            "import sub\n\nproc f() {\n    sub::helper::bar();\n}\n",
        );

        let arena = Bump::new();
        Env::build(dir.path(), &arena).unwrap_or_else(|diags| {
            panic!(
                "sub::helper::bar() should resolve through the folder import, got: {:?}",
                diags.iter().map(|d| &d.message).collect::<Vec<_>>()
            );
        });
    }

    /// §2.14 regression: two distinct modules bound under the same last
    /// path segment (`a::sub` and `b::sub`, both bind to `sub`) must be
    /// rejected at import-resolution time rather than nondeterministically
    /// picking one via `HashMap` iteration order.
    #[test]
    fn duplicate_import_binding_name_rejected() {
        let dir = TestDir::new();
        std::fs::create_dir_all(dir.path().join("a"))
            .unwrap_or_else(|e| panic!("failed to create a dir: {e}"));
        std::fs::create_dir_all(dir.path().join("b"))
            .unwrap_or_else(|e| panic!("failed to create b dir: {e}"));
        std::fs::write(dir.path().join("a/sub.rail"), "pub proc foo() {}\n")
            .unwrap_or_else(|e| panic!("failed to write a/sub.rail: {e}"));
        std::fs::write(dir.path().join("b/sub.rail"), "pub proc bar() {}\n")
            .unwrap_or_else(|e| panic!("failed to write b/sub.rail: {e}"));
        dir.write_file(
            "test.rail",
            "import a::sub\nimport b::sub\n\nproc f() {\n    sub::foo();\n}\n",
        );

        let arena = Bump::new();
        let diags = match Env::build(dir.path(), &arena) {
            Ok(_) => panic!(
                "importing two different modules under the same bound name \
                 `sub` should be rejected"
            ),
            Err(diags) => diags,
        };
        assert!(
            diags.iter().any(|d| d.message.contains("sub")),
            "expected a diagnostic mentioning the colliding name `sub`, got: {:?}",
            diags.iter().map(|d| &d.message).collect::<Vec<_>>()
        );
    }

    /// §2.6 regression: qualified-path resolution must never be
    /// transitive. A imports B, B imports C — a path from A qualified
    /// through B must not continue into C's contents, even though B
    /// itself can see `c::baz()` directly.
    #[test]
    fn qualified_path_through_file_import_is_not_transitive() {
        let dir = TestDir::new();
        dir.write_file("c.rail", "pub proc baz() {}\n");
        dir.write_file("b.rail", "import c\npub proc bar() { c::baz(); }\n");
        dir.write_file("test.rail", "import b\n\nproc f() {\n    b::c::baz();\n}\n");

        let arena = Bump::new();
        let diags = match Env::build(dir.path(), &arena) {
            Ok(_) => panic!(
                "b::c::baz() should NOT resolve — imports are not transitive, \
                 `b` importing `c` must not re-export `c` to `b`'s own importers"
            ),
            Err(diags) => diags,
        };
        assert!(
            diags
                .iter()
                .any(|d| d.message.contains('b') || d.message.contains("baz")),
            "expected an unresolved-name diagnostic, got: {diags:#?}"
        );
    }

    /// §2.5 regression: a `Private` proc must be unreachable through a
    /// wildcard import.
    #[test]
    fn wildcard_import_does_not_expose_private_proc() {
        let dir = TestDir::new();
        dir.write_file("helper.rail", "proc secret() {}\npub proc bar() {}\n");
        dir.write_file(
            "test.rail",
            "import helper::*\n\nproc f() {\n    secret();\n}\n",
        );

        let arena = Bump::new();
        let diags = match Env::build(dir.path(), &arena) {
            Ok(_) => panic!("private proc `secret` should not be callable via wildcard import"),
            Err(diags) => diags,
        };
        assert!(
            diags.iter().any(|d| d.message.contains("secret")),
            "expected an unresolved-name diagnostic for `secret`, got: {diags:#?}"
        );
    }

    /// §2.5 regression: a `Private` proc must be unreachable through a
    /// qualified path, even when the target module was imported wholesale.
    #[test]
    fn qualified_path_does_not_expose_private_proc() {
        let dir = TestDir::new();
        dir.write_file("helper.rail", "proc secret() {}\npub proc bar() {}\n");
        dir.write_file(
            "test.rail",
            "import helper::*\n\nproc f() {\n    helper::secret();\n}\n",
        );

        let arena = Bump::new();
        let diags = match Env::build(dir.path(), &arena) {
            Ok(_) => {
                panic!("private proc `helper::secret` should not be callable via a qualified path")
            }
            Err(diags) => diags,
        };
        // resolve.rs's fallback diagnostic names the path's first segment
        // (`helper`), not the specific unresolved proc — this is the
        // pre-existing error-message convention, not part of this fix.
        assert!(
            diags.iter().any(|d| d.message.contains("helper")),
            "expected an unresolved-name diagnostic, got: {diags:#?}"
        );
    }

    /// §2.4 regression: `import helper::{OnlyThis}` must not also expose
    /// `helper`'s other types — only the explicitly selected name(s).
    #[test]
    fn selected_type_import_does_not_leak_other_types() {
        let dir = TestDir::new();
        dir.write_file(
            "helper.rail",
            "pub composite OnlyThis {}\npub composite NotSelected {}\n",
        );
        dir.write_file(
            "test.rail",
            "import helper::{OnlyThis}\n\nproc f(x: NotSelected) {}\n",
        );

        let arena = Bump::new();
        let diags = match Env::build(dir.path(), &arena) {
            Ok(_) => panic!("NotSelected should not resolve — it wasn't imported"),
            Err(diags) => diags,
        };
        assert!(
            diags.iter().any(|d| d.message.contains("NotSelected")),
            "expected an unknown-type diagnostic for NotSelected, got: {diags:#?}"
        );
    }
}
