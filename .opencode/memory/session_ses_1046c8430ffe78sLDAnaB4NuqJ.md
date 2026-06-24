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
Fix remaining clippy issues in the rail compiler at /home/pontes/rail:

## Errors (blocking)

### 1. fold.rs:704, 713 — approx_constant
The test literal `3.14` triggers `clippy::approx_constant` (close to π). Either:
- Change `3.14` to a value not near π (e.g., `2.5`)
- Or add `#[allow(clippy::approx_constant)]` before the function

Run `cargo clippy -p rail-core --all-targets 2>&1 | grep 'error:'` to find exact lines, then fix.

## Warnings

### 2. lexer.rs:403 — borrow_as_ptr
Restructure the test to not use `.as_ptr()` comparison, or use `&raw const` syntax.

### 3. mir.rs:864, type_check.rs:1230, 1269 — manual_assert
Replace `if !cond { panic!(...) }` with `assert!(cond, ...)`.

### 4. mir.rs:1134, program.rs:99 — uninlined_format_args
Inline variable names into format strings.

### 5. pretty.rs:865 — clone_on_copy
Remove `.clone()` since `Expr` implements `Copy`.

### 6. resolution.rs:756, 796, 822 — len_zero
Replace `x.len() >= 1` with `!x.is_empty()`.

### 7. resolution.rs:728 — unused_imports
Remove the unused `interner` import in the test module.

## Verify

```bash
cargo clippy -p rail-core --all-targets -- -W clippy::pedantic 2>&1 | grep -E 'warning:|error:' | wc -l
```

Should be 0. Also run:
```bash
cargo build -p rail-core 2>&1 && cargo test -p rail-core 2>&1
```

Return all outputs.

---

ASSISTANT:
I'll start by reading the relevant files to understand the current code.

---

ASSISTANT:
Now let me read the relevant files to see the exact code that needs fixing.

---

ASSISTANT:
Let me also check what uses `interner` has in the test module and look at the full `lib.rs`:

---

ASSISTANT:
Good. Now I have a clear picture. Let me apply all the fixes in parallel.

**Fix 1: fold.rs — approx_constant** (change `3.14` to `2.5`)

---

ASSISTANT:
The `type_check.rs` has two identical patterns. Let me read the surrounding context for each:

---

ASSISTANT:
Now fix the second occurrence in `type_check_to_hir`:

---

ASSISTANT:
All edits applied. Let me verify:

---

ASSISTANT:
Zero warnings/errors. Now build and test:

---

ASSISTANT:
All clean. Here's the summary:

## Changes Made

| File | Issue | Fix |
|------|-------|-----|
| `fold.rs:704,713` | `approx_constant` | Changed test float from `3.14` (near π) to `2.5` |
| `lexer.rs:403` | `borrow_as_ptr` | Replaced `std::ptr::eq(*s, &source[..])` with `assert_eq!` value comparison |
| `mir.rs:864` | `manual_assert` | `if !errors.is_empty() { panic!(…) }` → `assert!(errors.is_empty(), …)` |
| `mir.rs:1134` | `uninlined_format_args` | `"proc {:?} …"` → `"proc {name:?} …"` |
| `program.rs:99` | `uninlined_format_args` | `"{:?}", result` → `{result:?}` |
| `pretty.rs:865` | `clone_on_copy` | Removed `.clone()` from `Expr` (implements `Copy`) |
| `resolution.rs:728` | `unused_imports` | Removed unused `interner` import |
| `resolution.rs:756,796,822` | `len_zero` | `.len() >= 1` → `!.is_empty()` |
| `type_check.rs:1230,1269` | `manual_assert` | `if !errors.is_empty() { panic!(…) }` → `assert!(errors.is_empty(), …)` |

## Verification

- **`cargo clippy -p rail-core --all-targets -- -W clippy::pedantic`** → 0 warnings, 0 errors
- **`cargo build -p rail-core`** → success
- **`cargo test -p rail-core`** → 252 passed, 0 failed, 7 ignored (pre-existing)
</conversation_update>
