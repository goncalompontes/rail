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
Security audit of the HIR refactoring in the rail compiler at /home/pontes/rail.

The changes are purely a refactoring of internal IR types — no network, no I/O, no unsafe code, no secrets.

Files changed:
- `rail-core/src/semantic/hir.rs` — HIR type definitions
- `rail-core/src/semantic/type_check.rs` — TypeChecker implementation

Check for:
- Any `unwrap()` or `expect()` in production code paths that were added
- Any `panic!()` in non-test code
- Removal of safety checks that existed before
- Any `Box::leak` or similar unsafe patterns

Return PASS if no CRITICAL/HIGH findings.

---

ASSISTANT:
Let me check for the specific red-flag patterns across both files.

---

ASSISTANT:
Now let me verify the production-code `unwrap()` calls more closely — particularly that one at line 530 showing as "unwrap" in the grep results is actually `unwrap_or`:

---

ASSISTANT:
All findings analyzed. Here is the security audit:

---

## Security Audit Report

### Scope
`rail-core/src/semantic/hir.rs` and `rail-core/src/semantic/type_check.rs` — HIR refactoring.

### 🔴 Critical
None found.

### 🟠 High
None found.

### 🟡 Medium
None found.

### Assessment Summary

| Pattern | Search Result | Status |
|---------|---------------|--------|
| `unwrap()` in production code | 1 match (line 530) | **False positive** — it's `unwrap_or(self.unknown_ty)`, a safe fallback |
| `unwrap()` in test code | 1 match (line 1248) | `#[cfg(test)]` only — acceptable |
| `panic!()` in production code | 0 matches | Clean |
| `panic!()` in test code | 13 matches | All inside `#[cfg(test)]` helpers — expected for test assertions |
| `expect()` in changed files | 0 matches | Clean |
| `Box::leak` in production code | 0 matches | Clean |
| `Box::leak` in test code | 2 matches (lines 1098, 1137) | Both inside `#[cfg(test)]` helpers, with comments explaining the leak is intentional for test borrow-checker workaround |
| `unsafe` | 0 matches | Clean |
| Removal of safety checks | N/A | All error conditions are handled via `TypeError` push, never panics |

### Specific Check Results

1. **No `unwrap()` in production paths**: All three `unwrap_or(self.unknown_ty)` calls (lines 530, 995, 1003) provide a safe default.

2. **No `panic!()` in production code**: Every `panic!()` is inside `#[cfg(test)]` modules.

3. **No safety checks removed**: The type checker reports errors via `self.errors.push(...)` for all invalid states (type mismatches, branch mismatches, bad call args, field access on primitives, etc.). No guard clause was removed.

4. **No `Box::leak` in production code**: Both instances are test helpers with documented reasoning.

5. **No `unsafe` code**: Zero occurrences across the entire `semantic/` subtree.

### Verdict: **PASS**

No findings in the changed files. The refactoring follows safe Rust patterns throughout — all error conditions are handled via result collection (`Vec<TypeError>`) rather than panics, all hash map lookups use safe `get()` with fallback, and no unsound operations were introduced.
</conversation_update>
