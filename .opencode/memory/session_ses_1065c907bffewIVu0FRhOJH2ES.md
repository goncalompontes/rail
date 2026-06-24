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
I need you to completely replace the file `.planning/phases/phase-4/PLAN.md` at `/home/pontes/rail` with new content. The current file is stale (old HIR refactoring plan) and needs to be replaced with the updated MIR lowering plan.

Delete the current file and write a new one with this exact content:

```
# Plan: Phase 4 — HIR Refactoring + MIR Lowering

## Overview

Phase 4 has two parts:
1. **HIR refactoring** (DONE) - embed types directly into HIR tree, remove side tables
2. **MIR lowering** (current) - lower HIR into a CFG-based MIR using basic blocks, instructions, terminators

## Part 1: HIR Refactoring (DONE - verified, 142 tests pass)

### Changes Made

**rail-core/src/semantic/hir.rs** (126 to 110 lines):
- Removed HirExprId and TyIdx type aliases
- All HIR types now generic over 'tcx
- HirProgram no longer has hir_exprs or type_table fields
- HirStmt::Expr(HirExpr) instead of HirStmt::Expr(HirExprId)
- HirExpr { ty: Ty } instead of HirExpr { ty: TyIdx }
- Child expressions use Box<HirExpr> (tree) instead of HirExprId
- args: Vec<HirExpr> instead of Vec<HirExprId>

**rail-core/src/semantic/type_check.rs** (80 lines changed):
- Removed hir_exprs and type_table from TypeChecker
- infer_expr() returns HirExpr by value
- Child expressions wrapped in Box::new()

---

## Part 2: MIR Lowering

### Module Structure

```
rail-core/src/
  optimizer/
    mod.rs      # pub mod mir; pub mod passes;
    mir.rs      # MIR types + lowering logic
    passes.rs   # placeholder
  lib.rs        # add pub mod optimizer;
```

### MIR Types (rail-core/src/optimizer/mir.rs)

```
TempId(u32)
Value<'tcx> = Const(Literal) | Temp(TempId, Ty<'tcx>)
Op<'tcx> = Binary | Unary | Call | MethodCall | Field | Copy
Instruction<'tcx> { dst: TempId, op: Op<'tcx> }
Terminator = Return | Jump(BlockId) | Branch { cond, then_block, else_block } | Unreachable
BlockId (slotmap key)
BasicBlock<'tcx> { instructions: Vec<Instruction<'tcx>>, terminator: Terminator }
Cfg<'tcx> { entry_block: BlockId, blocks: SlotMap<BlockId, BasicBlock<'tcx>> }
MirProgram<'tcx> { procs: HashMap<Spur, Cfg<'tcx>>, startup: Option<Cfg<'tcx>> }
```

### MirLower Design

MirLower consumes the new HIR tree. No side tables - types are already on expressions.

```
pub struct MirLower {
    next_temp: u32,
    locals: HashMap<Spur, TempId>,
}

lower(&mut self, hir: &HirProgram<'tcx>) -> MirProgram<'tcx>
lower_item(&mut self, item: &HirItem<'tcx>) -> (Spur, Cfg<'tcx>)
lower_block(&mut self, block: &HirBlock<'tcx>, cfg, current) -> Option<Value<'tcx>>
lower_expr(&mut self, expr: &HirExpr<'tcx>, cfg, current) -> Value<'tcx>
```

Expr lowering maps each HirExprKind to MIR instructions:
- Lit -> Value::Const
- Path -> lookup in locals, emit Copy
- Binary/Unary -> recursively lower children, emit Op
- If -> diamond CFG with shared temp (no Phi, D-08)
- Block -> inline via lower_block
- Call/MethodCall/Field -> emit Op
- Paren -> pass through

### Implementation Steps

**Step 1** - Module scaffolding: create optimizer/mod.rs (+ passes.rs stub), add pub mod optimizer to lib.rs
**Step 2** - MIR type definitions in optimizer/mir.rs
**Step 3** - MirLower implementation
**Step 4** - Tests: lower_to_mir helper + per-kind tests

### Success Criteria

- [ ] cargo build -p rail-core compiles with no errors
- [ ] cargo test -p rail-core passes all tests including MIR tests
- [ ] MIR types embed Ty directly
- [ ] Zero changes to semantic/ module
```

After writing, verify the file starts with "# Plan: Phase 4 - HIR Refactoring + MIR Lowering" (not "Step 3"). Use `head -1` to confirm.

---

ASSISTANT:
Done. File replaced successfully. The first line reads:

```
# Plan: Phase 4 — HIR Refactoring + MIR Lowering
```

The old stale plan (110 lines, Step 3 refactoring) has been fully replaced with the updated Phase 4 plan covering both the completed HIR refactoring and the current MIR lowering work.
</conversation_update>
