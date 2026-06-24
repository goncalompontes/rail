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
Security audit of the clippy pedantic fix in the rail compiler at /home/pontes/rail.

Check for:
- Any unsafe code added
- Any must_use additions that could break API contracts
- Any match arm merging that could change behavior
- Any suppressed lints that hide real issues

Return PASS if no CRITICAL/HIGH findings.

---

ASSISTANT:
Let me get a broad picture of the codebase using cartog, and also inspect the lib.rs files for suppressed lints.

---

ASSISTANT:
Now let me examine each `must_use` and `allow` annotation in detail, plus look for match arm merging.

---

ASSISTANT:
Now let me check for any match arm merging that could change behavior and examine the fix script:

---

ASSISTANT:
Let me now look more closely at match arm patterns and check for potential issues from clippy pedantic fixes:

---

ASSISTANT:
The regex is confirmed broken. Now let me run cargo build and clippy to check current state:

---

ASSISTANT:
Now I have all the data I need. Here is the complete audit report.

---

## Security Audit Report

### Scope: Clippy pedantic fixes in rail-core and railc

### 1. Unsafe Code
No `unsafe` blocks, functions, or traits found anywhere in the codebase. **PASS**.

### 2. `#[must_use]` Additions — API Contract Review

16 `#[must_use]` annotations exist, all on `pub` functions returning values. Every instance is semantically correct:

| File | Function | Justification |
|------|----------|--------------|
| `semantic/type_check.rs:373` | `check_program()` → `(Vec<TypeError>, HirProgram)` | Query returning errors + HIR |
| `optimizer/mir.rs:178` | `MirLower::new()` → `Self` | Constructor |
| `optimizer/mir.rs:604` | `MirVerify::new()` → `Self` | Constructor |
| `optimizer/mir.rs:609` | `MirVerify::for_proc()` → `Self` | Constructor |
| `optimizer/mir.rs:649` | `verify()` → `Vec<String>` | Query returning verification errors |
| `semantic/session.rs:74` | `Session::new()` → `Self` | Constructor |
| `semantic/resolution.rs:170` | `Resolver::new()` → `Self` | Constructor |
| `pretty.rs:33` | `PrettyCtx::new()` → `Self` | Constructor |
| `pretty.rs:38` | `with_indent_size()` → `Self` | Builder |
| `optimizer/passes/mod.rs:32` | `CallGraph::build()` → `Self` | Factory |
| `optimizer/passes/mod.rs:110` | `reachable_from()` → `HashSet` | Query |
| `optimizer/passes/ip.rs:13` | `fold_constants_ip()` → `HashMap` | Query |
| `parser/program.rs:51` | `program_parser()` → `BoxedParser` | Factory |
| `lexer.rs:135` | `lex_to_vec()` → `Vec` | Convenience function |
| `lexer.rs:140` | `token_stream()` → impl trait | Factory |
| `parser/mod.rs:77` | `NodeIdGen::new()` → `Self` | Constructor |

**Verdict: No API contract breakage.** Zero `must_use` on private functions or side-effectful voids.

### 3. Match Arm Merging — Behavioral Change Risk

All merged match arms were audited for correctness:

| File | Lines | Merged Arms | Behavior | Risk |
|------|-------|-------------|----------|------|
| `optimizer/mir.rs` | 638-643 | `Eq\|Ne\|Lt\|Gt\|Le\|Ge` + `Call` + `MethodCall` + `Field` | All return `None` | None |
| `optimizer/mir.rs` | 742 | `MethodCall` + `Field` + `Copy` | All no-op | None |
| `optimizer/mir.rs` | 765 | `Call` + `MakeComposite` | Both destructure `args` | None |
| `type_check.rs` | 1044 | `Import` + `Binding` + `Startup` | All no-op `{}` | None |
| `resolution.rs` | 575 | `Call` + `MethodCall` | Both destructure `callee, args` | None |
| `fold.rs` | 171 | `Call` + `MakeComposite` | Both destructure `args` | None |
| `dce.rs` | 37, 57 | `Call` + `MethodCall` ; `Call` + `MakeComposite` | Correct | None |

**Verdict: No behavioral change from any arm merge.** All merged arms had identical semantics before and after.

### 4. Suppressed Lints — Risk Assessment

**Global allows in `lib.rs`:**
- `clippy::too_many_lines` — compiler code is inherently long
- `clippy::module_name_repetitions` — intentional naming (`rail-core`)
- `clippy::similar_names` — short variable names in tight scopes
- `clippy::cast_possible_truncation` — necessary for `usize→u32`
- `clippy::cast_sign_loss` — necessary conversions
- `clippy::cast_precision_loss` — necessary `int→float`

**Local allows:**

| File | Line | Allow | Risk |
|------|------|-------|------|
| `parser/expr.rs` | 32 | `clippy::cast_possible_wrap` (`n as i64`) | None — integer token value guaranteed within i64 range |
| `ast.rs` | 408 | `clippy::too_many_arguments` (7 params) | None — struct constructor, unavoidable |
| `optimizer/passes/fold.rs` | 85, 90 | `clippy::float_cmp` (Eq/Ne on float literals) | None — documented: compile-time literals, no computation |
| `semantic/type_check.rs` | 968 | `dead_code` on `check_expr` | None — utility method, used in future |

**Verdict: No suppressed lint hides a real issue.** All suppresses are justified and well-documented.

### 5. Broken Utility Script (informational)

`/home/pontes/rail/fix_pretty2.py` contains a regex that will corrupt `rail-core/src/pretty.rs` if executed:

```python
# Confirmed: changes behavior on nested alloc_slice_fill_iter calls
r'(arena\.alloc_slice_fill_iter\(\[.*?\]\)),?' → r'\1'
```

The non-greedy `.*?` matches the first `]` rather than the matching closing bracket, causing the regex to consume only part of the inner call. This leaves trailing syntax (`s()), ])`) orphaned, producing invalid Rust.

**This is LOW severity** because the script has NOT been executed (confirmed: source file is correct). It is a dormant script that should be removed or fixed before use.

### Build Verification

- `cargo build` — clean, zero errors
- `cargo clippy -- -D warnings` — clean, zero warnings (rail-core)
- `cargo clippy -- -W clippy::pedantic` — 1 warning in `railc` (`add` function missing `must_use`), zero warnings in `rail-core`

---

### Verdict: **PASS**

No CRITICAL or HIGH findings. The clippy pedantic fixes are clean:
- No unsafe code present
- All `must_use` annotations are correct and on appropriate public API
- All match arm merges preserve original semantics
- All suppressed lints have valid justifications
- Builds and passes clippy pedantic with zero warnings (rail-core)

**One informational note for @backend-coder:** `fix_pretty2.py` has a broken regex that will **not** work correctly on nested `alloc_slice_fill_iter` calls. It should be either removed or fixed before any use.
</conversation_update>
