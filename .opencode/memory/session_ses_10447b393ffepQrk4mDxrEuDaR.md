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
Create a detailed implementation plan for Phase 8 of the rail compiler at /home/pontes/rail.

## Phase 8: Typed Unique IDs After Name Resolution

### Decisions to trace
D-23: DefId (slotmap), ProcId (newtype), BindingId (newtype), LocalId(u32) per-proc dense index
D-24: DefKind enum (Proc | Binding | Composite | Field | Builtin)
D-25: ProcTable (SlotMap<ProcId, ProcData> + by_name map), BindingTable (same pattern)
D-26: HirExprKind::Path(Spur) → HirExprKind::Path(DefKind)
D-27: 8 waves in specific order

### File sizes
- resolution.rs: 846 lines
- type_check.rs: 1950 lines
- hir.rs: 126 lines
- mir.rs: 1474 lines
- passes/mod.rs: 787 lines
- passes/dce.rs: 438 lines
- passes/ip.rs: 316 lines
- session.rs: 136 lines
- optimizer/mod.rs: 8 lines

### Detailed wave breakdown

**Wave 1 — ID types + ProcTable + BindingTable (new file: ir.rs)**
Create `rail-core/src/semantic/ir.rs` with:
```rust
use slotmap::new_key_type;

new_key_type! {
    /// Identifies a named definition after name resolution.
    pub struct DefId;
    /// Identifies a procedure definition.
    pub struct ProcId;
    /// Identifies a binding/let definition.
    pub struct BindingId;
}

/// Dense index within a definition body (like rustc's ItemLocalId).
pub struct LocalId(pub u32);

/// What a resolved name resolves to.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DefKind {
    Proc(ProcId),
    Binding(BindingId),
    Composite(DefId),
    Field(DefId),
    Builtin,
}

/// Data associated with a procedure definition.
pub struct ProcData<'tcx> {
    pub name: Spur,
    pub params: Vec<(Spur, Ty<'tcx>)>,
    pub ret_ty: Option<Ty<'tcx>>,
    pub body: HirBlock<'tcx>,
}

/// Table of all procedure definitions, keyed by ProcId.
pub struct ProcTable<'tcx> {
    pub procs: SlotMap<ProcId, ProcData<'tcx>>,
    pub by_name: HashMap<Spur, ProcId>,
}

/// Data associated with a binding definition.
pub struct BindingData<'tcx> {
    pub name: Spur,
    pub value: HirExpr<'tcx>,
    pub ty: Ty<'tcx>,
}

/// Table of all binding definitions.
pub struct BindingTable<'tcx> {
    pub bindings: SlotMap<BindingId, BindingData<'tcx>>,
    pub by_name: HashMap<Spur, BindingId>,
}
```

Register `pub mod ir;` in `rail-core/src/semantic/mod.rs`.

Add `Idx` implementation for DefId: `impl slotmap::Idx for DefId { fn from_raw(n) -> Self; fn index(self) -> usize; }` — this is already provided by `new_key_type!`.

Actually, `new_key_type!` already generates `Idx` impls. No extra work needed.

**Verify**: `cargo build -p rail-core` compiles.

