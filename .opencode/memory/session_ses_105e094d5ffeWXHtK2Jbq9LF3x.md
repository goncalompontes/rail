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
Continue the Phase 5 composite discussion. Record two new items:

## Decision Captured

D-11: **Op::MakeComposite** — One MIR variant for composite construction: `Op::MakeComposite { ty: Ty<'tcx>, args: Vec<Value<'tcx>> }`. Named construction resolved to positional during lowering.

## Constraint Captured

C-01: **EXRAIL const-eval requirement** — Since EXRAIL doesn't support runtime composite values, MakeComposite operations must be compile-time evaluable. All args to MakeComposite must be `Value::Const`. The MIR lowering should verify this (or the optimizer pass should fold them). This is a heads-up for future phases: composite construction will need constant propagation before codegen.

---

## Remaining Topics (ONE at a time)

### Topic 3: InitExpr lowering strategy
How does `let c = new Point(1, 2)` lower to MIR?

The type checker currently produces:
- `BindingKind::Init(InitExpr { ty, kind })` where kind is:
  - `InitKind::Positional(args)` — `new Type(arg1, arg2)`
  - `InitKind::Named(fields)` — `new Type { field1: val1 }`

The init_expr isn't yet represented in HIR. Options:
a) Add `HirExprKind::MakeComposite { .. }` — a new expression kind  
b) Lower `InitKind` during HIR production into a synthetic sequence  
c) Keep `BindingKind::Init` in HIR as `HirStmt::Binding { value: HirExpr { kind: MakeComposite, ... } }`

### Topic 4: Verification
What tests make Phase 5 done?

---

ASSISTANT:
Let me first check the current state of the Phase 5 discussion.

---

ASSISTANT:
Let me check existing memory for prior composite-related decisions to ensure D-11 is consistent.

---

ASSISTANT:
Now I have full context. Let me create the Phase 5 discussion file and record D-11, C-01, and start Topic 3.

---

ASSISTANT:
Now I have complete context. Let me write the Phase 5 discussion file with the recorded decisions and start Topic 3.

---

ASSISTANT:
Let me finalize writing the discussion file.

---

ASSISTANT:
D-11, D-12, D-13, D-14, and C-01 are recorded in `.planning/phases/phase-5/DISCUSS.md`.

Here is the first remaining topic:

---

Question:
**Accept the `check_init_expr` approach?** — A dedicated method on `TypeChecker` that produces `HirExprKind::MakeComposite`, called from both the top-level item handler (producing `HirItem::Binding`) and the block-level statement handler (producing `HirStmt::Binding`).

**Recommendation:** Yes — use a `check_init_expr` method.

**Rationale:**
- InitExpr is structurally different from any existing `ExprKind` — it carries an explicit type, `InitKind::Positional` vs `Named`, and `FieldValue::Ref` vs `Inline`. Folding this into `infer_expr` would require adding AST `ExprKind::Init` (which doesn't exist) and distorting the expression type hierarchy.
- A separate method keeps the type checker modular and mirrors how `BindingKind::Const` already works: `infer_expr` is called for the value expression, and the result is wrapped into a `HirStmt::Binding` by `check_stmt`.
- The method signature is natural:
  ```rust
  fn check_init_expr(
      &mut self,
      init: &'bump InitExpr<'bump>,
      decl_types: &HashMap<NodeId, Ty<'tcx>>,
  ) -> HirExpr<'tcx>
  ```
- For `FieldValue::Ref(ident)`, it resolves via `HirExprKind::Path(ident)` and looks up the type in `decl_types`.
- For `FieldValue::Inline(inner_init)`, it recurses.
- For `InitKind::Named`, it needs access to the composite definition to reorder fields. The type checker has the `composite_defs` or resolutions available already.

**Alternatives:**
- Add `ExprKind::Init` to AST and handle it in `infer_expr` — more invasive, changes parser, creates ambiguity since AST already separates `BindingKind::Init` from `ExprKind`.
- Handle inline in `check_items` / `check_stmt` without extracting a method — duplicated logic, harder to test.

**Default if no response:** Proceed with the `check_init_expr` approach.
</conversation_update>
