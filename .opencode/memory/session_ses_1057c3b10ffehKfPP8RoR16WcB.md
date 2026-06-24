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
Perform a code review of Phase 6a (MIR verifier refinement) in the rail compiler at /home/pontes/rail.

## Changed files

1. **`rail-core/src/semantic/type_check.rs`** — added TyKind::Never, Unit display "Void"→"Unit", updated hash_tykind
2. **`rail-core/src/optimizer/mir.rs`** — removed Terminator::Unreachable, rewrote lowerer for direct construction, strengthened MirVerify (5 new checks), added Cfg.ret_ty, 6 new tests

## Review criteria
- **Correctness**: Are the 5 new MirVerify checks correct? (Branch cond Bool, Binary type match + semantic ops, Unary Float support, Return type known, Call non-Unknown args)
- **Lowerer correctness**: Does direct construction produce valid CFGs? Is lower_if returning BlockId properly propagated?
- **Terminator completeness**: No Unreachable remains? All blocks have valid terminators?
- **TyKind::Never**: Properly integrated? Display, hash, enum completeness?
- **Safety**: Any panics/unwraps in production code?
- **Tests**: 166 pass (6 new) — adequate coverage for the new checks?

Return PASS if no CRITICAL or HIGH findings, FAIL otherwise.

---

ASSISTANT:
Let me load the relevant skills and then read the files.

---

ASSISTANT:
Let me check a few more things for completeness.

---

ASSISTANT:
Let me check a few more things — the test suite count and any additional references.

---

ASSISTANT:
Now let me check one final detail — whether there's `Literal::Unit` or any handling for the missing unit literal:

---

ASSISTANT:
Now let me check if `test_hir_empty` is the only one that triggers `Literal::Bool(false)` as a Unit placeholder path:

---

ASSISTANT:
I have read all relevant files. Here is the complete code review.

---

## Code Review Report

### 🔴 CRITICAL (must fix before merge)

None found.

### 🟠 HIGH (fix before merge)

