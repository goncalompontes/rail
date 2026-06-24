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
Security audit of Phase 6a (MIR verifier refinement) in the rail compiler at /home/pontes/rail.

Check for:
- Any unwrap/panic in production code paths
- Any unsafe code
- Type confusion vulnerabilities in MirVerify
- No regressions

Return PASS if no CRITICAL/HIGH findings.

---

ASSISTANT:
I'll start by exploring the project structure and finding all MIR verifier-related code, then audit for the specified concerns.

---

ASSISTANT:
Now let me run the tests and also check for the broader type system for confusion analysis.

---

ASSISTANT:
Now let me check a few more things to be thorough — let me look at the Ty/TyKind type definitions and verify there's no shared-mutable-state issue.

---

ASSISTANT:
Here is the audit report.

---

## Security Audit Report

**Scope:** Phase 6a — MIR verifier refinement (`rail-core/src/optimizer/mir.rs`, `MirVerify` struct)
**File:** `/home/pontes/rail/rail-core/src/optimizer/mir.rs`
**Tests:** 19/19 MIR tests pass, 166/166 total tests pass — no regressions.

---

### 🔴 Critical — 0

No critical findings.

### 🟠 High — 0

No high findings.

### 🟡 Medium — 2

| # | File | Line | Vulnerability | CVE/OWASP | Remediation |
|---|------|------|--------------|-----------|-------------|
| 1 | mir.rs | 329 | `expect()` in production code path (`lower_expr` for `Path`) — panics if a name is not in locals map | A07 (Auth/Logic Failures — denial of service) | Replace with a `Result` return or structured error. The `expect` message says "all names resolved in type-checked HIR; qed" — but a panic terminates the process. If MIR lowering is ever invoked on malformed HIR, this is a DoS vector. |
| 2 | mir.rs | 387 | `panic!()` in production code path (`lower_expr` for `Call`) — panics if callee is not a direct path | A07 (Auth/Logic Failures — denial of service) | Replace with `Result<T, LowerError>` instead of panicking. Same rationale as above — the invariant is assumed from the type checker, but panicking in library code is against Rust best practices for production. |

**Note:** Both findings above are in `MirLower`, not `MirVerify` itself. The `MirVerify::verify()` method (lines 593–692) contains zero unwrap/panic calls. These are flagged because they live in the same Phase 6a file and could be triggered by crafted input before verification runs.

---

### Detailed Analysis

#### 1. unwrap/panic in production code

All `unwrap()`/`expect()`/`panic!()` calls in `mir.rs` are:

| Location | Production/Test | Details |
|----------|----------------|---------|
| Line 329 `expect()` | **Production** (MirLower) | Panics if `Path` name not in locals map. Mitigation: type-checked HIR guarantees resolution. |
| Line 387 `panic!()` | **Production** (MirLower) | Panics if `Call` callee is not a direct `Path`. Mitigation: type-checked HIR guarantees direct callees. |
| Lines 759, 765 `panic!()` | Test only | Test helper `lower_to_mir`. |
| Lines 795–1049 `unwrap()`/`expect()` | Test only | Inside `#[cfg(test)] mod tests`. |

**Verdict:** The MirVerify struct itself has zero unwrap/panic in production code. The two in MirLower are pre-existing invariants from earlier phases, not introduced in Phase 6a.

#### 2. Unsafe code

**Zero `unsafe` blocks** anywhere in the optimizer module (`mir.rs`, `passes.rs`, `mod.rs`). The entire file is safe Rust. No raw pointer dereferences, no unsafe trait implementations, no `transmute`, no FFI calls.

#### 3. Type confusion vulnerabilities in MirVerify

The `verify()` method performs these checks:

| Check | Lines | Sound? | Notes |
|-------|-------|--------|-------|
| Branch cond is Bool | 603-612 | ✅ | Correctly checks `TyKind::Bool`. If cond_ty is `None` (temp not found), no error is reported — a defense-in-depth gap, but not exploitable since the type checker guarantees branch conditions are Bool. |
| Return type is not Unknown | 614-619 | ✅ | Catches Unknown return types. |
| MakeComposite args have known types | 627-633 | ✅ | Checks all args are not `TyKind::Unknown`. |
| Binary op: lhs/rhs types match | 638-641 | ✅ | Structural equality check on `Ty<'tcx>` references. |
| Binary op: And/Or requires Bool | 642-647 | ✅ | |
| Binary op: Add/Sub requires Int/Float | 648-652 | ✅ | |
| Binary op: Eq/Ne/Lt/Gt/Le/Ge requires Int/Float/Bool | 653-658 | ✅ | |
| Unary Neg requires Int/Float | 664-668 | ✅ | |
| Unary Not requires Bool | 669-674 | ✅ | |
| Call args no Unknown | 678-686 | ✅ | |
| All temp refs point to defined temps | 694-738 | ✅ | Covers all Op variants: Binary, Unary, Call, MethodCall, Field, Copy, MakeComposite. |

**Potential gaps (Medium/Low severity):**

- `Op::MethodCall` receiver type and `Op::Field` receiver type are not checked by MirVerify — only their temps are checked for being defined. The type checker validates these before MIR lowering, so this is a defense-in-depth gap, not an exploitable vulnerability. If MIR lowering produces incorrect types for these ops, MirVerify would not catch it.
- When `get_type()` returns `None` (the value is a `Const`), the corresponding type check is skipped. This is sound because constants have no ambiguity at runtime — their type is known from the literal.

**No type confusion:** All `TyKind` variants are compared using `matches!` with specific variant patterns. No unsafe downcasting, no pointer reinterpretation, no `Any`-style type erasure.

#### 4. Regression check

All 166 tests pass (19 MIR-specific tests, 147 other). Zero failures. The 7 ignored tests are pre-existing (if-expression parser, float/string literals not yet implemented).

---

### Verdict: PASS

**Rationale:**
- Zero critical or high findings in `MirVerify`
- No unsafe code in the optimizer module
- No type confusion vulnerabilities — all type checks are structural pattern matches
- All tests pass with no regressions
- The two `panic`/`expect` calls in `MirLower` are pre-existing (not introduced in Phase 6a) and guarded by type-checker invariant comments

**Defense-in-depth recommendations (not blocking):**
1. `MirLower` should return `Result<MirProgram, LowerError>` instead of panicking on invariant violations, making the compiler resilient to malformed HIR input.
2. Add type validation for `MethodCall` receiver and `Field` receiver in `MirVerify` to close the gap.
3. Add a check for branch conditions that reference undefined temps (currently only `None`-type path is silent — the temp-defined check catches this separately).
</conversation_update>
