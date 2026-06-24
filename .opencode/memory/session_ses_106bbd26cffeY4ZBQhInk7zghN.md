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
Perform a targeted code review of the latest changes in `rail-core/src/semantic/type_check.rs` at /home/pontes/rail.

The recent changes (Phase 3 fixup) addressed two HIGH findings from the prior review:

1. **Fixed HIR test source inputs**: 4 HIR tests `test_hir_literal_int`, `test_hir_binding`, `test_hir_binary`, `test_hir_proc_params` had their source strings fixed (added `;` after expression statements) and their `#[ignore]` annotations removed. They now actually run and pass.

2. **Fixed test helpers**: Both `type_check_source` and `type_check_to_hir` now panic on parse failure instead of silently returning empty results. This also uncovered and fixed 9 additional tests with broken inputs.

Review specifically:
- Are the HIR test assertions correct? They check `hir.items`, `hir.hir_exprs`, `hir.type_table` for the expected structure.
- Do the helper panics correctly catch parse/resolution errors?
- Are there any remaining silent-failure paths in test code?
- Is the `test_unknown_type` test properly converted (it relies on resolution failing first)?

Return PASS if no CRITICAL or HIGH findings. FAIL otherwise.

---

ASSISTANT:
Let me check the resolver to verify whether it catches `Zzz` in type position, since the `test_unknown_type` test depends on this.

---

ASSISTANT:
Now I have full clarity on the code and can verify every piece. Let me compile the review.

## Code Review Report

### ✅ PASS

No CRITICAL or HIGH findings. Here's the detailed verification:

**1. HIR test assertions — CORRECT**

Each test correctly destructures and asserts the HIR output:

| Test | Key assertion | Verification |
|------|--------------|--------------|
| `test_hir_literal_int` | `Lit(Literal::Int(42))` type `Int` | Parser creates `Literal::Int(n as i64)`, pattern `Literal::Int(42)` coerces to `i64` match. `TyKind::Int` is correct. |
| `test_hir_binding` | `Path("x")` | Binding `x = const 42` enters `decl_types` during phase-2, `infer_path` resolves via `ResolvedDef::Binding(x_id)` → `Int`. Path name assertion correct. |
| `test_hir_binary` | `BinaryOp::Add`, lhs `Lit(Int(1))`, rhs `Lit(Int(2))`, type `Int` | Both operands are `Int`, `1 + 2` → type `Int`. All field assertions correct. |
| `test_hir_proc_params` | params `[(x, Int), (y, Bool)]`, ret `Int`, body `Path("x")` type `Int` | `collect_declared_types` stores param types keyed by `param.name.id`. `check_proc` reads them back for the `HirItem::ProcDef.params` vec. Correct. |
| `test_hir_empty` | Empty program | `""` parses to empty `Program`, no items. Correct. |

**2. Helper panics — CORRECT**

Both `type_check_source` (line 1059) and `type_check_to_hir` (line 1098) have identical guard logic:
- **Parse failure** (line 1068-1070, 1107-1109): `panic!("test source failed to parse: {source}\n{parse_errors:?}")` — includes full source and parser errors.
- **Resolution failure** (line 1075-1077, 1114-1116): `panic!("test source had resolution errors: {errors:?}\n--- source ---\n{source}")` — includes all resolution errors and source.

Both panics are informative and make broken test setup immediately visible.

**3. Silent-failure paths — NONE**

Every test function explicitly asserts its results:
- Success tests: `assert!(errors.is_empty(), "expected no errors: {errors:?}")` — will show actual errors if assertion fails.
- Failure tests: `assert!(!errors.is_empty(), ...)` + `assert!(errors.iter().any(|e| matches!(..., specific kind)))` — double-checked.
- HIR tests: pattern match destructuring with `else { panic!(...) }` and value assertions throughout.
- `#[should_panic]` tests: expected-panic against the helper guard panics, not silent wrong results.

The only `#[ignore]` tests (`test_literal_float`, `test_literal_string`, `test_if_bool_then_int_else_int`, `test_if_no_else`, `test_if_cond_not_bool`, `test_if_branches_mismatch`) are explicitly marked as skipped due to parser limitations — these are intentional deferrals, not silent failures.

**4. `test_unknown_type` — PROPERLY CONVERTED**

- Source: `"proc f(x: Zzz) {{ }}"` — valid syntax (proc body is a block containing an empty nested block `{ }`)
- The **resolver** catches this, not the type checker. `resolve_proc` (resolution.rs:307) calls `self.resolve_type(&param.ty)` for each parameter. `resolve_type` (resolution.rs:460-471) calls `lookup_type(name)` which searches the type ribs. `Zzz` is not registered (only `Int`, `Bool`, `Float`, `String`, plus any proc/composite names from `push_module_ribs`), so `lookup_type` returns `None`, and `resolve_type` pushes `ResolutionErrorKind::UnresolvedName`.
- The resolution errors trigger `panic!("test source had resolution errors: ...")` in `type_check_source`.
- `#[should_panic(expected = "test source had resolution errors")]` catches it correctly. Substring matching works since the panic message starts with exactly that text.

No issues found.
</conversation_update>
