use std::collections::HashMap;

use lasso::Spur;

use crate::ast::{self, PathIdent};
use crate::interner;
use crate::recode::id_vec::Id;
use crate::recode::id_vec::IdVec;
use crate::recode::module_tree::ModuleId;
use crate::recode::ty::{ProcDef, Ty};

use super::module_tree::ModuleKind;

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

    pub fn insert_proc(&mut self, name: Spur, id: Id<ProcDef>, visibility: ast::Visibility) {
        self.procs.insert(name, (id, visibility));
    }

    /// Look up a proc's visibility by name.
    /// Returns `None` if the name is not in the local namespace.
    #[must_use]
    pub fn lookup_proc_visibility(&self, name: Spur) -> Option<ast::Visibility> {
        self.procs.get(&name).map(|(_, vis)| *vis)
    }

    pub fn insert_import(&mut self, module: ModuleId<'prog>, kind: ImportKind<'prog>) -> bool {
        if self.imports.contains_key(&module) {
            return false;
        }
        self.imports.insert(module, kind);
        true
    }

    // ── Local-only lookups ──────────────────────────────

    /// Local only — does NOT consult imports.
    /// Used for duplicate detection during declare.
    #[must_use]
    pub fn lookup_type(&self, name: Spur) -> Option<&Ty> {
        self.types.get(&name)
    }

    #[must_use]
    pub fn lookup_proc(&self, name: Spur) -> Option<&Id<ProcDef>> {
        self.procs.get(&name).map(|(id, _)| id)
    }

    // ── Path resolution (returns Option) ────────────────

    /// Resolve a type path with import fallback.
    /// 1 segment → local, then import fallback
    /// N segments → walk tree for first N-1, last segment in target module
    #[must_use]
    pub fn lookup_type_path(
        &self,
        path: &PathIdent,
        modules: &IdVec<ModuleKind<'prog>>,
        root_id: ModuleId<'prog>,
    ) -> Option<Ty> {
        let segs = &path.segments;
        match segs.len() {
            0 => None,
            1 => {
                let name = segs[0].name;
                self.types.get(&name).copied()
                    .or_else(|| self.lookup_type_imports(name, modules))
            }
            _ => {
                let mut current = root_id;
                for seg in &segs[..segs.len() - 1] {
                    let ModuleKind::Folder(ref folder) = modules[current] else {
                        return None;
                    };
                    current = *folder.children.get(&seg.name)?;
                }
                let ModuleKind::File(ref file) = modules[current] else {
                    return None;
                };
                file.namespace
                    .lookup_type_imports(segs[segs.len() - 1].name, modules)
            }
        }
    }

    #[must_use]
    pub fn lookup_proc_path(
        &self,
        path: &PathIdent,
        modules: &IdVec<ModuleKind<'prog>>,
        root_id: ModuleId<'prog>,
    ) -> Option<Id<ProcDef>> {
        let segs = &path.segments;
        match segs.len() {
            0 => None,
            1 => {
                let name = segs[0].name;
                self.procs.get(&name).map(|(id, _)| *id)
                    .or_else(|| self.lookup_proc_imports(name, modules))
            }
            _ => {
                let mut current = root_id;
                for seg in &segs[..segs.len() - 1] {
                    let ModuleKind::Folder(ref folder) = modules[current] else {
                        return None;
                    };
                    current = *folder.children.get(&seg.name)?;
                }
                let ModuleKind::File(ref file) = modules[current] else {
                    return None;
                };
                file.namespace
                    .lookup_proc(segs[segs.len() - 1].name)
                    .copied()
            }
        }
    }

    // ── Unified resolution (returns Ty::Error on failure) ─

    /// Resolve a type path. Returns `Ty::Error` if not found.
    #[must_use]
    pub fn resolve_type(
        &self,
        path: &PathIdent,
        modules: &IdVec<ModuleKind<'prog>>,
        root_id: ModuleId<'prog>,
    ) -> Ty {
        self.lookup_type_path(path, modules, root_id)
            .unwrap_or(Ty::Error)
    }

    /// Resolve a type by bare name. Returns `Ty::Error` if not found.
    #[must_use]
    pub fn resolve_type_name(
        &self,
        name: Spur,
        modules: &IdVec<ModuleKind<'prog>>,
    ) -> Ty {
        self.types.get(&name).copied()
            .or_else(|| self.lookup_type_imports(name, modules))
            .unwrap_or(Ty::Error)
    }

    /// Resolve a proc path. Returns `None` if not found.
    #[must_use]
    pub fn resolve_proc(
        &self,
        path: &PathIdent,
        modules: &IdVec<ModuleKind<'prog>>,
        root_id: ModuleId<'prog>,
    ) -> Option<Id<ProcDef>> {
        self.lookup_proc_path(path, modules, root_id)
    }

    /// Resolve a proc by bare name. Returns `None` if not found.
    #[must_use]
    pub fn resolve_proc_name(
        &self,
        name: Spur,
        modules: &IdVec<ModuleKind<'prog>>,
    ) -> Option<Id<ProcDef>> {
        self.procs.get(&name).map(|(id, _)| *id)
            .or_else(|| self.lookup_proc_imports(name, modules))
    }

    // ── Import fallback (private) ────────────────────────

    fn lookup_type_imports(
        &self,
        name: Spur,
        modules: &IdVec<ModuleKind<'prog>>,
    ) -> Option<Ty> {
        for (mod_id, kind) in &self.imports {
            let ModuleKind::File(ref file) = modules[*mod_id] else {
                continue;
            };
            let found = match kind {
                ImportKind::Wildcard => file.namespace.types.contains_key(&name),
                ImportKind::Selected(names) => names.contains(&name),
            };
            if found
                && let Some(ty) = file.namespace.types.get(&name)
            {
                return Some(*ty);
            }
        }
        None
    }

    fn lookup_proc_imports(
        &self,
        name: Spur,
        modules: &IdVec<ModuleKind<'prog>>,
    ) -> Option<Id<ProcDef>> {
        for (mod_id, kind) in &self.imports {
            let ModuleKind::File(ref file) = modules[*mod_id] else {
                continue;
            };
            let found = match kind {
                ImportKind::Wildcard => file.namespace.procs.get(&name)
                    .map(|(_, vis)| *vis == ast::Visibility::Public)
                    .unwrap_or(false),
                ImportKind::Selected(names) => names.contains(&name),
            };
            if found
                && let Some((id, _)) = file.namespace.procs.get(&name)
            {
                return Some(*id);
            }
        }
        None
    }
}
