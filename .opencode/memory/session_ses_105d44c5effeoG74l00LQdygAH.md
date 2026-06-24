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
Create a detailed implementation plan for Phase 5 of the rail compiler at /home/pontes/rail.

## Phase 5: Composite Instantiation Lowering

### Decisions to trace (from DISCUSS.md)

D-11: `Op::MakeComposite { ty: Ty<'tcx>, args: Vec<Value<'tcx>> }` — add to MIR Op enum
D-12: `HirExprKind::MakeComposite { ty: Ty<'tcx>, args: Vec<HirExpr<'tcx>> }` — add to HIR
D-13: Named-to-positional resolution in type checker via `check_init_expr` method
D-14: `HirItem::Binding { name: Spur, value: HirExpr<'tcx> }` — for top-level init bindings
D-13 (MIR verify): MIR-level type verification pass

### Current codebase state

**HIR** (hir.rs): HirItem has ProcDef, Startup. HirExprKind has Lit, Path, Binary, Unary, If, Block, Call, MethodCall, Field, Paren. No composite representation.

**Type checker** (type_check.rs): 
- `check_items()` phase 2 handles `BindingKind::Init` at line 443 — validates args but produces NO HIR (no `hir_items.push`)
- `check_stmt()` at line 606 handles block-level bindings via `Stmt::Binding` calling `infer_expr`, but `infer_expr` can't handle InitExpr (no AST ExprKind for it)
- `check_items()` phase 1 (collect_declared_types) at line 396 already records the binding's type

**MIR** (mir.rs): Op has Binary, Unary, Call, MethodCall, Field, Copy. No MakeComposite. MirLower handles ProcDef + Startup items only.

### Implementation steps

**Step 1: HIR types** (hir.rs)
- Add `HirItem::Binding { name: Spur, value: HirExpr<'tcx> }` variant (D-14)
- Add `HirExprKind::MakeComposite { ty: Ty<'tcx>, args: Vec<HirExpr<'tcx>> }` variant (D-12)

**Step 2: Type checker — check_init_expr method** (type_check.rs)
- Add method that takes `&InitExpr<'bump>` and `decl_types`, returns `HirExpr<'tcx>` with `HirExprKind::MakeComposite`
- Handles positional args: infer each arg, produce HirExpr vec
- Handles named args: resolve to positional order using composite fields from type environment, then infer each value
- Wire into check_items `BindingKind::Init` handler: call check_init_expr, push `HirItem::Binding { name, value }` to hir_items
- Wire into check_stmt `Stmt::Binding`: add match arm for when value is an InitExpr

**Step 3: MIR types** (mir.rs)
- Add `Op::MakeComposite { ty: Ty<'tcx>, args: Vec<Value<'tcx>> }` variant (D-11)

**Step 4: MIR lowering** (mir.rs)
- In MirLower::lower_expr, add match arm for `HirExprKind::MakeComposite`
- Lower each arg expression to Value
- Emit `Instruction::MakeComposite { dst, op: Op::MakeComposite { ty, args } }`
- In MirLower::lower_item, add match arm for `HirItem::Binding` — create a Cfg with one block containing the MakeComposite instruction

**Step 5: MIR type verification** (mir.rs)
- Add `MirVerify` struct with a `verify(cfg: &Cfg) -> Vec<String>` method
- Check that MakeComposite arg types match expected types
- Check that binary op operands are Int types
- Check that unary op operand matches expected type
- Check that all Value::Temp references are to valid TempIds
- Return errors list; consumers can use this to validate lowering output

**Step 6: Tests**
- Unit tests for check_init_expr (type errors, named→positional resolution, empty composites)
- MIR lowering tests (Op::MakeComposite emitted correctly)
- Integration tests (full pipeline)
- MIR verification tests (well-typed checks pass, ill-typed fail)
- Edge cases: zero-field, singletons, nested inlines, startup block, composite value as field arg

### Wave structure

**Wave 1** (parallel):
- Step 1 (HIR types) — no deps
- Step 3 (MIR types) — no deps

**Wave 2** (depends on Wave 1):
- Step 2 (check_init_expr) — depends on Step 1
- Step 4 (MIR lowering) — depends on Steps 1, 3
- Step 5 (MIR verify) — depends on Step 3

**Wave 3** (depends on Wave 2):
- Step 6 (Tests) — depends on all above

Return the full PLAN.md content as text.

---

ASSISTANT:
Let me first load the session context and read the relevant source files to ground the plan in the actual codebase state.

---

ASSISTANT:
Now let me read the relevant source files to understand the current state.

---

ASSISTANT:
Good, files are under `rail-core/src/semantic/`. Let me read them along with the relevant AST, parser, and planning files.

---

ASSISTANT:
Let me read the rest of the type check file and check for existing planning state.

---

ASSISTANT:
Now let me read the planning state and understand the project better.

---

ASSISTANT:
Let me check how the optimizer module is wired and look at the lib.rs for the full compilation pipeline.

---

ASSISTANT:
Now I have a thorough understanding of the entire codebase. Let me produce the detailed PLAN.md.

---

ASSISTANT:
The implementation plan for Phase 5 has been written to `.planning/phases/phase-5/PLAN.md`. Here's a summary of what it covers:

## Phase 5 Plan — Composite Instantiation Lowering

**6 implementation steps** organized into 3 waves:

### Wave 1 (parallel)
- **Step 1** — Add `HirItem::Binding` and `HirExprKind::MakeComposite` variants to `semantic/hir.rs`
- **Step 3** — Add `Op::MakeComposite` variant to `optimizer/mir.rs`

### Wave 2 (depends on Wave 1)
- **Step 2** — `check_init_expr` method on `TypeChecker` in `semantic/type_check.rs`:
  - 3 new `TypeErrorKind` variants: `InitArgCount`, `InitArgType`, `InitUnknownField`
  - `find_composite` helper to look up composite definitions for field ordering
  - Named→positional resolution using the composite's field declaration order
  - Wiring into `check_items` `BindingKind::Init` handler to produce `HirItem::Binding`
- **Step 4** — MIR lowering: `lower_item` arm for `HirItem::Binding` (produces a proc-like CFG in the procs map), `lower_expr` arm for `HirExprKind::MakeComposite` (emits `Op::MakeComposite`)
- **Step 5** — `MirVerify` struct with `verify()` method for MIR well-typedness checking

### Wave 3 (depends on Wave 2)
- **Step 6** — 15+ tests across 4 categories: type checker init tests, MIR lowering tests, MIR verification tests, integration tests

**Key design decision**: Named-to-positional resolution happens in the type checker (not MIR lowering), because the type checker has access to composite definitions. MIR only ever sees `Op::MakeComposite` with positional args and already-inferred types.
</conversation_update>
