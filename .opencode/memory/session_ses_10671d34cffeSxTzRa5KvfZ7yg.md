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
Create a brief implementation plan for refactoring HIR in the rail compiler at /home/pontes/rail.

## Task

Refactor HIR to embed types directly and remove side tables. This was already agreed in D-06: "HIR should be refactored to embed spans and types directly, replacing HirExprId indirection with resolved identifiers inline."

## Current HIR types (hir.rs)

```rust
pub type HirExprId = usize;
pub type TyIdx = usize;

pub struct HirProgram<'tcx> {
    pub items: Vec<HirItem>,
    pub hir_exprs: Vec<HirExpr>,       // side table — remove
    pub type_table: Vec<Ty<'tcx>>,     // side table — remove
}

pub enum HirItem {
    ProcDef { name: Spur, params: Vec<(Spur, TyIdx)>, ret_ty: Option<TyIdx>, body: HirBlock },
    Startup(HirBlock),
}

pub struct HirBlock { pub stmts: Vec<HirStmt> }

pub enum HirStmt {
    Expr(HirExprId),          // replace with direct HirExpr
    Block(HirBlock),
    Binding { name: Spur, value: HirExprId },  // replace with direct HirExpr
}

pub struct HirExpr {
    pub kind: HirExprKind,
    pub ty: TyIdx,             // replace with Ty<'tcx>
}

pub enum HirExprKind {
    Lit(Literal),
    Path(Spur),
    Binary { op: BinaryOp, lhs: HirExprId, rhs: HirExprId },  // replace with Box<HirExpr>
    Unary { op: UnaryOp, operand: HirExprId },                 // replace with Box<HirExpr>
    If { cond: HirExprId, then: HirExprId, else_: Option<HirExprId> },  // Box
    Block(HirBlock),
    Call { callee: HirExprId, args: Vec<HirExprId> },          // Box+Vec
    MethodCall { callee: HirExprId, method: Spur, args: Vec<HirExprId> },
    Field { receiver: HirExprId, name: Spur },
    Paren(HirExprId),
}
```

## Target HIR types

```rust
pub struct HirProgram<'tcx> {
    pub items: Vec<HirItem<'tcx>>,
    // NO hir_exprs, NO type_table — types embedded directly
}

pub enum HirItem<'tcx> {
    ProcDef { name: Spur, params: Vec<(Spur, Ty<'tcx>)>, ret_ty: Option<Ty<'tcx>>, body: HirBlock<'tcx> },
    Startup(HirBlock<'tcx>),
}

pub struct HirBlock<'tcx> { pub stmts: Vec<HirStmt<'tcx>> }

pub enum HirStmt<'tcx> {
    Expr(HirExpr<'tcx>),     // embedded directly
    Block(HirBlock<'tcx>),
    Binding { name: Spur, value: HirExpr<'tcx> },  // embedded directly
}

pub struct HirExpr<'tcx> {
    pub kind: HirExprKind<'tcx>,
    pub ty: Ty<'tcx>,           // embedded directly
}

pub enum HirExprKind<'tcx> {
    Lit(Literal),
    Path(Spur),
    Binary { op: BinaryOp, lhs: Box<HirExpr<'tcx>>, rhs: Box<HirExpr<'tcx>> },
    Unary { op: UnaryOp, operand: Box<HirExpr<'tcx>> },
    If { cond: Box<HirExpr<'tcx>>, then: Box<HirExpr<'tcx>>, else_: Option<Box<HirExpr<'tcx>>> },
    Block(HirBlock<'tcx>),
    Call { callee: Box<HirExpr<'tcx>>, args: Vec<HirExpr<'tcx>> },
    MethodCall { callee: Box<HirExpr<'tcx>>, method: Spur, args: Vec<HirExpr<'tcx>> },
    Field { receiver: Box<HirExpr<'tcx>>, name: Spur },
    Paren(Box<HirExpr<'tcx>>),
}
```

Key changes:
- All HIR types gain `'tcx` lifetime from embedded `Ty<'tcx>`
- `TyIdx` removed — types stored directly
- `HirExprId` removed — child expressions embedded via `Box<HirExpr>` (tree, not arena)
- `HirProgram` loses `hir_exprs` and `type_table` fields
- `HirStmt::Expr(HirExprId)` → `HirStmt::Expr(HirExpr<'tcx>)`
- `HirStmt::Binding { value: HirExprId }` → `HirStmt::Binding { value: HirExpr<'tcx> }`

## TypeChecker changes (type_check.rs)

The TypeChecker currently builds HIR by:
1. Pushing to `self.hir_exprs: Vec<HirExpr>` — replace with constructing `HirExpr` at point of use
2. Using `record_type()` to push to `self.type_table` — replace with embedding Ty directly
3. Returning `(Ty<'tcx>, HirExprId)` from `infer_expr` — replace with `HirExpr<'tcx>`
4. Returning `(Ty<'tcx>, HirBlock)` from `infer_block` — now `HirBlock<'tcx>` (auto-adjusted)
5. Using `push_hir_expr` helper — remove
6. `check_program` returns `HirProgram<'tcx>` directly (no separate type_table)

For recursive types, child expressions use `Box::new(expr)`. The TypeChecker's `infer_expr` will create `Box::new(HirExpr { kind: ..., ty: ... })` and return the `HirExpr` by value.

## Test changes

Tests in the `#[cfg(test)]` module at the bottom of type_check.rs that destructure HIR (the 4 tests from Step 10 and test_hir_empty) need update:
- Access patterns change from `hir.hir_exprs[expr_id]` to direct field access
- `hir.type_table` no longer exists — types are on expressions directly
- `HirItem::ProcDef { params: Vec<(Spur, TyIdx)> }` → `Vec<(Spur, Ty<'tcx>)>`
- Comparisons like `*hir.type_table[ret_ty.unwrap()] == TyKind::Int` become `*ret_ty == TyKind::Int`

## Steps

Plan 3 steps:
1. Update `hir.rs` types (the type definitions)
2. Update `type_check.rs` TypeChecker implementation (all infer_expr, check_proc, etc.)
3. Update tests

Return a short PLAN.md.

---

ASSISTANT:
Let me first check the current state of things before writing the plan.

---

ASSISTANT:
Now I have a clear picture. The HIR refactoring touches only two files:
- `rail-core/src/semantic/hir.rs` — type definitions
- `rail-core/src/semantic/type_check.rs` — implementation + tests

`session.rs` stores `HirProgram<'tcx>` but doesn't destructure it — it auto-adjusts. Let me write the plan.

---

ASSISTANT:
Plan written to `.planning/phases/phase-4/PLAN.md` (this replaces the existing plan — the MIR lowering steps 1-9 are superseded by this HIR refactoring step, after which the MIR lowering can proceed with the refactored types).

**Summary of the 3 sub-steps:**

| Step | File | Change |
|------|------|--------|
| **3a** | `hir.rs` | Add `'tcx` to all types, replace `HirExprId`→`Box<HirExpr>`, replace `TyIdx`→`Ty<'tcx>`, remove side tables from `HirProgram` |
| **3b** | `type_check.rs` | Remove `record_type`/`push_hir_expr`, return `HirExpr` by value from `infer_expr`, wrap children in `Box::new()` |
| **3c** | `type_check.rs` tests | Update 5 tests to access expressions/types directly instead of through side tables |

The key mechanical pattern: instead of pushing to `self.hir_exprs` and returning a `HirExprId`, `infer_expr` now returns `HirExpr<'tcx>` directly, and each variant wraps child expressions in `Box::new(...)`.
</conversation_update>
