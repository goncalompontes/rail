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
Overwrite the file `/home/pontes/rail/.planning/phases/phase-4/PLAN.md` with the following content that covers both the completed HIR refactoring and the MIR lowering (adapted for the new HIR types).

```markdown
# Plan: Phase 4 — HIR Refactoring + MIR Lowering

## Overview

Phase 4 has two parts:
1. **HIR refactoring** (DONE) — embed types directly into HIR tree, remove side tables
2. **MIR lowering** (current) — lower HIR into a CFG-based MIR using basic blocks, instructions, terminators

## Part 1: HIR Refactoring (DONE — verified, 142 tests pass)

### Changes Made

**`rail-core/src/semantic/hir.rs`** (126 → 110 lines):
- Removed `HirExprId` and `TyIdx` type aliases
- All HIR types now generic over `'tcx` (from embedded `Ty<'tcx>`)
- `HirProgram` no longer has `hir_exprs` or `type_table` fields — only `items: Vec<HirItem<'tcx>>`
- `HirStmt::Expr(HirExpr<'tcx>)` instead of `HirStmt::Expr(HirExprId)`
- `HirStmt::Binding { value: HirExpr<'tcx> }` instead of `HirStmt::Binding { value: HirExprId }`
- `HirExpr { ty: Ty<'tcx> }` instead of `HirExpr { ty: TyIdx }`
- Child expressions use `Box<HirExpr<'tcx>>` (tree) instead of `HirExprId` (arena index)
- `args: Vec<HirExpr<'tcx>>` (direct) instead of `Vec<HirExprId>` (index)

**`rail-core/src/semantic/type_check.rs`** (~80 lines changed):
- Removed `hir_exprs` and `type_table` fields from `TypeChecker`
- Removed `record_type()` and `push_hir_expr()` helpers
- `infer_expr()` returns `HirExpr<'tcx>` by value (not `(Ty, HirExprId)`)
- `infer_block()` returns `HirBlock<'tcx>` (not `(Ty, HirBlock)`)
- Child expressions wrapped in `Box::new()`; args as `Vec<HirExpr>`
- `check_proc()` stores `Ty<'tcx>` directly in params/ret_ty

---

## Part 2: MIR Lowering

### MIR Data Structures

New file: `rail-core/src/optimizer/mir.rs`
New file: `rail-core/src/optimizer/mod.rs` — declares `pub mod mir; pub mod passes;`
New file: `rail-core/src/optimizer/passes.rs` — placeholder for future passes
Modified: `rail-core/src/lib.rs` — add `pub mod optimizer;`

```rust
// MIR types (rail-core/src/optimizer/mir.rs)

use slotmap::new_key_type;
use crate::ast::{BinaryOp, Literal, UnaryOp};
use crate::semantic::hir::*;
use crate::semantic::type_check::Ty;

/// A typed identifier for a temporary value in MIR.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct TempId(pub u32);

/// A value that an instruction can operate on.
#[derive(Debug, Clone)]
pub enum Value<'tcx> {
    Const(Literal),
    Temp(TempId, Ty<'tcx>),
}

/// A MIR operation.
#[derive(Debug, Clone)]
pub enum Op<'tcx> {
    Binary { op: BinaryOp, lhs: Value<'tcx>, rhs: Value<'tcx> },
    Unary { op: UnaryOp, operand: Value<'tcx> },
    Call { callee: Spur, args: Vec<Value<'tcx>> },
    MethodCall { receiver: Value<'tcx>, method: Spur, args: Vec<Value<'tcx>> },
    Field { receiver: Value<'tcx>, name: Spur },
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
    Return,
    Jump(BlockId),
    Branch { cond: TempId, then_block: BlockId, else_block: BlockId },
    Unreachable,
}

new_key_type! { pub struct BlockId; }

#[derive(Debug, Clone)]
pub struct BasicBlock<'tcx> {
    pub instructions: Vec<Instruction<'tcx>>,
    pub terminator: Terminator,
}

#[derive(Debug, Clone)]
pub struct Cfg<'tcx> {
    pub entry_block: BlockId,
    pub blocks: slotmap::SlotMap<BlockId, BasicBlock<'tcx>>,
}

#[derive(Debug, Clone)]
pub struct MirProgram<'tcx> {
    pub procs: HashMap<Spur, Cfg<'tcx>>,
    pub startup: Option<Cfg<'tcx>>,
}
```

### MirLower — Consuming the New HIR Tree

Key difference from the old plan: the HIR is now a tree with `Box` pointers, not a flat arena with `HirExprId` indices. `lower_expr` receives `&HirExpr<'tcx>` (a reference to the expression node) and recursively lowers children by dereferencing `Box` pointers.

```rust
/// Lowers a HIR program into MIR.
pub struct MirLower<'tcx> {
    next_temp: u32,
    locals: HashMap<Spur, TempId>,
    /// Phase marker — not needed since types are embedded directly
}

impl<'tcx> MirLower<'tcx> {
    pub fn new() -> Self {
        MirLower { next_temp: 0, locals: HashMap::new() }
    }

    /// Lower the entire HIR program to MIR.
    pub fn lower(&mut self, hir: &HirProgram<'tcx>) -> MirProgram<'tcx> {
        let mut procs = HashMap::new();
        let mut startup = None;
        for item in &hir.items {
            match self.lower_item(item) {
                ItemResult::Proc(name, cfg) => { procs.insert(name, cfg); }
                ItemResult::Startup(cfg) => { startup = Some(cfg); }
            }
        }
        MirProgram { procs, startup }
    }

    fn alloc_temp(&mut self) -> TempId { ... }

    fn lower_item(&mut self, item: &HirItem<'tcx>) -> ItemResult { ... }
    fn lower_block(&mut self, block: &HirBlock<'tcx>, cfg: &mut Cfg<'tcx>, current: BlockId) -> Option<Value<'tcx>> { ... }
    fn lower_expr(&mut self, expr: &HirExpr<'tcx>, cfg: &mut Cfg<'tcx>, current: BlockId) -> Value<'tcx> { ... }
}
```

