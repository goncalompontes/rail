//! Definition IDs and tables for typed cross-phase identity after name resolution.
//!
//! After name resolution, every definition (proc, binding, composite, field) gets a
//! typed [`DefId`] that is used across the HIR, MIR, and optimization phases.
//! This replaces the earlier practice of using raw [`Spur`](lasso::Spur) handles
//! as unique identifiers.

use std::collections::HashMap;

use lasso::Spur;
use slotmap::new_key_type;

use crate::semantic::hir::{HirBlock, HirExpr};
use crate::semantic::type_check::Ty;

new_key_type! {
    /// Identifies any named definition after name resolution.
    ///
    /// Analogous to rustc's `DefId` — a universal definition identifier
    /// that survives from name resolution through codegen.
    pub struct DefId;

    /// Identifies a procedure definition.
    ///
    /// Guaranteed to refer to a valid entry in [`ProcTable`].
    pub struct ProcId;

    /// Identifies a binding / `let` definition.
    ///
    /// Guaranteed to refer to a valid entry in [`BindingTable`].
    pub struct BindingId;
}

/// A dense index within a definition body, analogous to rustc's `ItemLocalId`.
///
/// Each procedure body has its own `LocalId` namespace starting at 0.
/// This enables dense `Vec`-based maps for per-body analyses.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct LocalId(pub u32);

/// What a resolved name-reference refers to.
///
/// Carried by [`HirExprKind::Path`] after name resolution. Each variant carries
/// the typed ID (`ProcId`, `BindingId`, or `DefId`) that the type checker and
/// later passes use to look up the definition's full data.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DefKind {
    /// A procedure definition, identified by a [`ProcId`].
    Proc(ProcId),
    /// A binding / `let` definition, identified by a [`BindingId`].
    Binding(BindingId),
    /// A composite type definition, identified by a [`DefId`].
    Composite(DefId),
    /// A field of a composite type, identified by a [`DefId`].
    Field(DefId),
    /// A proc marked with `#[intrinsic("command_name")]`.
    ///
    /// Intrinsic procs map to built-in EXRAIL operations (pin ON/OFF, delay,
    /// sensor reads). The [`Spur`] is the interned command name string.
    Intrinsic(Spur),
    /// A built-in type (Int, Bool, Float, String) — no user-visible
    /// definition, so no ID is carried.
    Builtin,
}

// ── Procedure table ─────────────────────────────────────

/// Metadata for a single procedure definition.
///
/// Stored in [`ProcTable`] and keyed by [`ProcId`]. Contains everything needed
/// for call-site type checking (parameter types and return type) and for
/// code generation (the HIR body).
#[derive(Debug)]
pub struct ProcData<'tcx> {
    /// The procedure's name (for display and error messages).
    pub name: Spur,
    /// Parameters in declaration order: `(parameter_name, declared_type)`.
    pub params: Vec<(Spur, Ty<'tcx>)>,
    /// Optional return type annotation. `None` when the proc has no `-> Type`
    /// in its signature, meaning the body should produce [`Unit`](TyKind::Unit).
    pub ret_ty: Option<Ty<'tcx>>,
    /// The procedure body as a HIR block.
    pub body: HirBlock<'tcx>,
}

/// A table of all procedure definitions in the compilation unit.
///
/// Provides O(1) lookup by [`ProcId`] and O(1) name→id resolution.
#[derive(Debug)]
pub struct ProcTable<'tcx> {
    /// Slotmap of procedure data keyed by [`ProcId`].
    pub procs: slotmap::SlotMap<ProcId, ProcData<'tcx>>,
    /// Reverse mapping from procedure name (interned [`Spur`]) to its [`ProcId`].
    /// Used for name-based lookups during HIR construction.
    pub by_name: HashMap<Spur, ProcId>,
}

impl Default for ProcTable<'_> {
    fn default() -> Self {
        Self::new()
    }
}

impl<'tcx> ProcTable<'tcx> {
    /// Create an empty procedure table.
    #[must_use]
    pub fn new() -> Self {
        ProcTable {
            procs: slotmap::SlotMap::with_key(),
            by_name: HashMap::new(),
        }
    }

    /// Insert a procedure definition, returning its new [`ProcId`].
    pub fn insert(&mut self, name: Spur, data: ProcData<'tcx>) -> ProcId {
        let id = self.procs.insert(data);
        self.by_name.insert(name, id);
        id
    }

    /// Look up a procedure by name.
    #[must_use]
    pub fn by_name(&self, name: Spur) -> Option<ProcId> {
        self.by_name.get(&name).copied()
    }

    /// Get procedure data by [`ProcId`].
    #[must_use]
    pub fn get(&self, id: ProcId) -> Option<&ProcData<'tcx>> {
        self.procs.get(id)
    }

    /// Get mutable procedure data by [`ProcId`].
    pub fn get_mut(&mut self, id: ProcId) -> Option<&mut ProcData<'tcx>> {
        self.procs.get_mut(id)
    }

    /// Iterate over all (`ProcId`, `ProcData`) pairs.
    pub fn iter(&self) -> impl Iterator<Item = (ProcId, &ProcData<'tcx>)> {
        self.procs.iter()
    }
}

// ── Binding table ───────────────────────────────────────

/// Metadata for a single binding definition.
#[derive(Debug)]
pub struct BindingData<'tcx> {
    /// The bound name.
    pub name: Spur,
    /// The initializer expression.
    pub value: HirExpr<'tcx>,
    /// The inferred type of the binding.
    pub ty: Ty<'tcx>,
}

/// A table of all binding definitions in the compilation unit.
///
/// Provides O(1) lookup by [`BindingId`] and O(1) name→id resolution.
/// Bindings are top-level `let` declarations and block-level `let` bindings.
#[derive(Debug)]
pub struct BindingTable<'tcx> {
    /// Slotmap of binding data keyed by [`BindingId`].
    pub bindings: slotmap::SlotMap<BindingId, BindingData<'tcx>>,
    /// Reverse mapping from binding name (interned [`Spur`]) to its [`BindingId`].
    pub by_name: HashMap<Spur, BindingId>,
}

impl Default for BindingTable<'_> {
    fn default() -> Self {
        Self::new()
    }
}

impl<'tcx> BindingTable<'tcx> {
    /// Create an empty binding table.
    #[must_use]
    pub fn new() -> Self {
        BindingTable {
            bindings: slotmap::SlotMap::with_key(),
            by_name: HashMap::new(),
        }
    }

    /// Insert a binding, returning its new [`BindingId`].
    pub fn insert(&mut self, name: Spur, data: BindingData<'tcx>) -> BindingId {
        let id = self.bindings.insert(data);
        self.by_name.insert(name, id);
        id
    }

    /// Look up a binding by name.
    #[must_use]
    pub fn by_name(&self, name: Spur) -> Option<BindingId> {
        self.by_name.get(&name).copied()
    }

    /// Get binding data by [`BindingId`].
    #[must_use]
    pub fn get(&self, id: BindingId) -> Option<&BindingData<'tcx>> {
        self.bindings.get(id)
    }

    /// Iterate over all (`BindingId`, `BindingData`) pairs.
    pub fn iter(&self) -> impl Iterator<Item = (BindingId, &BindingData<'tcx>)> {
        self.bindings.iter()
    }
}
