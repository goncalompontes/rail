//! Module context — per-module type-checking state (ModuleCtx).
use std::collections::HashMap;
use std::path::Path;

use lasso::Spur;

use crate::parser::ast::PathIdent;
use crate::parser::NodeId;
use crate::semantic::check::module_tree::{ModuleId, ModuleKind};
use crate::semantic::check::namespace::Namespace;
use crate::semantic::check::store::DefStore;
use crate::core::id::Id;
use crate::core::id_vec::IdVec;
use crate::error::{CompileError, ResolvedKind};
use crate::semantic::ir::ty::{BindDef, BindId, CompDef, DeviceDef, Field, ProcDef, Ty};

/// Per-module context for the type checker.
///
/// Wraps access to the store, the current module's namespace, and
/// the binding resolution map. Also holds the shared type-checking
/// state (nodes map and errors vector) which persists across all
/// checked modules.
///
/// Constructed by splitting the borrow on `Env` — see
/// `TypeChecker::check_module` for an example.
pub struct ModuleCtx<'a, 'prog> {
    store: &'a mut DefStore,
    modules: &'a IdVec<ModuleKind<'prog>>,
    namespace: &'a Namespace<'prog>,
    binds: &'a HashMap<NodeId, BindId>,
    proc_refs: &'a HashMap<NodeId, Id<ProcDef>>,
    root_id: ModuleId<'prog>,
    pub rel_path: &'a Path,
    pub nodes: &'a mut HashMap<NodeId, Ty>,
    pub resolved: &'a mut HashMap<NodeId, ResolvedKind>,
    pub errors: &'a mut Vec<CompileError>,
}

impl<'a, 'prog> ModuleCtx<'a, 'prog> {
    #[allow(clippy::too_many_arguments)]
    pub fn new(
        store: &'a mut DefStore,
        modules: &'a IdVec<ModuleKind<'prog>>,
        namespace: &'a Namespace<'prog>,
        binds: &'a HashMap<NodeId, BindId>,
        proc_refs: &'a HashMap<NodeId, Id<ProcDef>>,
        root_id: ModuleId<'prog>,
        rel_path: &'a Path,
        nodes: &'a mut HashMap<NodeId, Ty>,
        resolved: &'a mut HashMap<NodeId, ResolvedKind>,
        errors: &'a mut Vec<CompileError>,
    ) -> Self {
        Self {
            store,
            modules,
            namespace,
            binds,
            proc_refs,
            root_id,
            rel_path,
            nodes,
            resolved,
            errors,
        }
    }

    // ── Binding access ──────────────────────────────────

    /// Look up a binding's type by its use-site `NodeId`.
    /// Returns `None` if the slot is empty (not yet inferred) or if
    /// the `NodeId` doesn't map to a known binding.
    #[must_use]
    pub fn try_bind(&self, node_id: NodeId) -> Option<Ty> {
        let bind_id = self.binds.get(&node_id)?;
        Some(self.store.bind(*bind_id).0)
    }

    /// Look up a binding's ID by its use-site `NodeId`.
    #[must_use]
    pub fn try_bind_id(&self, node_id: NodeId) -> Option<Id<BindDef>> {
        self.binds.get(&node_id).copied()
    }

    /// Look up a proc reference by its use-site `NodeId`.
    /// Returns `None` if the `NodeId` doesn't map to a known proc reference.
    #[must_use]
    pub fn try_proc(&self, node_id: NodeId) -> Option<Id<ProcDef>> {
        self.proc_refs.get(&node_id).copied()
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
            .lookup_type_path(path, self.modules, self.root_id)
            .unwrap_or(Ty::Error)
    }

    /// Resolve a type by bare name.
    /// Returns `Ty::Error` if not found.
    #[must_use]
    pub fn resolve_type_name(&self, name: Spur) -> Ty {
        self.namespace
            .lookup_type(name)
            .unwrap_or(Ty::Error)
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
        self.namespace.lookup_proc(name).copied()
    }

    /// Get a proc's return type, or `Ty::Unit` if unspecified.
    #[must_use]
    pub fn proc_ret(&self, id: Id<ProcDef>) -> Ty {
        self.store.proc(id).ret.unwrap_or(Ty::Unit)
    }

    /// Get the number of parameters a proc expects.
    #[must_use]
    pub fn proc_params_len(&self, id: Id<ProcDef>) -> usize {
        self.store.proc(id).params.len()
    }

    /// Get the expected type of a proc's parameter at the given index.
    #[must_use]
    pub fn proc_param_ty(&self, id: Id<ProcDef>, idx: usize) -> Ty {
        self.store.proc(id).params[idx].1
    }

    /// Find the positional index of a field in a composite type.
    #[must_use]
    pub fn field_index(&self, comp_id: Id<CompDef>, name: Spur) -> Option<usize> {
        let comp = self.store.comp(comp_id);
        comp.fields.iter().position(|f| f.0 == name)
    }

    /// Get a field's type by its positional index in a composite.
    #[must_use]
    pub fn field_ty(&self, comp_id: Id<CompDef>, idx: usize) -> Ty {
        self.store.comp(comp_id).fields[idx].1
    }

    /// Get the number of fields in a composite type.
    #[must_use]
    pub fn fields_len(&self, comp_id: Id<CompDef>) -> usize {
        self.store.comp(comp_id).fields.len()
    }

    /// Look up a method by name on a composite type.
    #[must_use]
    pub fn resolve_comp_method(&self, comp_id: Id<CompDef>, name: Spur) -> Option<Id<ProcDef>> {
        let comp = self.store.comp(comp_id);
        comp.methods.iter().find(|(n, _)| *n == name).map(|(_, id)| *id)
    }

    /// Get the field definitions of a constructable type (composite or device).
    /// Returns `None` for non-constructable types (procs, scalars, etc.).
    #[must_use]
    pub fn init_fields(&self, ty: Ty) -> Option<&[Field]> {
        match ty {
            Ty::Composite(id) => Some(&self.store.comp(id).fields),
            Ty::Device(id) => Some(&self.store.device(id).fields),
            _ => None,
        }
    }

    /// Return how many fields of a device type are auto-allocated.
    /// Returns 0 for composites and non-device types.
    #[must_use]
    pub fn auto_allocated_count(&self, ty: Ty) -> usize {
        match ty {
            Ty::Device(id) => self.store.device(id).pin_requirements.iter().filter(|r| r.is_some()).count(),
            _ => 0,
        }
    }

    /// Return a bool slice parallel to `init_fields` indicating which positions are auto-allocated.
    #[must_use]
    pub fn auto_allocated_mask(&self, ty: Ty) -> Vec<bool> {
        match ty {
            Ty::Device(id) => self.store.device(id).pin_requirements.iter().map(|r| r.is_some()).collect(),
            _ => vec![],
        }
    }

    /// Look up a method by name on a device type.
    #[must_use]
    pub fn resolve_device_method(&self, device_id: Id<DeviceDef>, name: Spur) -> Option<Id<ProcDef>> {
        let device = self.store.device(device_id);
        device.methods.iter().find(|(n, _)| *n == name).map(|(_, id)| *id)
    }
}