### Expression Lowering (lower_expr)

`lower_expr` takes `&HirExpr<'tcx>` and returns `Value<'tcx>`. The type is already on the expression — no side table lookup needed.

```
HirExprKind::Lit(lit) => Value::Const(lit.clone())
  // Type is expr.ty — available but not needed for Const

HirExprKind::Path(name) => {
    let src = self.locals.get(name).copied()
        .expect("unresolved name in MIR lowering");
    let dst = self.alloc_temp();
    push Instruction(Copy(Value::Temp(src, expr.ty)));
    Value::Temp(dst, expr.ty)
}

HirExprKind::Binary { op, lhs, rhs } => {
    let lhs_val = self.lower_expr(lhs, cfg, current);
    let rhs_val = self.lower_expr(rhs, cfg, current);
    let dst = self.alloc_temp();
    push Instruction { dst, op: Op::Binary { op: *op, lhs: lhs_val, rhs: rhs_val } };
    Value::Temp(dst, expr.ty)
}

HirExprKind::If { cond, then, else_ } => {
    // Diamond CFG: cond → then/else → join with shared temp (no Phi)
    let cond_val = self.lower_expr(cond, cfg, current);
    let result_temp = self.alloc_temp();
    let (then_b, else_b, join_b) = create three blocks;
    set current terminator to Branch { cond: cond_temp, then: then_b, else: else_b };
    // Lower then branch
    let then_val = self.lower_expr(then, cfg, then_b);
    push Instruction(Copy(then_val)) to then_b with dst: result_temp;
    set then_b terminator to Jump(join_b);
    // Lower else branch
    let else_val = if let Some(else_) = else_ { self.lower_expr(else_, ...) } else { unit };
    push Instruction(Copy(else_val)) to else_b with dst: result_temp;
    set else_b terminator to Jump(join_b);
    // Return from join point
    Value::Temp(result_temp, expr.ty)  // and set current_block = join_b
}

HirExprKind::Block(block) => {
    // Nested block in expression position
    match self.lower_block(block, cfg, current) {
        Some(val) => val,
        None => Value::Const(Literal::Bool(false)), // unit
    }
}

HirExprKind::Call { callee, args } => {
    // Callee must be a Path for Phase 4a
    let callee_name = match &callee.kind {
        HirExprKind::Path(name) => *name,
        _ => panic!("indirect calls not yet supported"),
    };
    let arg_vals: Vec<Value<'tcx>> = args.iter()
        .map(|a| self.lower_expr(a, cfg, current))
        .collect();
    let dst = self.alloc_temp();
    push Instruction { dst, op: Op::Call { callee: callee_name, args: arg_vals } };
    Value::Temp(dst, expr.ty)
}

HirExprKind::MethodCall { callee, method, args } => {
    let receiver_val = self.lower_expr(callee, cfg, current);
    let arg_vals: Vec<Value> = args.iter().map(|a| self.lower_expr(a, ...)).collect();
    let dst = self.alloc_temp();
    push Instruction { dst, op: Op::MethodCall { receiver: receiver_val, method: *method, args: arg_vals } };
    Value::Temp(dst, expr.ty)
}

HirExprKind::Field { receiver, name } => {
    let receiver_val = self.lower_expr(receiver, cfg, current);
    let dst = self.alloc_temp();
    push Instruction { dst, op: Op::Field { receiver: receiver_val, name: *name } };
    Value::Temp(dst, expr.ty)
}

HirExprKind::Paren(inner) => self.lower_expr(inner, cfg, current)
```

### Block and Statement Lowering

```rust
fn lower_block(&mut self, block: &HirBlock<'tcx>, cfg: &mut Cfg<'tcx>, current: BlockId) -> Option<Value<'tcx>> {
    let mut last_val = None;
    for stmt in &block.stmts {
        match stmt {
            HirStmt::Expr(expr) => {
                last_val = Some(self.lower_expr(expr, cfg, current));
            }
            HirStmt::Block(nested) => {
                last_val = self.lower_block(nested, cfg, current);
            }
            HirStmt::Binding { name, value } => {
                let val = self.lower_expr(value, cfg, current);
                let dst = self.alloc_temp();
                cfg.blocks[current].instructions.push(Instruction {
                    dst,
                    op: Op::Copy(val),
                });
                self.locals.insert(*name, dst);
                last_val = Some(Value::Temp(dst, value.ty));
            }
        }
    }
    last_val
}
```

### Item Lowering

```rust
fn lower_item(&mut self, item: &HirItem<'tcx>) -> ItemResult {
    match item {
        HirItem::ProcDef { name, params, ret_ty: _, body } => {
            let mut cfg = Cfg {
                entry_block: cfg.blocks.insert(BasicBlock { instructions: vec![], terminator: Terminator::Unreachable }),
