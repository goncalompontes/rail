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
Security audit of Phase 6b (constant folding + optimization passes) in the rail compiler at /home/pontes/rail.

Check for:
- Any unwrap/panic in new code paths
- Integer overflow in fold_constants (a + b could overflow i64)
- DCE correctness — could it remove instructions that produce side effects?
- Any unsafe code

Return PASS if no CRITICAL/HIGH findings.

---

ASSISTANT:
I'll start by exploring the project structure and finding the Phase 6b code.

---

ASSISTANT:
Let me read the optimizer source files.

---

ASSISTANT:
Let me read the rest of the file and check the `Literal` type definition.

---

ASSISTANT:
Let me check the `Literal` type and also search for any `unsafe` blocks in the optimizer.

---

ASSISTANT:
Now let me check if there's any `unwrap()` or `panic!()` in the optimization passes specifically.

---

ASSISTANT:
All unwraps/panics are in `#[cfg(test)]` only. No `unsafe` in the optimizer. Now I have a complete picture. Here is the audit:

---

## Security Audit Report

### Scope: Phase 6b — constant folding + optimization passes in `rail-core/src/optimizer/mir.rs`

### 🔴 Critical
None found.

### 🟠 High
None found.

### 🟡 Medium

| # | File | Line | Vulnerability | OWASP / Category | Remediation |
|---|------|------|--------------|------------------|-------------|
| 1 | `mir.rs` | 797 | **Integer overflow in constant fold of `Add`**: `a + b` where both are `Literal::Int(i64)`. On `i64::MAX + 1` the addition panics in debug mode or silently wraps in release mode. | A03 (Injection-like: logic corruption) / A08 (Integrity) | Use `checked_add()` and return the original instruction (unfolded) on overflow, or saturate. Example: `match a.checked_add(*b) { Some(sum) => ..., None => { /* leave unfolded */ } }` |
| 2 | `mir.rs` | 801 | **Integer underflow in constant fold of `Sub`**: `a - b` on `i64` can underflow (e.g. `i64::MIN - 1`). Same panic/wrap behavior as Add. | A08 (Integrity) | Use `checked_sub()` and skip folding on underflow. |
| 3 | `mir.rs` | 875 | **Integer overflow in constant fold of unary `Neg`**: `-v` on `i64::MIN` overflows because `-(-2^63)` cannot be represented as `i64`. Panics in debug, wraps in release. | A08 (Integrity) | Use `v.checked_neg()` and skip folding on overflow. |

### Pass Verification

| Check | Result | Notes |
|-------|--------|-------|
| **Any unwrap/panic in production paths** | **PASS** | All 22 unwrap/panic/expect calls are inside `#[cfg(test)] mod tests` only. Zero in optimization pass functions. |
| **Integer overflow** | **Medium finding** | Three sites where `i64` arithmetic can overflow (see above). |
| **DCE correctness** | **PASS** | DCE correctly retains `Call` and `MethodCall` (side-effecting ops). All other ops (`Copy`, `Binary`, `Unary`, `Field`, `MakeComposite`) are pure and safely removable when `dst` is unused. Terminator temps are also collected, so branch conditions are never removed. No false positives or false negatives. |
| **Any unsafe code** | **PASS** | Zero `unsafe` blocks in the entire optimizer directory. |
| **`fold_make_composite`** | **PASS** | Checks all args are `Const` before folding. Safe pattern: immutable borrow for check, then assign. |
| **`propagate_constants`** | **PASS** | Only propagates `Copy(Const)` temps. No aliasing or incorrect substitution. |
| **`optimize` convergence guard** | **PASS** | Hard limit at 100 iterations prevents infinite loops from buggy passes. |

### Verdict: **PASS_WITH_NOTES**

No Critical or High findings. Three Medium findings for integer overflow in `fold_constants` that should be addressed to prevent debug-mode crashes and release-mode silent data corruption.

@backend-coder — fix the three overflow sites in `fold_constants` by switching from plain `+`/`-`/`-` to `checked_add()`, `checked_sub()`, `checked_neg()` respectively, with `?` or early-return to leave the instruction unfolded when overflow occurs.
</conversation_update>
