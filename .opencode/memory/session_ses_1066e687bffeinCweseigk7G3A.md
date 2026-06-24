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
Update the TypeChecker implementation in `rail-core/src/semantic/type_check.rs` at `/home/pontes/rail` to work with the refactored HIR types.

## Context

HIR has been refactored in `hir.rs`:
- `HirExprId` and `TyIdx` types removed
- All HIR types now have `'tcx` lifetime
- `HirExpr { ty: Ty<'tcx> }` instead of `HirExpr { ty: TyIdx }`
- `HirStmt::Expr(HirExpr<'tcx>)` instead of `HirStmt::Expr(HirExprId)`
- `HirStmt::Binding { value: HirExpr<'tcx> }` instead of `HirExprId`
- `HirExprKind` variants use `Box<HirExpr<'tcx>>` for children instead of `HirExprId`
- `HirProgram` has no `hir_exprs` or `type_table`
- `HirItem::ProcDef { params: Vec<(Spur, Ty<'tcx>)>, ret_ty: Option<Ty<'tcx>> }`

## What needs to change in type_check.rs

### 1. Import line (around line 34)
Change:
```rust
use super::hir::{HirBlock, HirExpr, HirExprId, HirExprKind, HirItem, HirProgram, HirStmt, TyIdx};
```
To:
```rust
use super::hir::{HirBlock, HirExpr, HirExprKind, HirItem, HirProgram, HirStmt};
```

### 2. TypeChecker struct (around line 295-315)
Remove these fields:
- `hir_exprs: Vec<HirExpr>` — no longer needed
- `type_table: Vec<Ty<'tcx>>` — no longer needed

Remove these helper methods:
- `record_type()` — completely remove
- `push_hir_expr()` — completely remove if it existed

### 3. TypeChecker::new() (around line 330-345)
Remove initialization of `hir_exprs` and `type_table`.

### 4. check_program() (around line 355-370)
Change:
```rust
HirProgram {
    items: std::mem::take(&mut self.hir_items),
    hir_exprs: std::mem::take(&mut self.hir_exprs),
    type_table: std::mem::take(&mut self.type_table),
}
```
To:
```rust
HirProgram {
    items: std::mem::take(&mut self.hir_items),
}
```

### 5. check_proc() — params types
Where params are constructed (around line 538), change:
```rust
let params: Vec<(Spur, TyIdx)> = ...
```
To:
```rust
let params: Vec<(Spur, Ty<'tcx>)> = ...  // Ty<'tcx> directly, not TyIdx
```

Where `ret_ty` is set, change from:
```rust
ret_ty: Some(recorded_ty_idx),
```
To:
```rust
ret_ty: Some(resolved_ty),
```

### 6. infer_expr() signature (around line 657)
Change from:
```rust
fn infer_expr(&mut self, expr: &'bump Expr<'bump>, decl_types: &mut HashMap<NodeId, Ty<'tcx>>) -> (Ty<'tcx>, HirExprId) {
```
To:
```rust
fn infer_expr(&mut self, expr: &'bump Expr<'bump>, decl_types: &mut HashMap<NodeId, Ty<'tcx>>) -> HirExpr<'tcx> {
```

The return value is now just `HirExpr<'tcx>` — no tuple.

### 7. infer_expr() body — each match arm

The core mechanical change: instead of pushing to `self.hir_exprs` and returning `(ty, id)`, construct and return `HirExpr { kind, ty }` directly.

**Old pattern** (for Binary):
```rust
let (lty, lhs_id) = self.infer_expr(lhs, decl_types);
let (rty, rhs_id) = self.infer_expr(rhs, decl_types);
// ... check types ...
let expr_ty = self.int_ty();
let id = self.push_hir_expr(HirExpr {
    kind: HirExprKind::Binary { op, lhs: lhs_id, rhs: rhs_id },
    ty: self.record_type(expr_ty),
});
(expr_ty, id)
```

**New pattern**:
```rust
let lhs_expr = self.infer_expr(lhs, decl_types);
let rhs_expr = self.infer_expr(rhs, decl_types);
// ... check types ...
let expr_ty = self.int_ty();
(HirExpr {
    kind: HirExprKind::Binary {
        op,
        lhs: Box::new(lhs_expr),
        rhs: Box::new(rhs_expr),
    },
    ty: expr_ty,
}, expr_ty)
```

Wait — the return type is now `HirExpr<'tcx>` not `(Ty, HirExprId)`:
```rust
HirExpr {
    kind: HirExprKind::Binary { op, lhs: Box::new(lhs_expr), rhs: Box::new(rhs_expr) },
    ty: expr_ty,
}
```

**Similar changes for all other HirExprKind variants:**
- `Lit(lit)` → `HirExpr { kind: HirExprKind::Lit(lit), ty: lit_ty }`
- `Path(...)` → `HirExpr { kind: HirExprKind::Path(name), ty: resolved_ty }`
- `Unary { op, expr }` → wrap operand in `Box::new(self.infer_expr(operand, ...))`
- `If { cond, then, else_ }` → wrap each in `Box::new(...)`
- `Block(block)` → `HirExpr { kind: HirExprKind::Block(self.infer_block(...)), ty: ... }`
- `Call { callee, args }` → wrap callee in `Box::new(...)`, args as `Vec<HirExpr>` (not `Vec<HirExprId>`)
- `MethodCall` — same pattern as Call
- `Field` — wrap receiver in `Box::new(...)`
- `Paren(inner)` → `HirExpr { kind: HirExprKind::Paren(Box::new(self.infer_expr(inner, ...))), ty }`

