use std::collections::HashMap;
use std::path::Path;

use lasso::Spur;

use crate::ast::PathIdent;
use crate::parser::NodeId;
use crate::recode::id_vec::{Id, IdVec};
use crate::recode::module_tree::{ModuleId, ModuleKind};
use crate::recode::namespace::Namespace;
use crate::recode::store::DefStore;
use crate::recode::ty::{BindDef, BindId, ProcDef, Ty};

/// Per-module context for the type checker.
///
/// Wraps access to the store, the current module's namespace, and
/// the binding resolution map. All name lookups automatically fall
/// back to imports.
///
/// Constructed by splitting the borrow on `Env` — see
/// `TypeChecker::check_module` for an example.
pub struct ModuleCtx<'a, 'prog> {
    store: &'a mut DefStore,
    modules: &'a IdVec<ModuleKind<'prog>>,
    namespace: &'a Namespace<'prog>,
    binds: &'a HashMap<NodeId, BindId>,
    root_id: ModuleId<'prog>,
    pub rel_path: &'a Path,
}

impl<'a, 'prog> ModuleCtx<'a, 'prog> {
    pub fn new(
        store: &'a mut DefStore,
        modules: &'a IdVec<ModuleKind<'prog>>,
        namespace: &'a Namespace<'prog>,
        binds: &'a HashMap<NodeId, BindId>,
        root_id: ModuleId<'prog>,
        rel_path: &'a Path,
    ) -> Self {
        Self {
            store,
            modules,
            namespace,
            binds,
            root_id,
            rel_path,
        }
    }

    // ── Binding access ──────────────────────────────────

    /// Look up a binding's type by its use-site `NodeId`.
    /// Returns `None` if the slot is empty (not yet inferred) or if
    /// the `NodeId` doesn't map to a known binding.
    #[must_use]
    pub fn try_bind(&self, node_id: NodeId) -> Option<Ty> {
        let bind_id = self.binds.get(&node_id)?;
        self.store.try_bind(*bind_id)
    }

    /// Write an inferred type back into the store for a binding.
    /// If the `NodeId` doesn't map to a known binding, this is a no-op.
    pub fn define_bind(&mut self, node_id: NodeId, ty: Ty) {
        if let Some(&bind_id) = self.binds.get(&node_id) {
            self.store.define_bind(&bind_id, BindDef(ty));
        }
    }

    // ── Name resolution ─────────────────────────────────

    /// Resolve a type by multi-segment path.
    /// Returns `Ty::Error` if not found.
    #[must_use]
    pub fn resolve_type(&self, path: &PathIdent<'prog>) -> Ty {
        self.namespace
            .resolve_type(path, self.modules, self.root_id)
    }

    /// Resolve a type by bare name.
    /// Returns `Ty::Error` if not found.
    #[must_use]
    pub fn resolve_type_name(&self, name: Spur) -> Ty {
        self.namespace
            .resolve_type_name(name, self.modules)
    }

    /// Resolve a proc by multi-segment path.
    /// Returns `None` if not found.
    #[must_use]
    pub fn resolve_proc(&self, path: &PathIdent<'prog>) -> Option<Id<ProcDef>> {
        self.namespace
            .resolve_proc(path, self.modules, self.root_id)
    }

    /// Resolve a proc by bare name.
    /// Returns `None` if not found.
    #[must_use]
    pub fn resolve_proc_name(&self, name: Spur) -> Option<Id<ProcDef>> {
        self.namespace.resolve_proc_name(name, self.modules)
    }
}
