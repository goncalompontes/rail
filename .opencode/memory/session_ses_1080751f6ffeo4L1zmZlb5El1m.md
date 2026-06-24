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
Implement Step 6 of Phase 2: Produce HIR output from the TypeChecker during type inference.

## Context

Rail compiler at `rail-core/src/semantic/`. 

The HIR types are already defined in `rail-core/src/semantic/hir.rs` (created in Step 3) with types like `HirProgram`, `HirItem`, `HirProcDef`, `HirBlock`, `HirStmt`, `HirExpr`, `HirExprKind`, `HirExprId`, `TyIdx`, etc.

The TypeChecker in `type_check.rs` has been rewritten (Step 4) to use interned `Ty<'tcx>` types. It currently has these methods:
- `check_program(&mut self, program) -> Vec<TypeError>` — entry point
- `check_proc(&mut self, proc_data) -> Ty<'tcx>` — checks a single proc
- `infer_expr(&mut self, expr) -> Ty<'tcx>` — infers expression type
- `infer_block(&mut self, block) -> Ty<'tcx>` — infers block type
- `check_stmt(&mut self, stmt, block_ty) -> bool` — checks a statement, returns if it diverges

The `check_program` method is called from `Session::compile()` in `session.rs`.

## What to do

### 1. Add HIR-building state to TypeChecker

Add to the TypeChecker struct:
```rust
hir_exprs: Vec<HirExpr>,
hir_items: Vec<HirItem>,
type_table: Vec<Ty<'tcx>>,
```

Where:
- `hir_exprs` — flat expression arena: each `infer_expr` call pushes a `HirExpr` and returns its index as `HirExprId`
- `hir_items` — top-level items found during checking
- `type_table` — maps `TyIdx → Ty<'tcx>`: when a new type is encountered during inference, record it in the type table and return its index

### 2. Change TypeChecker method signatures

- `infer_expr` now returns `(Ty<'tcx>, HirExprId)` instead of just `Ty<'tcx>`
- `infer_block` now returns `(Ty<'tcx>, HirBlock)` instead of just `Ty<'tcx>`  
- `check_proc` now returns `(Ty<'tcx>, HirProcDef)` or pushes to `hir_items` internally
- `check_program` now returns `(Vec<TypeError>, HirProgram)` instead of `Vec<TypeError>`
- `check_stmt` may need minor adjustments

### 3. Implement HIR construction logic in each method

**infer_expr**: After computing the type, construct the corresponding `HirExprKind`:
- `ExprKind::Lit(lit)` → `HirExprKind::Lit(lit)`
- `ExprKind::Path(path)` → `HirExprKind::Path(resolved_name)`
- `ExprKind::Binary { op, lhs, rhs }` → recursively infer lhs, rhs → `HirExprKind::Binary { op, lhs: lhs_id, rhs: rhs_id }`
- `ExprKind::Unary { op, expr }` → `HirExprKind::Unary { op, operand: expr_id }`
- `ExprKind::If { cond, then, else_ }` → `HirExprKind::If { cond: cond_id, then: then_id, else_: else_id }`
- `ExprKind::Block(block)` → `HirExprKind::Block(infer_block(block))`
- `ExprKind::Call { callee, args }` → `HirExprKind::Call { callee: callee_id, args: arg_ids }`
- `ExprKind::Field { receiver, name }` → `HirExprKind::Field { receiver: recv_id, name }`
- `ExprKind::Paren(inner)` → `HirExprKind::Paren(inner_id)`

Assign the inferred `Ty<'tcx>` to the expression's `ty: TyIdx` field (you'll need to record it in the type table).

**infer_block**: Build `HirBlock { stmts }` where each statement produces a `HirStmt`.

**check_proc**: Build `HirProcDef { name, params, ret_ty, body }`.

**check_program**: Collect all items into `HirProgram { items }`.

### 4. Add a type table arena

Add a helper to TypeChecker:
```rust
fn record_type(&mut self, ty: Ty<'tcx>) -> TyIdx {
    let idx = self.type_table.len();
    self.type_table.push(ty);
    idx
}
```

### 5. Update Session::compile()

In `session.rs`, update the call to `check_program` to destructure the new return type:
```rust
let (type_errors, hir) = type_checker.check_program(program);
```

And store the HIR in `CompileOutput` (but you can defer full wiring to Step 7 — for now just accept the tuple return locally).

### Important notes

