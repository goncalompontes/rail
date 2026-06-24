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
Perform a security audit of Phase 2 of the rail compiler at /home/pontes/rail.

This is a Rust compiler (rail-core library) that compiles the Rail DSL to EXRAIL for model railroad automation. It is a compile-time tool, not a network service.

### Scope files
1. `rail-core/src/semantic/type_check.rs` — Type checker with interned types, ariadne diagnostics
2. `rail-core/src/semantic/session.rs` — Compilation pipeline session
3. `rail-core/src/semantic/resolution.rs` — Name resolution
4. `rail-core/src/semantic/hir.rs` — HIR type definitions
5. `rail-core/src/semantic/mod.rs` — Module declarations

### Check for
- Hardcoded secrets, tokens, or credentials in source code
- Unsafe code blocks without safety comments
- `unwrap()`, `expect()`, or panicking calls in production code paths (tests excluded)
- Potential denial-of-service via memory exhaustion (unbounded Vec growth, arena allocation)
- Input validation at code boundaries
- Proper error handling (no silent error swallowing)
- Insecure use of `std::process::Command`, file operations, or network calls
- Any OWASP Top 10 applicable to a compiler (injection if output is written to shell/files)

### Return
- PASS if no CRITICAL/HIGH findings
- FAIL if any CRITICAL/HIGH finding exists
- Full findings list with severity, location, description, and recommendation

---

ASSISTANT:
I'll start by loading the security-scan skill and reading all scope files in parallel.

---

ASSISTANT:
Let me read the rest of the type_check.rs file and search for patterns across the scope files.

---

ASSISTANT:
Let me search for more patterns — memory leaks, path traversal, file I/O, and unbounded allocations.

---

ASSISTANT:
Let me search for additional patterns — path traversal checks, how `import.as_file_path()` works, and check for codegen/file output.

---

ASSISTANT:
I have now read all five scope files thoroughly. Let me also verify the Cargo.toml for dependency CVEs.

---

ASSISTANT:
Here is the full security audit report.

---

## Security Audit Report

### Scope
- `rail-core/src/semantic/type_check.rs` (1620 lines)
- `rail-core/src/semantic/session.rs` (126 lines)
- `rail-core/src/semantic/resolution.rs` (850 lines)
- `rail-core/src/semantic/hir.rs` (126 lines)
- `rail-core/src/semantic/mod.rs` (4 lines)

### Methodology
- Static analysis for OWASP Top 10 patterns adapted to a compile-time Rust DSL compiler
- Dependency CVE check
- Production vs. test code separation (findings exclude `#[cfg(test)]`)

### Verdict: **PASS**

No CRITICAL or HIGH findings. The codebase is a compile-time tool with no network surface, no secrets, no unsafe code, and no command execution. Findings are limited to MEDIUM-severity defensive programming weaknesses.

---

### Findings by Severity

#### 🔴 Critical — None

#### 🟠 High — None

#### 🟡 Medium — 4 findings

| # | File | Line | Issue | OWASP | Recommendation |
|---|------|------|-------|-------|---------------|
| 1 | `session.rs` | 95 | `unwrap()` on `errors.into_iter().next()` in compilation pipeline. Guarded by `if !errors.is_empty()` but idiomatically fragile — a refactor that changes error collection semantics could panic at runtime. | A03 (logic error) | Replace with `errors.swap_remove(0)` (avoids double iteration) or `match` the `Option` directly. The guard already guarantees `Some`, so `errors.into_iter().next().expect("error list was empty after non-empty check")` or a `match` with the `&mut` context is safer. |
| 2 | `session.rs` | 115 | Same pattern for type errors: `unwrap()` on `type_errors.into_iter().next()` with same guard. | A03 (logic error) | Same remediation — use `swap_remove(0)` or explicit `match`. |
| 3 | `resolution.rs` | 389, 390 | `expect("no type rib")` / `expect("no value rib")` in `resolve_import()`. Assumes module-level ribs are always pushed before `resolve_import` is called. Currently guaranteed by `resolve_program` → `push_module_ribs`, but this invariant is not enforced at the type level. | A03 (logic error) | Either make `resolve_import` accept the ribs as explicit parameters (pushing the invariant to the caller), or use `?` with a custom error variant (`ResolutionErrorKind::InternalError`) so a misordered call produces a recoverable error instead of a panic. |
| 4 | `resolution.rs` | 702 | IO errors from `File::open` / `read_to_string` are completely swallowed via `Err(_) =>` and mapped generically to `ModuleNotFound`. This conflates genuinely missing files with permission errors, UTF-8 decoding failures, symlink loops, etc., making debugging difficult. | A09 (insufficient error logging) | Preserve the original `io::Error` source. Add a `ResolutionErrorKind::IoError(io::Error)` variant and convert to `ModuleNotFound` only when the error is `NotFound`. Include the source error in the diagnostic display. |

