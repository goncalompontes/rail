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
Rewite the file `/home/pontes/rail/.planning/phases/phase-4/PLAN.md` with the updated content below. The key change is moving MIR from `semantic/mir.rs` to `optimizer/mir.rs` as a top-level module.

```markdown
# Plan: Phase 4a — HIR Expression Lowering to MIR

## Overview

Add a MIR (Mid-level Intermediate Representation) to the Rail compiler pipeline and implement lowering from HIR expressions to MIR instructions. Phase 4a covers expression lowering only. The MIR uses `slotmap`-keyed basic blocks with a flat instruction list per block, embedding `Ty<'tcx>` directly per D-06. If-expression lowering uses a shared-temp join point without Phi nodes per D-08.

## Module Structure

MIR lives in a new top-level `optimizer` module (not under `semantic/`) since it will eventually host multiple optimization passes:

```
rail-core/src/
  optimizer/
    mod.rs      # module declarations (pub mod mir; pub mod passes;)
    mir.rs      # MIR type definitions + lowering logic
    passes.rs   # optimization passes (stub for future phases)
  lib.rs        # add pub mod optimizer;
```

No changes to `semantic/mod.rs` or any existing code.

## Requirements

- Define MIR data structures: `TempId`, `Value`, `Op`, `Instruction`, `BasicBlock`, `Terminator`, `Cfg`, `MirProgram`
- Implement `MirLower` struct that walks `HirProgram<'tcx>` and produces `MirProgram<'tcx>`
- Lower all `HirExprKind` variants (Lit, Path, Binary, Unary, If, Block, Call, MethodCall, Field, Paren)
- For `ProcDef`: produce one `Cfg` per proc, keyed by name `Spur`
- For `Startup`: produce one `Cfg` with key `STARTUP` sentinel
- For `If`: emit diamond CFG (cond block → then/else branches → join block) with shared temp
- Embed `Ty<'tcx>` in `Value` rather than using `TyIdx` (D-06)
- Add `pub mod optimizer;` to `rail-core/src/lib.rs`
- Add comprehensive tests (per-kind, smoke, edge cases)

## Architecture Changes

- **New file**: `rail-core/src/optimizer/mod.rs` — declares `pub mod mir; pub mod passes;`
- **New file**: `rail-core/src/optimizer/mir.rs` — MIR type definitions and lowering logic
- **New file**: `rail-core/src/optimizer/passes.rs` — empty module, placeholder for future passes
- **Modified**: `rail-core/src/lib.rs` — add `pub mod optimizer;`
- **No changes** to `semantic/` module or any existing code

## Dependencies

- `slotmap` — already in `Cargo.toml` (for `BlockId`)
- `lasso::Spur` — already available (for proc names)
- `bumpalo` type arena types via `crate::semantic::type_check::{Ty, TyKind}` — already public
- `crate::ast::{BinaryOp, UnaryOp, Literal}` — already public
- `crate::semantic::hir::{HirProgram, HirItem, HirBlock, HirStmt, HirExpr, HirExprKind, HirExprId, TyIdx}` — already public

## Implementation Steps

### Wave 1 — Module scaffolding and type definitions

#### Step 1 — Create optimizer module structure

**D-xx**: (structural)

**Files**:
- `rail-core/src/optimizer/mod.rs` (new)
- `rail-core/src/optimizer/passes.rs` (new, empty)
- `rail-core/src/optimizer/mir.rs` (new, MIR types)
- `rail-core/src/lib.rs` (add `pub mod optimizer;`)

**Task**: Set up the module structure.

`rail-core/src/optimizer/mod.rs`:
```rust
pub mod mir;
pub mod passes;
```

`rail-core/src/optimizer/passes.rs`:
```rust
//! Optimization passes for MIR.
//! Currently empty — passes will be added in Phase 4c.
```

`rail-core/src/lib.rs` — add after `pub mod unit;` line:
```rust
pub mod optimizer;
```

**Verification**: `cargo build -p rail-core` compiles with no errors.

---

#### Step 2 — MIR type definitions

**D-xx**: D-06, D-07

**File**: `rail-core/src/optimizer/mir.rs`

**Task**: Define all MIR data structures.

```rust
//! MIR (Mid-level Intermediate Representation) types and HIR-to-MIR lowering.
//!
//! The MIR is a control-flow-graph representation using basic blocks stored
//! in a slotmap. Values embed `Ty<'tcx>` directly (per D-06). If-expressions
//! use a shared-temp join point without phi nodes (per D-08).

use std::collections::HashMap;

use slotmap::new_key_type;

use crate::ast::{BinaryOp, Literal, UnaryOp};
use crate::semantic::hir::{
    HirBlock, HirExpr, HirExprId, HirExprKind, HirItem, HirProgram, HirStmt, TyIdx,
};
use crate::semantic::type_check::{Ty, TyKind};

/// A typed identifier for a temporary value in MIR.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct TempId(pub u32);

/// A value that an instruction can operate on.
#[derive(Debug, Clone)]
pub enum Value<'tcx> {
    /// A compile-time constant.
    Const(Literal),
    /// A reference to a previously defined temporary with its type.
    Temp(TempId, Ty<'tcx>),
}

