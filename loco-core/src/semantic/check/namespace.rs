//! Namespace — module-level symbol tables for types, procs, and imports.
use std::collections::HashMap;

use lasso::Spur;

use crate::parser::ast::{self, PathIdent};
use crate::shared::interner;
use crate::semantic::check::module_tree::{ModuleId, ModuleKind};
use crate::core::id::Id;
use crate::core::id_vec::IdVec;
use crate::semantic::ir::ty::{ProcDef, Ty};

#[derive(Debug)]
pub struct Namespace<'prog> {
    types: HashMap<Spur, Ty>,
    procs: HashMap<Spur, (Id<ProcDef>, ast::Visibility)>,
    imports: HashMap<ModuleId<'prog>, ImportKind<'prog>>,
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

    pub fn insert_import(&mut self, module_id: ModuleId<'prog>, kind: ImportKind<'prog>) {
        self.imports.insert(module_id, kind);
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
            for (imported_id, kind) in &self.imports {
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
            // Multi-segment: first segment is the imported module name
            let module_name = segments[0];
            // Find which import maps to this name
            for (imported_id, _kind) in &self.imports {
                let ModuleKind::File(imported) = &modules[*imported_id] else {
                    continue;
                };
                // Check if imported module's file stem matches module_name
                let stem = imported
                    .rel_path
                    .file_stem()
                    .map(|s| s.to_string_lossy().to_string())
                    .unwrap_or_default();
                if interner::resolve(module_name) == stem {
                    let remaining = PathIdent {
                        segments: &path.segments[1..],
                        span: path.span,
                        id: path.segments[1].id,
                    };
                    // Direct qualified call (`module::proc()`) — check
                    // visibility here explicitly, since the single-segment
                    // branch below is also used for genuinely-local
                    // same-module lookups (where Private is fine) and
                    // can't tell the two contexts apart on its own.
                    if remaining.segments.len() == 1 {
                        let name = remaining.segments[0].name;
                        return imported.namespace.lookup_proc(name).copied().filter(|_| {
                            imported.namespace.lookup_proc_visibility(name)
                                != Some(ast::Visibility::Private)
                        });
                    }
                    return imported
                        .namespace
                        .resolve_proc(&remaining, modules, root_id);
                }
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
            for (imported_id, kind) in &self.imports {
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
            Ok(_) => panic!("private proc `helper::secret` should not be callable via a qualified path"),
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
        dir.write_file("helper.rail", "pub composite OnlyThis {}\npub composite NotSelected {}\n");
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