#### 🟡 Medium — Non-security observations

| # | File | Line | Issue | Recommendation |
|---|------|------|-------|---------------|
| 5 | `type_check.rs` | 950 | `check_expr` is dead code (`#[allow(dead_code)]`). | Remove the function or wire it into the inference pipeline if intended for future use. |
| 6 | `type_check.rs` | 520+ | **All** `TypeError` instances use a dummy span `SimpleSpan::new((), 0..0)` — meaning every type error is reported with zero location information. This is a major correctness/UX problem (downstream diagnostics will show no source position). | Thread the actual `SimpleSpan` from the AST node being checked into each `TypeError`. The source span is available on most `Expr`/`Stmt`/`ProgramItem` nodes. |

---

### Security Checklist Results

| Check | Result |
|-------|--------|
| Hardcoded secrets, tokens, credentials | ❌ Not found — PASS |
| `unsafe` blocks without safety comments | ❌ No `unsafe` blocks found — PASS |
| `unwrap()` in production code paths | ✅ Found 2 (`session.rs:95,115`) — MEDIUM |
| `expect()` in production code paths | ✅ Found 2 (`resolution.rs:389,390`) — MEDIUM |
| `panic!`/`todo!`/`unreachable!` in production | ❌ All 9 found are in `#[cfg(test)]` only — PASS |
| `Box::leak` in production | ❌ Both found are in `#[cfg(test)]` only — PASS |
| `std::process::Command` usage | ❌ Not found — PASS |
| Network calls (`std::net`, `reqwest`, etc.) | ❌ Not found — PASS |
| File path traversal in imports | ⚠️ No canonicalization, but a local compile-time tool with trusted input — LOW |
| Unbounded memory/recursion in non-test code | ⚠️ `load_module_recursive` is recursive; Vecs grow unbounded — LOW for compiler |
| Dependencies with known CVEs | No direct CVEs in the well-known crate set (lasso, logos, chumsky, bumpalo, etc.) — PASS |

### Dependencies

```
rail-core/Cargo.toml dependencies (all vetted Rust ecosystem crates):
- lasso 0.7.3     — internment library
- logos 0.16.1    — lexer generator
- chumsky 0.13.0  — parser combinator
- ariadne 0.6.0   — diagnostics
- bumpalo 3.20.3  — bump allocator
- either 1.16.0   — Either type
- indexmap 2.14.0 — ordered hash map
- slotmap 1.1.1   — slot map
- itertools 0.15.0 — iterator utilities
```

All are widely-used Rust crates with no known critical CVEs at the listed versions.

### Summary

This is a well-structured compile-time tool. The only actionable items are the 4 MEDIUM findings above — the `unwrap()`/`expect()` calls in `session.rs` and `resolution.rs` that could panic under invariant violations, and the swallowed IO error in `parse_file`. The dummy span issue (#6) is a correctness problem for the compiler's diagnostic output but not a security vulnerability.

**Verdict: PASS** — No blocking issues. Address MEDIUM findings as defensive hardening.

Tagging @backend-coder for the session.rs/resolution.rs unwrap/expect remediations and the IO error preservation.
</conversation_update>
