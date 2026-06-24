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
Perform a code review of the MIR lowering implementation in the rail compiler at /home/pontes/rail.

## Changed files

1. **`rail-core/src/optimizer/mod.rs`** (new) — module declarations: pub mod mir, pub mod passes
2. **`rail-core/src/optimizer/passes.rs`** (new) — empty placeholder for future optimization passes
3. **`rail-core/src/optimizer/mir.rs`** (new, 486 lines) — MIR types + MirLower implementation + tests
4. **`rail-core/src/lib.rs`** — added pub mod optimizer;

## What MIR does

MIR is a CFG-based intermediate representation. The file defines:
- Types: TempId, Value<'tcx>, Op<'tcx>, Instruction<'tcx>, Terminator, BlockId, BasicBlock<'tcx>, Cfg<'tcx>, MirProgram<'tcx>
- MirLower struct that walks the new HIR tree (ty embedded directly, Box children) and produces MIR
- Expression lowering for all HirExprKind variants
- If-expression → diamond CFG with shared temp (no Phi, per D-08)
- 9 tests (8 active, 1 ignored due to if-expression parser limitation)

## Review criteria
- **Correctness**: Does each HirExprKind variant produce the correct MIR structure?
- **If lowering**: Diamond CFG with 4 blocks? Shared temp for join? Correct terminators?
- **Safety**: Any unwrap() or panic!() in production code that could trigger on valid HIR?
- **Completeness**: Are all HirExprKind variants handled?
- **Test coverage**: Do the 8 active tests cover the main expression kinds? Any gap?
- **Patterns**: Does the tree walk match the new HIR API (Box deref, direct ty access)?
- **No regressions**: 150 tests pass (142 existing + 8 new)

Return PASS if no CRITICAL or HIGH findings, FAIL otherwise.

---

ASSISTANT:
Now let me verify the HIR types that `MirLower` consumes.

---

ASSISTANT:
Now let me verify a few more things — the if-expression parser state and the test helper patterns.

---

ASSISTANT:
Now I have all the information needed for a thorough review. Let me run one final check to confirm the test count.

---

ASSISTANT:
I have all the information needed. Let me now write the comprehensive review.

## Code Review Report

### 🔴 CRITICAL (must fix before merge)

None found. All issues below are either latent (if-expressions not yet parseable) or quality/safety concerns.

### 🟠 HIGH (fix before merge)

| # | File | Line | Issue | Fix |
|---|------|------|-------|-----|
| 1 | mir.rs | 198-201, 458-462 | **Entry block terminator overwritten after if lowering.** `lower_if` sets `entry_block.terminator = Branch` (line 458), but `lower_item` unconditionally overwrites it with `Return` (line 201). The then/else/join blocks become unreachable. The join block remains `Unreachable` — its terminator is never set. | `lower_item` should not blindly set `entry_block.terminator = Return`. After `lower_block`, the entry block may already have a terminator (Branch for if). The Return should be placed on the join block (or the last reachable block). Alternatively, `lower_if` should return the join block ID so the caller can set its terminator. |
| 2 | mir.rs | 187-193 | **Param init emits Copy from uninitialized temp.** `Op::Copy(Value::Temp(dst, ...))` reads from `dst` which was just allocated — its value is undefined. The instruction is `dst = copy(dst)`, an identity copy with no defined source. | Remove the Copy instruction entirely. Params arrive in their temps as part of the calling convention. Just register `name → dst` in `self.locals`. |
| 3 | mir.rs | 336-337 | **`panic!` in library code for indirect calls.** `HirExprKind::Call` with a non-Path callee panics. Library code should not panic on any valid HIR input, even if the language doesn't yet support indirect calls. | Convert to a proper error return (add error variant to return type) or use `unreachable!()` at minimum. |
| 4 | mir.rs | 275-279 | **`panic!` in library code for unresolved paths.** `self.locals.get(name)` panics if a name isn't registered. While unreachable for type-checked HIR, this is still a panic in library code. | Same as #3 — propagate as an error rather than panicking. |
| 5 | mir.rs | 473-477 | **If-without-else type mismatch.** The else branch defaults to `Literal::Bool(false)` regardless of `result_ty`. The type checker assigns `Unit` for if-without-else (type_check.rs:809: `None => (self.unit_ty, None)`), so `result_temp` has type `Unit` but stores `Bool`. | Default should match `result_ty`. For `Unit`, use a unit-typed constant or add a `Literal::Unit` variant. |

### 🟡 MEDIUM (fix in follow-up)

| # | File | Line | Issue | Fix |
|---|------|------|-------|-----|
| 6 | mir.rs | 329-332 | **Empty block expression type mismatch.** Returns `Literal::Bool(false)` but HIR types empty blocks as `Unit` (type_check.rs:595: `last_ty = self.unit_ty`). Same pattern as #5. | Use a `Unit`-typed value for empty block expressions. |
| 7 | mir.rs | 489-656 | **Missing test coverage.** 8 active tests cover Lit, Binary, Unary, Call, Binding, Paren, empty block, and Startup. Gaps: MethodCall, Field access, HirStmt::Block in stmt position, multi-statement blocks, param path resolution, Float/String literals. | Add tests for: `proc f() { { 42; } }` (nested Block stmt), `proc f(x: Int) { x; }` (param path), `proc f() { let x = 1; let y = 2; x + y; }` (multi-stmt). |
| 8 | mir.rs | 101-104 | **CFG uses `SlotMap` without sparseness benefit.** A `SlotMap` over `BlockId` (newtype key) is used, but all block insertion is dense and sequential. A `Vec<BasicBlock>` would be simpler and faster for the current use pattern. | Minor. Consider `Vec` if no block deletion is anticipated. |

### ✅ PASS

| Criterion | Status |
|-----------|--------|
| All HirExprKind variants handled | ✅ PASS — all 10 variants covered (Lit, Path, Binary, Unary, If, Block, Call, MethodCall, Field, Paren) |
| Diamond CFG structure (design) | ✅ PASS — correct 4-block design (current→branch, then, else, join) with shared result temp per D-08, no Phi |
| 150 tests pass (142 + 8 new) | ✅ PASS — `test result: ok. 150 passed; 0 failed; 7 ignored` |
| Module declarations match | ✅ PASS — `pub mod optimizer` in lib.rs, `pub mod mir` + `pub mod passes` in optimizer/mod.rs |
| Box deref pattern for HIR children | ✅ PASS — uses `expr.kind` match with `&HirExprKind`, Box patterns via `**` / `.as_deref()` |
| Direct `ty` access | ✅ PASS — uses `expr.ty` directly (inline type in HirExpr struct) |
| `Bump` arena for `'static` tests | ✅ PASS — `Box::leak(Box::new(Bump::new()))` used correctly |
| Constant materialization in if lowering | ✅ PASS — `Value::Const` condition gets a Copy to a temp before Branch (line 428-437) |
| Empty `passes.rs` | ✅ PASS — intentional placeholder for Phase 4c |

**Verdict: FAIL** — 5 HIGH findings that should be addressed before merge. The most critical is #1 (broken if-expression CFG) which is latent today but will cause silent miscompilation when if-expressions become parseable. Findings #2, #3, #4, and #5 are correctness/safety issues in the current code.
</conversation_update>