/// A MIR operation.
#[derive(Debug, Clone)]
pub enum Op<'tcx> {
    /// dst = lhs op rhs
    Binary { op: BinaryOp, lhs: Value<'tcx>, rhs: Value<'tcx> },
    /// dst = op operand
    Unary { op: UnaryOp, operand: Value<'tcx> },
    /// dst = callee(args...)
    Call { callee: Spur, args: Vec<Value<'tcx>> },
    /// dst = receiver.method(args...)
    MethodCall { receiver: Value<'tcx>, method: Spur, args: Vec<Value<'tcx>> },
    /// dst = receiver.field
    Field { receiver: Value<'tcx>, name: Spur },
    /// Copy a value (for paths/bindings)
    Copy(Value<'tcx>),
}

/// A single MIR instruction: computes `op` and stores the result in `dst`.
#[derive(Debug, Clone)]
pub struct Instruction<'tcx> {
    pub dst: TempId,
    pub op: Op<'tcx>,
}

/// How a basic block terminates.
#[derive(Debug, Clone)]
pub enum Terminator {
    /// Return from the procedure.
    Return,
    /// Unconditional jump to another block.
    Jump(BlockId),
    /// Conditional branch: if `cond` is true, go to `then_block`, else `else_block`.
    Branch { cond: TempId, then_block: BlockId, else_block: BlockId },
    /// Unreachable terminator.
    Unreachable,
}

new_key_type! {
    /// Key for identifying a basic block within a CFG.
    pub struct BlockId;
}

/// A single basic block: a linear sequence of instructions followed by a terminator.
#[derive(Debug, Clone)]
pub struct BasicBlock<'tcx> {
    pub instructions: Vec<Instruction<'tcx>>,
    pub terminator: Terminator,
}

/// Control-flow graph for a single procedure.
#[derive(Debug, Clone)]
pub struct Cfg<'tcx> {
    pub entry_block: BlockId,
    pub blocks: slotmap::SlotMap<BlockId, BasicBlock<'tcx>>,
}

/// The full MIR program: one `Cfg` per procedure definition, plus a startup CFG.
#[derive(Debug, Clone)]
pub struct MirProgram<'tcx> {
    /// Map from procedure name to its CFG.
    pub procs: HashMap<Spur, Cfg<'tcx>>,
    /// Optional startup CFG.
    pub startup: Option<Cfg<'tcx>>,
}
```

**Verification**: `cargo build -p rail-core` compiles.

---

### Wave 2 — Lowering implementation

#### Step 3 — MirLower struct and entry point

**D-xx**: D-07

**File**: `rail-core/src/optimizer/mir.rs` (append after type defs)

**Task**: Define `MirLower<'tcx>` struct and core `lower()` entry point.

```rust
/// Lowers a HIR program into MIR.
pub struct MirLower<'tcx> {
    /// Counter for allocating fresh TempIds.
    next_temp: u32,
    /// Map from binding/param names to their TempId.
    locals: HashMap<Spur, TempId>,
    /// Reference to the HIR program's type table for TyIdx resolution.
    type_table: &'tcx [Ty<'tcx>],
}

impl<'tcx> MirLower<'tcx> {
    pub fn new(type_table: &'tcx [Ty<'tcx>]) -> Self {
        MirLower {
            next_temp: 0,
            locals: HashMap::new(),
            type_table,
        }
    }

    /// Lower the entire HIR program to MIR.
    pub fn lower(&mut self, hir: &HirProgram<'tcx>) -> MirProgram<'tcx> { ... }

    fn alloc_temp(&mut self) -> TempId {
        let id = self.next_temp;
        self.next_temp += 1;
        TempId(id)
    }

    fn resolve_ty(&self, ty_idx: TyIdx) -> Ty<'tcx> {
        self.type_table[ty_idx]
    }

    fn lower_item(&mut self, item: &HirItem, hir: &HirProgram<'tcx>) -> (Spur, Cfg<'tcx>) { ... }
    fn lower_block(&mut self, block: &HirBlock, hir: &HirProgram<'tcx>, cfg: &mut Cfg<'tcx>, current_block: BlockId) -> Option<Value<'tcx>> { ... }
    fn lower_expr(&mut self, expr_id: HirExprId, hir: &HirProgram<'tcx>, cfg: &mut Cfg<'tcx>, current_block: BlockId) -> Value<'tcx> { ... }
}
```

`lower()` implementation:
```rust
pub fn lower(&mut self, hir: &HirProgram<'tcx>) -> MirProgram<'tcx> {
    let mut procs = HashMap::new();
    let mut startup = None;

    for item in &hir.items {
        let (name, cfg) = self.lower_item(item, hir);
        match name {
            // Assume a sentinel Spur value for startup blocks
            STARTUP_SENTINEL => startup = Some(cfg),
            name => { procs.insert(name, cfg); }
        }
    }

    MirProgram { procs, startup }
}
```

Note: Use a sentinel `Spur` value for startup blocks. Since `Spur` is a u32 internally, use `Spur::from_raw(0)` or a reserved value, or store startup CFGs separately.

**Verification**: `cargo build -p rail-core` compiles.

---

#### Step 4 — Lowering for Lit, Path, Paren

**D-xx**: D-07

**File**: `rail-core/src/optimizer/mir.rs`

**Task**: Implement the simplest expression kinds.

`lower_expr` dispatch:
```rust
fn lower_expr(&mut self, expr_id: HirExprId, hir: &HirProgram<'tcx>, cfg: &mut Cfg<'tcx>, current_block: BlockId) -> Value<'tcx> {
    let expr = &hir.hir_exprs[expr_id];
    let ty = self.resolve_ty(expr.ty);
    match &expr.kind {
        HirExprKind::Lit(lit) => Value::Const(lit.clone()),
        HirExprKind::Path(name) => {
            // Look up the name in locals map.