- The HIR must be **owned** (no bumpalo references, no `'tcx` lifetime on the HIR types). `TyIdx` indices point into the type table which is separate.
- The `HirProgram` returned from `check_program` must own all its data (Vec<HirItem>, Vec<HirExpr>, etc.)
- `HirExprId` is `usize` — just the index into `self.hir_exprs` after pushing a new expression.
- The type table (`Vec<Ty<'tcx>>`) IS tied to the arena lifetime, so it should accompany the HIR program.

### Verification

```bash
cargo build -p rail-core 2>&1
```

The build should compile. Return the build output.

---

ASSISTANT:
Let me first read the current type_check.rs, hir.rs, session.rs, and the AST expression types to understand what I'm working with.

---

ASSISTANT:
Now let me see the `ResolvedDef` and `ModuleData` types from the resolution module, and the `lib.rs` to understand the crate structure.

---

ASSISTANT:
Now I have a clear picture of the codebase. The HIR file doesn't exist yet — I need to create it alongside the changes. Let me implement the plan.

I'll create `hir.rs` with the HIR types, then modify `type_check.rs` to produce HIR output, update `mod.rs`, and finally `session.rs`.

---

ASSISTANT:
Now update `mod.rs` to include the new `hir` module:

---

ASSISTANT:
Continue implementing. Now update `type_check.rs` — add HIR state to the struct, change method signatures, and implement HIR construction:

---

ASSISTANT:
Now update `mod.rs`:

---

ASSISTANT:
Now rewrite `type_check.rs` with HIR-building support:

---

ASSISTANT:
Now update `session.rs` to handle the new return type:

---

ASSISTANT:
Now let's build and verify:

---

ASSISTANT:
There are compiler errors to fix. Let me address them:

---

ASSISTANT:
Let me read the specific error locations to fix them precisely:

---

ASSISTANT:
Let me just rebuild to see the remaining errors after the sed fixes:

---

ASSISTANT:
Two remaining errors. Let me fix both:

---

ASSISTANT:
Now fix the session.rs lifetime issue:

---

ASSISTANT:
One more fix: `Literal` is not `Copy`, need to clone:

---

ASSISTANT:
Build succeeds. Now let me run the tests:

---

ASSISTANT:
All 137 tests pass. Let me also check if `railc` needs any updates:

---

ASSISTANT:
Full workspace builds clean. Let me run `cargo clippy` for a final check:

---

ASSISTANT:
All 9 clippy warnings are pre-existing in the codebase (not from my changes). No new warnings or errors.

---

ASSISTANT:
Step 6 is complete. Here's a summary:

## Files changed

| File | Lines | Change |
|------|-------|--------|
| `rail-core/src/semantic/hir.rs` | 147 | **Created** — HIR types (HirProgram, HirItem, HirBlock, HirStmt, HirExpr, HirExprKind, HirExprId, TyIdx) |
| `rail-core/src/semantic/mod.rs` | 4 | Added `pub mod hir;` |
| `rail-core/src/semantic/type_check.rs` | 1431 | **Rewritten** — added HIR-building state, changed method signatures, inline type-checking logic in `infer_expr`, extracted `check_stmt`, `check_proc` pushes to `hir_items`, `check_program` returns `(Vec<TypeError>, HirProgram)` |
| `rail-core/src/semantic/session.rs` | 123 | Updated `CompileOutput` to include `hir: HirProgram<'tcx>`, updated `compile()` for new return type |

## Key design decisions

- **HIR types are owned** (no bumpalo references, no `'tcx` lifetime on HirExpr/HirBlock/etc.)
- `HirProgram<'tcx>` has the `'tcx` lifetime only because it carries `type_table: Vec<Ty<'tcx>>`
- `TyIdx` (usize) indexes into the type table instead of using Ty references directly
- `HirExprId` (usize) indexes into the flat expression arena
- `infer_expr` returns `(Ty<'tcx>, HirExprId)` — constructs a HirExpr for every AST expression
- `infer_block` returns `(Ty<'tcx>, HirBlock)` — collects HirStmts
- `check_stmt` extracted as a standalone method
- `infer_binary`, `infer_unary`, `infer_if`, `infer_call`, etc. are inlined into `infer_expr` (avoids passing HirExprIds around unnecessarily)
- `push_hir_expr` convenience helper for cases where early return is needed (proc call optimization path)
- `record_type` helper adds types to the table and returns TyIdx

## Verification

- `cargo build -p rail-core` — **passes** (no errors, no new warnings)
- `cargo build` (full workspace) — **passes**
- `cargo test -p rail-core` — **137 passed, 0 failed, 6 ignored** (unchanged)
</conversation_update>
