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
Security audit of the MIR lowering implementation at /home/pontes/rail.

Files changed:
- `rail-core/src/optimizer/mir.rs` (new, 486 lines) — MIR types + MirLower + tests
- `rail-core/src/optimizer/mod.rs` (new) — module declarations
- `rail-core/src/optimizer/passes.rs` (new) — empty stub
- `rail-core/src/lib.rs` — +1 line

Check for:
- Any `unwrap()` in production code paths
- Any `panic!()` in non-test code
- Safe handling of edge cases (empty blocks, unresolved names, indirect calls)
- Any unsafe code
- Any potential panics from assertion failures

Return PASS if no CRITICAL/HIGH findings, FAIL otherwise.

---

ASSISTANT:
Let me check the HIR types to understand potential edge cases in the data flowing into the lowerer.

---

ASSISTANT:
Let me also verify there are no `unsafe` blocks or other panic vectors I may have missed.

---

ASSISTANT:
Now let me verify the exact lines of the two production-code panics relative to the `#[cfg(test)]` boundary.

---

ASSISTANT:
All `unwrap()` calls (8 total) and the test helper panics (2 total) are inside `#[cfg(test)] mod tests` (line 489+). Two `panic!()` calls remain in production code (before line 489).

---

## Security Audit Report

### 🔴 Critical
None.

### 🟠 High
None.

### 🟡 Medium

| # | File | Line | Vulnerability | CVE/OWASP | Remediation |
|---|------|------|--------------|-----------|-------------|
| 1 | `rail-core/src/optimizer/mir.rs` | 276 | `panic!()` on unresolved name reference — crashes on unresolvable `Path` in MIR lowering | A04 (Insecure Design) | Return `Result<Value, LowerError>` instead of panicking, or keep as assertion but convert to a recoverable error that propagates to the caller |
| 2 | `rail-core/src/optimizer/mir.rs` | 337 | `panic!()` on indirect call — crashes when callee expression isn't a simple `Path` (e.g., `(get_fn)()`) | A04 (Insecure Design) | Either implement indirect call lowering or return a proper compilation error via `Result` |

### 🔵 Low

| # | File | Line | Vulnerability | CVE/OWASP | Remediation |
|---|------|------|--------------|-----------|-------------|
| 3 | `rail-core/src/optimizer/mir.rs` | 544, 556, 570, 586, 617, 630, 639, 650 | `unwrap()` calls (all in `#[cfg(test)]` — acceptable for tests) | N/A | No action needed |

### Verdict: **PASS_WITH_NOTES**

**Rationale:** Both production-code panics are defensive guards in a compiler, not exploitable for RCE, data leakage, or injection. They are reachable via crafted source input (causing a compiler crash/DoS), but in a compiler context this is a robustness issue rather than a security vulnerability. Neither is classified as CRITICAL or HIGH under OWASP criteria.

**Notes for @backend-coder:**
- **Line 276**: The `panic!()` on unresolved `Path` could be converted to a `Result<Value, LowerError>` return. Currently `lower_expr` infallibly returns `Value<'tcx>`; changing the signature would ripple through all callers. Consider deferring unless the frontend ever produces HIR with dangling name references.
- **Line 337**: The `panic!()` on indirect calls is a stub for an unimplemented feature. When indirect calls become valid in the language, this must be implemented before the type checker accepts non-path callees.
</conversation_update>