| # | File | Line | Issue | Fix |
|---|------|------|-------|-----|
| 1 | `mir.rs` | 581-591, 604-607 | **`get_type_of_op` returns operand type not result type for `Binary` ops.** The Branch cond check uses `get_type_of_op` to determine the type of the condition temp. For `Op::Binary`, this returns `get_type(lhs)` — the operand type, not the result type. If a branch condition is produced by a comparison like `x < y` where `x: Int`, the check reads `Some(Int)`, then flags `Int != Bool` as an error (false positive). Only `Copy`, `Unary`, and `MakeComposite` operators are handled correctly. Currently **dormant** because if-expressions are not yet parsed (the `test_mir_if_diamond` test is `#[ignore]`), but will surface real false positives once if-expressions are enabled. | Change `get_type_of_op` to return the correct result type per operator: comparison ops (`Eq`, `Ne`, `Lt`, `Gt`, `Le`, `Ge`) and logical ops (`And`, `Or`) always produce `Bool`; arithmetic ops (`Add`, `Sub`) produce the operand type; `Unary::Not` produces `Bool`; `Unary::Neg` produces the operand type. This requires either a `bool_ty` reference in `MirVerify` or an alternative approach to resolve the result type. |
| 2 | `mir.rs` | 963-1049 | **No negative tests for any MirVerify error-detection paths.** All 6 new verification tests test only success cases (valid MIR passes). The new checks — Branch cond Bool, Binary type match, Unary type match (Float support), Return type known, Call non-Unknown args, MakeComposite known types — have zero tests that verify they actually *reject* invalid MIR. This means bugs in these checks (like #1 above) are invisible. | Add at least one failure test per check, e.g., constructing a MIR program with a Binary where lhs and rhs types differ and asserting the verifier catches it. Or, for checks that cannot be triggered yet (Branch), add a TODO comment explicitly listing what tests are pending. |

### 🟡 MEDIUM (fix in follow-up)

| # | File | Line | Issue | Fix |
|---|------|------|-------|-----|
| 1 | `mir.rs` | 601-602 | **O(n*m) scan to find defining instruction in Branch cond check.** The loop iterates every instruction in every block to find the one whose `dst == cond`. For branch-heavy CFGs this is quadratic. | Build a `HashMap<TempId, Ty>` once (result types per temp) in the `verify` method preamble, then O(1) lookup. |
| 2 | `mir.rs` | 614-620 | **Return type check fires for every `Return` terminator, not just the exit block.** If a CFG has multiple blocks (e.g., from if lowering), the join block also has `Terminator::Return`, causing duplicate error messages when `ret_ty` is `Unknown`. | Only check the entry block's eventual exit, or deduplicate the error message, or skip non-entry-block Returns. |
| 3 | `mir.rs` | 380, 531-534 | **`Literal::Bool(false)` used as Unit placeholder.** An empty block expression returns `Value::Const(Literal::Bool(false))` as a placeholder because there is no `Literal::Unit` variant. This creates a type mismatch at the value level (Bool != Unit) that is harmless only because the value is never consumed as a Bool. | Add `Literal::Unit` to the AST or use a `Value::Void` variant in MIR so the placeholder is semantically correct. |
| 4 | `mir.rs` | 963-1049 | **Redundant/duplicate tests.** `test_mir_verify_binary` and `test_verify_binary_pass` test identical code. `test_mir_verify_passes` and `test_verify_make_composite_known_types` are nearly identical. `test_verify_existing_mir_passes` and `test_verify_no_unreachable_blocks` are nearly identical. | Consolidate duplicates and replace with distinct tests targeting specific verification paths. |

### ✅ PASS

- **Terminator completeness**: `Terminator::Unreachable` has been fully removed. Zero references remain in the codebase. All blocks have valid terminators (`Return`, `Jump`, `Branch`).
- **TyKind::Never integration**: Added to the enum, Display, hash discriminant (via wildcard), and the `is_primitive` check for field access. It is not yet produced during type inference and no type annotation maps to it, but the infrastructure is syntactically complete. The `hash_tykind` function correctly handles it via `std::mem::discriminant` + wildcard.
- **Lowerer direct construction**: `lower_if` correctly sets up the diamond CFG (branch → then/else → join) with pre-wired `Jump(join_block)` terminators. The `current_block: &mut BlockId` propagation through nested ifs is handled correctly. The result temp is shared between branches (no phi node per D-08). No dangling blocks or incorrect terminators.
- **Lowerer correctness**: `lower_block` returns `Some(val)` for trailing expressions, `None` for empty blocks. `lower_expr` correctly handles all HirExprKind variants. The entry block's terminator is set to `Return` after body lowering.
- **Safety**: Two `expect()` calls at lines 329 and 387 have clear invariant comments (`"all names resolved in type-checked HIR; qed"`). These are acceptable compiler-internal assertions and would only trigger on internal bugs, not malformed input. No `unwrap()` calls in production code paths. No `unsafe` blocks.
- **Type checker Display rename**: `TyKind::Unit` now displays as `"Unit"` instead of `"Void"`. The `resolve_type_to_ty` still maps `"Void"` → `Unit` for backward compatibility. This is correct.
- **Test count**: 166 passed, 7 ignored, 0 failed.
- **Clippy**: No errors. Only two minor warnings (too many args on `ProcDef::new`, add `Default` impl for `MirLower`) — neither is a correctness concern.

### Summary

**Verdict: FAIL** — two HIGH findings must be addressed before merge.

The first (incorrect `get_type_of_op` return type for `Binary` ops) is a correctness bug that will cause false positives when if-expression parsing is enabled. The second (no negative tests for verification checks) means verification errors are untested, giving no safety net for bugs in the verification logic itself. The remaining MEDIUM items are quality improvements that should be addressed in follow-up work.
</conversation_update>
