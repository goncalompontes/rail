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
                            return Some(*id);
                        }
                    }
                    ImportKind::Selected(names) => {
                        if names.contains(&name) {
                            if let Some(id) = imported.namespace.lookup_proc(name) {
                                return Some(*id);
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
                    // Resolve the remaining path inside that module
                    let remaining = PathIdent {
                        segments: &path.segments[1..],
                        span: path.span,
                        id: path.segments[1].id,
                    };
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
                    ImportKind::Selected(_names) => {
                        if let Some(ty) = imported.namespace.lookup_type(name) {
                            return Some(ty);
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
