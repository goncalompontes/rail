<!-- stm:v1 -->
## Session Memory

### User Instructions
- …

### Long Horizon Context
- …

### Decisions
- …

### Conclusions
- …

### Active References
- …

<existing_memory>
## Session Memory

### User Instructions
- None captured yet.

### Long Horizon Context
- None captured yet.

### Decisions
- None captured yet.

### Conclusions
- None captured yet.

### Active References
- None captured yet.

</existing_memory>

<conversation_update>
USER:
Create the new ID types module for the rail compiler at /home/pontes/rail.

## Step 1: Create `rail-core/src/semantic/ir.rs`

```rust
//! Definition IDs and tables for typed cross-phase identity after name resolution.
//!
//! After name resolution, every definition (proc, binding, composite, field) gets a
//! typed [`DefId`] that is used across the HIR, MIR, and optimization phases.
//! This replaces the earlier practice of using raw [`Spur`](lasso::Spur) handles
//! as unique identifiers.

use std::collections::HashMap;

use lasso::Spur;
use slotmap::new_key_type;

use crate::ast::Literal;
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
/// Carried by [`HirExprKind::Path`] after name resolution.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DefKind {
    /// A procedure definition.
    Proc(ProcId),
    /// A binding / `let` definition.
    Binding(BindingId),
    /// A composite type definition.
    Composite(DefId),
    /// A field of a composite type.
    Field(DefId),
    /// A built-in type (Int, Bool, etc.).
    Builtin,
}

// ── Procedure table ─────────────────────────────────────

/// Metadata for a single procedure definition.
#[derive(Debug, Clone)]
pub struct ProcData<'tcx> {
    /// The procedure's name (for display and error messages).
    pub name: Spur,
    /// Parameters in declaration order: (name, type).
    pub params: Vec<(Spur, Ty<'tcx>)>,
    /// Optional return type annotation.
    pub ret_ty: Option<Ty<'tcx>>,
    /// The procedure body.
    pub body: HirBlock<'tcx>,
}

/// A table of all procedure definitions in the compilation unit.
///
/// Provides O(1) lookup by [`ProcId`] and O(1) name→id resolution.
#[derive(Debug, Clone)]
pub struct ProcTable<'tcx> {
    /// Slotmap of procedure data keyed by [`ProcId`].
    pub procs: slotmap::SlotMap<ProcId, ProcData<'tcx>>,
    /// Reverse mapping from procedure name to its [`ProcId`].
    pub by_name: HashMap<Spur, ProcId>,
}

impl<'tcx> ProcTable<'tcx> {
    /// Create an empty procedure table.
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
    pub fn by_name(&self, name: Spur) -> Option<ProcId> {
        self.by_name.get(&name).copied()
    }

    /// Get procedure data by [`ProcId`].
    pub fn get(&self, id: ProcId) -> Option<&ProcData<'tcx>> {
        self.procs.get(id)
    }

    /// Get mutable procedure data by [`ProcId`].
    pub fn get_mut(&mut self, id: ProcId) -> Option<&mut ProcData<'tcx>> {
        self.procs.get_mut(id)
    }

    /// Iterate over all (ProcId, ProcData) pairs.
    pub fn iter(&self) -> impl Iterator<Item = (ProcId, &ProcData<'tcx>)> {
        self.procs.iter().map(|(id, data)| (id, data))
    }
}

// ── Binding table ───────────────────────────────────────

/// Metadata for a single binding definition.
#[derive(Debug, Clone)]
pub struct BindingData<'tcx> {
    /// The bound name.
    pub name: Spur,
    /// The initializer expression.
    pub value: HirExpr<'tcx>,
    /// The inferred type of the binding.
    pub ty: Ty<'tcx>,
}

/// A table of all binding definitions in the compilation unit.
#[derive(Debug, Clone)]
pub struct BindingTable<'tcx> {
    /// Slotmap of binding data keyed by [`BindingId`].
    pub bindings: slotmap::SlotMap<BindingId, BindingData<'tcx>>,
    /// Reverse mapping from binding name to its [`BindingId`].
    pub by_name: HashMap<Spur, BindingId>,
}

impl<'tcx> BindingTable<'tcx> {
    /// Create an empty binding table.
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
    pub fn by_name(&self, name: Spur) -> Option<BindingId> {
        self.by_name.get(&name).copied()
    }

    /// Get binding data by [`BindingId`].
    pub fn get(&self, id: BindingId) -> Option<&BindingData<'tcx>> {
        self.bindings.get(id)
    }

    /// Iterate over all (BindingId, BindingData) pairs.
    pub fn iter(&self) -> impl Iterator<Item = (BindingId, &BindingData<'tcx>)> {
        self.bindings.iter().map(|(id, data)| (id, data))
    }
}
```

## Step 2: Register the module

In `rail-core/src/semantic/mod.rs`, add `pub mod ir;` (in alphabetical order):
```rust
pub mod hir;
pub mod ir;
pub mod resolution;
pub mod session;
pub mod type_check;
```

## Verify

```bash
cargo build -p rail-core 2>&1
```

Build should succeed. Return the output.

---

ASSISTANT:
Two issues to fix: unused import `Literal`, and `Clone` not derivable on `ProcData`/`BindingData` because `HirBlock`/`HirExpr` don't implement `Clone`. Removing `Clone` from those structs and the unused import.

---

ASSISTANT:
Build succeeded. Let me verify the final state of both files.

---

ASSISTANT:
Done. Summary of changes:

**Files changed:**

| File | Lines | Change |
|------|-------|--------|
| `rail-core/src/semantic/ir.rs` | 173 | **Created** — DefId/ProcId/BindingId key types, LocalId, DefKind enum, ProcTable, BindingTable |
| `rail-core/src/semantic/mod.rs` | 5 (was 4) | Added `pub mod ir;` in alphabetical order |

**Deviations from the plan:**
1. Removed unused `use crate::ast::Literal;` import (would produce a warning)
2. Removed `Clone` derive from `ProcData`, `ProcTable`, `BindingData`, `BindingTable` — `HirBlock` and `HirExpr` in the existing codebase don't implement `Clone`, so `SlotMap` can't derive it either

**Build:** `cargo build -p rail-core` passes with zero warnings.
</conversation_update>