**Wave 2 — Resolver produces IDs**
Modify `resolution.rs`:
- `Resolver` gains `ProcId`, `BindingId` generators (simple `u32` counters, or use SlotMap's key generation)
- `ResolvedDef` enum gets `Proc(ProcId)`, `Binding(BindingId)`, etc. alongside existing `NodeId` variants
- `collect_export_defs` produces typed maps
- Resolution output changes to include `ProcTable` and `BindingTable` alongside the existing `resolutions: HashMap<NodeId, ResolvedDef>`

**Verify**: `cargo build -p rail-core` compiles.

**Wave 3 — Type checker produces ProcTable/BindingTable**
Modify `type_check.rs`:
- `TypeChecker` gains `proc_table: ProcTable<'tcx>` and `binding_table: BindingTable<'tcx>`
- `check_proc` inserts into `proc_table` instead of pushing to `hir_items`
- `check_items` inserts bindings into `binding_table`
- `check_program` returns `(errors, proc_table, binding_table)` instead of `(errors, HirProgram)`
- HIR items are no longer a Vec — they're stored in tables

**Verify**: `cargo build -p rail-core` compiles (will fail because downstream code still uses old HIR).

**Wave 4 — HIR switches to DefKind paths**
Modify `hir.rs`:
- `HirExprKind::Path(Spur)` → `HirExprKind::Path(DefKind)`
- Update `HirItem` — ProcDef uses ProcId, Binding uses BindingId
- Simplify `HirItem` now that tables hold the data

**Verify**: `cargo build -p rail-core` compiles (will fail because of type_check changes not propagated).

This wave must be done together with Wave 3 since they're tightly coupled.

Actually, WAVES 3 and 4 are tightly coupled — they should be done as one wave since the type checker produces HIR and HIR types change simultaneously.

**Revised Wave 3+4** — Combined: Type checker produces tables + HIR uses DefKind:
- Define new `HirProgram` that contains `proc_table`, `binding_table` instead of `items: Vec<HirItem>`
- Remove `hir_items: Vec<HirItem>` from TypeChecker (replaced by tables)
- `check_program` returns `HirProgram { proc_table, binding_table }`
- `HirExprKind::Path(Spur)` → `HirExprKind::Path(DefKind)` in HIR definition
- Type checker produces `DefKind::Proc(id)`, `DefKind::Binding(id)` in paths

**Wave 5 — MIR switches to typed IDs**
Modify `mir.rs`:
- `MirProgram.procs: HashMap<Spur, Cfg>` → `SlotMap<ProcId, Cfg>`
- `Op::Call { callee: Spur }` → `Op::Call { callee: ProcId }`
- `MirLower` consumes `ProcTable` + `BindingTable` instead of `HirProgram`
- Path lowering resolves `DefKind` to the appropriate typed ID

**Wave 6 — Optimizer passes use typed IDs**
Modify `passes/mod.rs`, `passes/dce.rs`, `passes/ip.rs`:
- `CallGraph.calls: HashMap<Spur, HashSet<Spur>>` → `HashMap<ProcId, HashSet<ProcId>>`
- `dce_program` entry points use `ProcId`
- `fold_constants_ip` / `inline_const_calls` use `ProcId`
- `MirProgram.procs` iteration changes from `for (name, cfg)` to `for (id, cfg)`

**Wave 7 — Remove now-unnecessary Spur maps**
After all phases use typed IDs, remove:
- `by_name` maps that are no longer needed after resolution
- Any remaining `HashMap<Spur, T>` that was only used for cross-phase lookup
- Keep `Spur` in `name: Spur` fields for display/debug purposes only

**Wave 8 — Audit + test cleanup**
- Verify all tests pass
- Verify clippy pedantic is clean
- Check for any remaining unnecessarily Spur-keyed data structures
- Update comments and docs

Return the full PLAN.md content as text.

---

ASSISTANT:
Now let me read the remaining key files:

---

ASSISTANT:
Let me check the remaining type_check.rs tests and the railc crate:

---

ASSISTANT:
Now I have a thorough understanding of the full codebase. Let me produce the detailed plan.

---

ASSISTANT:
```markdown
# Plan: Phase 8 — Typed Unique IDs After Name Resolution

## Overview

Replace all `Spur`-keyed cross-phase lookups (e.g. `HashMap<Spur, Cfg>`, `HashMap<Spur, HashSet<Spur>>`) with typed slotmap IDs (`ProcId`, `BindingId`, `DefId`). This eliminates reliance on string interning for non-debug purposes, gives the compiler a proper definition-uses graph, and enables sound inter-procedural analysis. Every phase from resolution through optimization is affected.

## Requirements

- **R01**: New ID types: `DefId`, `ProcId`, `BindingId` (slotmap), `LocalId` (dense `u32` index)
- **R02**: New `DefKind` enum mapping resolved names to typed IDs
- **R03**: `ProcTable` and `BindingTable` replace ad‑hoc `Vec<HirItem>` for procedure/binding storage
- **R04**: `HirExprKind::Path(Spur)` → `HirExprKind::Path(DefKind)` so every path carries a typed pointer
- **R05**: `MirProgram.procs` converts from `HashMap<Spur, Cfg>` to `SlotMap<ProcId, Cfg>`
- **R06**: `Op::Call { callee: Spur }` → `Op::Call { callee: ProcId }` so call graph edges are typed
- **R07**: `CallGraph` keys change from `Spur` to `ProcId`
- **R08**: Optimization passes (dce, ip, fold) use `ProcId` instead of `Spur` for proc-level operations
- **R09**: No orphan `Spur` data structures — `Spur` is retained only in `name: Spur` fields for display
- **R10**: All existing tests pass with updated APIs

## Architecture Changes

| File | Change |
|------|--------|
| `rail-core/src/semantic/ir.rs` | **New** — ID types, DefKind, ProcTable, BindingTable |
| `rail-core/src/semantic/mod.rs` | Add `pub mod ir;` |
| `rail-core/src/semantic/resolution.rs` | `ResolvedDef` gains typed variants; `collect_export_defs` produces typed maps |
| `rail-core/src/semantic/hir.rs` | `HirExprKind::Path(Spur)` → `Path(DefKind)`; `HirProgram` contains tables not `Vec<HirItem>` |
| `rail-core/src/semantic/type_check.rs` | TypeChecker produces `ProcTable`/`BindingTable`; builds `DefKind` paths |
| `rail-core/src/semantic/session.rs` | Updated to use new `HirProgram` structure |
| `rail-core/src/optimizer/mir.rs` | `MirProgram.procs`: `SlotMap<ProcId, Cfg>`; `Op::Call { callee: ProcId }`; `MirLower` consumes tables |
| `rail-core/src/optimizer/passes/mod.rs` | `CallGraph` keyed by `ProcId`; `optimize_program` iterates via slotmap |
| `rail-core/src/optimizer/passes/dce.rs` | `dce_program` uses `ProcId`; entry point detection by name no longer by Spur-keyed lookup |
| `rail-core/src/optimizer/passes/ip.rs` | `fold_constants_ip`, `inline_const_calls` use `ProcId` maps |
| `rail-core/src/optimizer/passes/fold.rs` | No changes needed (intra-procedural only, already type-agnostic) |

## Implementation Steps

### Step 1 — Create `ir.rs` with ID types and tables

**Files**: `rail-core/src/semantic/ir.rs` (new), `rail-core/src/semantic/mod.rs`

New module defining:
- `DefId`, `ProcId`, `BindingId` via `slotmap::new_key_type!`
- `LocalId(pub u32)` — dense index within a definition body
- `DefKind` enum: `Proc(ProcId)`, `Binding(BindingId)`, `Composite(DefId)`, `Field(DefId)`, `Builtin`
- `ProcData<'tcx>` — name, params, ret_ty, body
- `BindingData<'tcx>` — name, value, ty
- `ProcTable<'tcx>` — slotmap + by_name HashMap
- `BindingTable<'tcx>` — slotmap + by_name HashMap

Register with `pub mod ir;` in `mod.rs`.

**Verify**: `cargo build -p rail-core` compiles.

### Step 2 — Resolver produces typed IDs

**File**: `rail-core/src/semantic/resolution.rs`