### 8. infer_block() signature
Change from returning `(Ty<'tcx>, HirBlock)` to `HirBlock<'tcx>`:
```rust
fn infer_block(&mut self, block: &'bump Block<'bump>, decl_types: &mut HashMap<NodeId, Ty<'tcx>>) -> HirBlock<'tcx> {
```

Each statement in the block changes:
- `HirStmt::Expr(expr_id)` → `HirStmt::Expr(self.infer_expr(expr, ...))`
- `HirStmt::Block(nested)` → `HirStmt::Block(self.infer_block(nested, ...))`
- `HirStmt::Binding { name, value }` → `HirStmt::Binding { name, value: self.infer_expr(expr, ...) }`

### 9. check_proc() return
The `check_proc` method may need adjustments since it constructs `HirItem::ProcDef` with the new types.

### 10. check_stmt()
If `check_stmt` exists, update its return type similarly.

### 11. Other places
Search for all occurrences of `self.hir_exprs.push(`, `self.record_type(`, `self.type_table.push(`, `HirExprId`, `TyIdx`, and `self.push_hir_expr` in type_check.rs. These all need to be updated.

## Important compile errors to look for

Run `cargo build -p rail-core` to find errors. Common issues:
1. `HirExprId` no longer exists — any reference to it needs updating
2. `TyIdx` no longer exists — any reference needs to use `Ty<'tcx>` directly
3. `HirExpr<'tcx>` needs lifetime parameter everywhere
4. `self.hir_exprs.push(...)` no longer exists
5. `self.type_table.push(...)` no longer exists
6. `self.record_type(...)` no longer exists
7. `self.push_hir_expr(...)` no longer exists
8. `.ty` field is now `Ty<'tcx>` not `TyIdx`
9. `hir.type_table[idx]` no longer exists — types are on expressions directly
10. `self.hir_exprs[id]` no longer exists

## Strategy

Do a single pass: fix one error at a time by running `cargo build -p rail-core` repeatedly. The errors will cascade — fixing the return type of `infer_expr` will fix most of them. Focus on the core pattern change (return HirExpr directly) and everything else follows.

---

ASSISTANT:
I'll start by reading the current files to understand what needs to change.

---

ASSISTANT:
Let me read the rest of the file (it was truncated at line 1287):

---

ASSISTANT:
Let me check what else references the old types across the codebase:

---

ASSISTANT:
Good — all references are internal to `type_check.rs`. Let me also check if `railc` or other crates reference these types:

---

ASSISTANT:
Let me check `session.rs` to see if it references any of the old types:

---

ASSISTANT:
`session.rs` doesn't reference the old types — no changes needed there. Now I'll start implementing the refactor systematically. Let me begin with the surgical edits.

**Edit 1:** Fix the import line.

---

ASSISTANT:
Plan is confirmed. Let me proceed with the edits. I'll start with the simpler changes and work up to the big `infer_expr` rewrite.

**Edit 1:** Import line.

---

ASSISTANT:
I had the wrong hash. Let me retry:

---

ASSISTANT:
Now **Edit 2:** Remove `hir_exprs` and `type_table` fields from TypeChecker struct, and update the doc comment.

---

ASSISTANT:
**Edit 2:** Remove `hir_exprs`, `type_table` fields, add `'tcx` to `hir_items`, and update doc comment.

---

ASSISTANT:
**Edit 3:** Remove `hir_exprs` and `type_table` initialization in `new()`.

---

ASSISTANT:
**Edit 4:** Remove `hir_exprs` and `type_table` from `HirProgram` construction in `check_program()`.

---

ASSISTANT:
**Edit 5:** Remove `record_type()` helper method.

---

ASSISTANT:
**Edit 6:** Update `check_proc` to use `Ty<'tcx>` directly.

---

ASSISTANT:
**Edit 7:** Update `check_stmt` — `infer_expr` now returns `HirExpr<'tcx>`, not `(Ty, HirExprId)`.

---

ASSISTANT:
**Edit 8:** Update `infer_block` return type.

---

ASSISTANT:
Now for the big edit — rewriting `infer_expr`. Let me read its current state:

---

ASSISTANT:
Now I'll replace the entire `infer_expr`, `push_hir_expr`, and `check_expr` section. This is the core change.

---

ASSISTANT:
Now update `check_items` call sites. Let me read the current state:

---

ASSISTANT:
Now let me try building to see what other errors remain:

---

ASSISTANT:
Two issues found. Let me fix them both:

**Fix 1:** Add `#[derive(Debug)]` to `HirExpr` in `hir.rs`.

---

ASSISTANT:
**Fix 2:** Fix the borrow-after-move in the Paren expression.

---

ASSISTANT:
Build succeeds. Now let me run tests:

---

ASSISTANT:
Now I need to update the tests. Let me read the test section:

---

ASSISTANT:
Let me get the exact whitespace of the test section:

---

ASSISTANT:
Let me compute hashes for all test edits at once:

---

ASSISTANT:
Now let me apply all 5 test edits:

---

ASSISTANT:
Let me check the `interner::resolve` function signature:

---

ASSISTANT:
Let me continue with the remaining test edits and then build to see if things work:

---

ASSISTANT:
Let me just build and run tests to see where we stand:

---

ASSISTANT:
The remaining errors show that edits 4 and 5 (test_hir_proc_params and test_hir_empty) didn't apply because their hashes went stale after earlier edits. I need to refresh them. Let me read the current state:

---

ASSISTANT:
The issue was trailing newline handling. Let me try again with precise content:

---

ASSISTANT:
Let me just use a Python script to make the remaining edits directly:

---

ASSISTANT:
One remaining fix — the `test_hir_binding` test needs `*name` instead of `name`:

---

ASSISTANT:
All 142 tests pass. Let me verify no `HirExprId` or `TyIdx` references remain:
