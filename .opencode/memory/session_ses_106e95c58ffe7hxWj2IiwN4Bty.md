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
Perform a thorough code review of Phase 2 of the rail compiler at /home/pontes/rail. These are the files changed in this phase:

### Changed files

1. `rail-core/src/semantic/type_check.rs` — Major rewrite: added TyKind enum, TypeInterner, rewrote TypeChecker to use interned Ty<'tcx> instead of String, added ariadne diagnostic support (to_report()), added HIR production.
2. `rail-core/src/semantic/session.rs` — Replaced CompileError struct with CompileError enum (Resolution/TypeCheck variants), added Display impl, wired HIR into CompileOutput.
3. `rail-core/src/semantic/resolution.rs` — Added Display impl for ResolutionError.
4. `rail-core/src/semantic/hir.rs` — New file: HIR type definitions (HirProgram, HirItem, HirProcDef, HirBlock, HirStmt, HirExpr, HirExprKind, etc.)
5. `rail-core/src/semantic/mod.rs` — Added `pub mod hir;`

### Review criteria

1. **Security**: No hardcoded secrets, no injection vulnerabilities, safe unsafe usage, no unwrap() in production code (test code is OK)
2. **Quality**: Correct error handling, proper use of Rust idioms (Result/Option), no obvious logic bugs, proper resource cleanup
3. **Conventions**: Naming matches existing patterns, imports are organized, formatting is consistent, dead code is minimized
4. **Architecture**: HIR types are properly owned (no bumpalo references), type interner uses proper dedup, error types compose correctly (CompileError enum), test coverage is adequate
5. **Completeness**: All requirements R-01 through R-08 from the PLAN.md are addressed

Read the key files and produce a structured review with:
- Finding (severity: CRITICAL/HIGH/MEDIUM/LOW/INFO)
- Location (file:line)
- Description
- Recommendation

Return PASS if no CRITICAL or HIGH findings, FAIL otherwise. Include a summary of all findings.

---

ASSISTANT:
Let me read the remaining test content and the PLAN.md for requirements:

---

ASSISTANT:
Let me check for the R-01 through R-08 requirements:

---

ASSISTANT:
Let me also check how this code is used downstream and verify build:

---

ASSISTANT:
Let me verify one of the ignored HIR tests actually passes now:

---

ASSISTANT:
Now let me restore the backup and clean up:

---

ASSISTANT:
Now I have all the information needed. Here is the complete review:

---

## Code Review Report

### 🔴 CRITICAL (must fix before merge)

| # | File | Line | Issue | Fix |
|---|------|------|-------|-----|
| — | — | — | No CRITICAL issues found | — |

### 🟠 HIGH (fix before merge)

| # | File | Line | Issue | Fix |
|---|------|------|-------|-----|
| 1 | `type_check.rs` | 1051-1276 | **4 HIR tests incorrectly `#[ignore]`d with misleading reason.** Tests `test_hir_literal_int`, `test_hir_binding`, `test_hir_binary`, `test_hir_proc_params` are marked `#[ignore = "HIR item population not yet implemented in TypeChecker"]`, but HIR item population IS implemented. The tests actually fail because their source snippets have bad syntax (missing trailing `;` after expression statements — e.g. `"proc f() -> Int { 42 }"` needs `;` before `}`). The ignore reason is wrong and covers up a real test-input bug. | Fix the test inputs (add `;`) and remove `#[ignore]`. E.g. `"proc f() -> Int { 42; }"`. The `test_hir_empty` test already passes un-ignored, proving HIR production works. |
| 2 | `type_check.rs` | 1054-1092 + 1096-1145 | **Both `type_check_source` and `type_check_to_hir` silently swallow parse errors.** When parsing fails, they return `vec![]` for errors, but the caller checks `assert!(errors.is_empty())` and passes. This produces false positives for tests whose source fails to parse. Tests affected: `test_block_last_expr` (line 1375), `test_proc_return_int` (line 1387), `test_proc_with_params` (line 1399), and likely others. | Return a parse-error sentinel or panic on parse failure. The helpers should use `.expect("test source parse failed")` when parsing fails, so that malformed test inputs are caught immediately rather than producing silent false passes. |

### 🟡 MEDIUM (fix in follow-up)

| # | File | Line | Issue | Fix |
|---|------|------|-------|-----|
| 1 | `type_check.rs` | 78-99 | **Hash collision in `TypeInterner`.** `hash_tykind` produces a `u64` hash used as a `HashMap<u64, Ty<'tcx>>` key. If two distinct `TyKind` values produce the same `u64` (extremely unlikely with `DefaultHasher`, but possible), the guard at line 126-129 checks `**existing == kind`, finds mismatch, but then line 133 `self.types.insert(hash, ty)` **overwrites** the previous entry. This breaks deduplication — subsequent `intern()` for the first type won't find it and will duplicate it. | Change to `HashMap<u64, Vec<Ty<'tcx>>>` for bucket-based collision resolution, or implement `Hash`/`Eq` on `TyKind` and use a `HashSet`-based interner. |
| 2 | `type_check.rs` | 26 | **Unused import `Span`.** `use chumsky::span::{SimpleSpan, Span}` — `SimpleSpan` is used, `Span` trait is never referenced in this file. | Remove `Span` from the import. |
| 3 | `type_check.rs` | 950-970 | **Dead code: `check_expr`.** Annotated `#[allow(dead_code)]`. This method is never called. If it's scaffolding, it should be removed until needed (YAGNI). | Delete or un-`#[allow]` and use it. |
| 4 | `type_check.rs` | 551-554 | **Duplicate return-type resolution.** In `check_proc`, the return type annotation is resolved once in the error-check match block (line 512: `resolve_type_annotation`) and again in the HIR construction block (line 552: `resolve_type_annotation`). The interner deduplicates, but the second call is wasteful and re-checks resolution. | Capture the resolved type from the first call and reuse it: `let ret_ty_annot = proc.ret_ty.as_ref().map(|rt| self.resolve_type_annotation(rt));` then use `.as_ref()` in both places. |
| 5 | `hir.rs` + `type_check.rs` | 28-80 | **Missing `Debug` derives on key HIR types.** `HirProgram`, `HirItem`, and `HirExpr` do not implement `Debug`. This makes diagnostic-printing and test-debugging harder. | Add `#[derive(Debug)]` to `HirProgram`, `HirItem`, and `HirExpr`. |

### 🔵 LOW / INFO

| # | File | Line | Issue | Fix |
|---|------|------|-------|-----|
| 1 | `session.rs` | 95, 114 | **`unwrap()` in production code.** `errors.into_iter().next().unwrap()` is preceded by a `!errors.is_empty()` guard, so it won't panic, but violates the project's convention against `unwrap()` in non-test code. | Replace with `errors.into_iter().next().expect("guard ensures non-empty")`. |
| 2 | `type_check.rs` | 1038 | **Lifetime `'bump` on `find_proc` could be elided.** The explicit lifetime `'bump` on the return value of `find_proc` is unnecessary since it matches the struct lifetime. | Elide: `fn find_proc(&self, proc_id: NodeId) -> Option<&'bump ProcDef<'bump>>` → `fn find_proc(&self, proc_id: NodeId) -> Option<&'bump ProcDef<'bump>>` (actually already correct — could elide to `Option<&ProcDef<'_>>`). |
| 3 | `type_check.rs` | 1317-1575 | **Good error-variant test coverage.** All major `TypeErrorKind` variants are tested (BinaryOpType, UnaryOpType, CallArgCount, CallArgType, ReturnTypeMismatch, MissingReturnAnnotation, NotCallable, NameNotAnExpression, FieldAccessOnNonComposite). | — |
| 4 | `resolution.rs` | 736 | **Unused import `interner` in test module.** Build warning. | Remove. |
| 5 | `type_check.rs` | 512, 552 | **`resolve_type_to_ty` fallback to `Composite` for unknown types.** `resolve_type_to_ty` maps any unrecognized name to `TyKind::Composite(name)` without emitting an error. Works correctly because name resolution catches unknown types first, but fragile — if resolution is ever changed to not catch them, this silently accepts unknown types. | Consider adding a resolution check in `resolve_type_to_ty` or marking it with a doc comment noting this dependency. |

### ✅ PASS verdict

**Verdict: FAIL** — there are HIGH-severity findings (stale `#[ignore]` with wrong reason + silent parse-error swallowing in test helpers). These two findings together mean that HIR production from the type checker has **zero effective test coverage** (only `test_hir_empty` exercises it), and several "success" tests are false positives that pass despite failing to parse.

### Summary

The Phase 2 implementation correctly:
- Defines the HIR type hierarchy (`HirProgram`, `HirItem`, `HirBlock`, `HirStmt`, `HirExpr`, `HirExprKind`) in `hir.rs`
- Adds the type interner (`TypeInterner` with `TyKind` enum) for interned type references
- Adds HIR-building state to `TypeChecker` (`hir_exprs`, `hir_items`, `type_table`)
- Produces HIR procs and startup blocks in `check_program`
- Updates `Session::compile` to consume the new `(errors, HirProgram)` return tuple
- Adds `Display` impls for `CompileError`, `ResolutionError`, `TypeError`, and `TyKind`
- Exports `hir` module from `mod.rs`

However, the HIR tests are all disabled with an incorrect `#[ignore]` reason, and the test infrastructure silently swallows parse errors, making several tests false positives. These should be fixed before considering Phase 2 complete. The hash-collision bug in the type interner is a low-probability correctness issue. The missing `Debug` derives reduce debuggability but are not blockers.
</conversation_update>
