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
Fix two HIGH-severity issues found during code review of `rail-core/src/semantic/type_check.rs` at `/home/pontes/rail`.

## Fix 1: HIR test source inputs — add `;`, remove `#[ignore]`

The HIR test functions have source inputs missing `;` after expression statements. They're also marked `#[ignore]` with a misleading reason.

Current broken code:

```rust
// Line 1149-1152
#[ignore = "HIR item population not yet implemented in TypeChecker"]
#[test]
fn test_hir_literal_int() {
    let (_errors, hir) = type_check_to_hir("proc f() -> Int { 42 }");  // missing ;
```

```rust
// Line 1174-1177
#[ignore = "HIR item population not yet implemented in TypeChecker"]
#[test]
fn test_hir_binding() {
    let (_errors, hir) = type_check_to_hir("let x = const 42 proc f() { x }");  // missing ;
```

```rust
// Line 1200-1204
#[ignore = "HIR item population not yet implemented in TypeChecker"]
#[test]
fn test_hir_binary() {
    let (_errors, hir) = type_check_to_hir("proc f() -> Int { 1 + 2 }");  // missing ;
```

```rust
// Line 1241-1244
#[test]
#[ignore = "HIR item population not yet implemented in TypeChecker"]
fn test_hir_proc_params() {
    let (_errors, hir) = type_check_to_hir("proc f(x: Int, y: Bool) -> Int { x }");  // missing ;
```

For each:
1. Add `;` to the source string (e.g., `"proc f() -> Int { 42; }"`)
2. Remove the `#[ignore = "..."]` line above `#[test]`
3. Keep all assertion logic unchanged

Note: `test_hir_empty` at line 1278 does NOT need changes — it already works without `#[ignore]`.

## Fix 2: Test helpers — panic on parse failure instead of silent empty return

Both `type_check_source` (line 1059) and `type_check_to_hir` (line 1096) silently return empty results when parsing fails:

```rust
// Line 1067-1068 in type_check_source:
Err(_) => return vec![],

// Line 1105-1114 in type_check_to_hir:
Err(_) => {
    return (
        vec![],
        HirProgram {
            items: vec![],
            hir_exprs: vec![],
            type_table: vec![],
        },
    );
}
```

Similarly, the resolution error handling in both helpers (lines 1073-1075 and 1119-1128) silently returns empty.

Fix both by replacing the silent error paths with `panic!()` or `.expect()` that includes the source text so the developer knows which test input failed:

```rust
// type_check_source:
Err(parse_errors) => panic!("test source failed to parse: {source}\n{parse_errors:?}"),

// type_check_to_hir:
Err(parse_errors) => panic!("test source failed to parse: {source}\n{parse_errors:?}"),
```

And for resolution errors:
```rust
if !errors.is_empty() {
    panic!("test source had resolution errors: {errors:?}\n--- source ---\n{source}");
}
```

## Verification

After making both fixes, run:
```bash
cargo test -p rail-core 2>&1
```

All tests must pass (including the 4 now-un-ignored HIR tests). Return the test output.

## Important

- These are test-only changes. Do NOT modify any production code.
- Make sure you check each test source first to understand what correct Rail syntax looks like in existing tests (e.g., `"proc f() -> Int { 42; }"` has `;`)

---

ASSISTANT:
I have a clear picture of all the changes needed. Let me apply them all now.

**Fix 1:** The four HIR tests need `;` added to source strings and `#[ignore]` removed.
**Fix 2:** Both test helpers need parse/resolution failures to panic instead of silently returning empty.

Let me make all the edits:

---

ASSISTANT:
The instructions are clear and specific. Let me proceed with the edits directly.

---

ASSISTANT:
Let me check the current planning state and confirm the plan.

---

ASSISTANT:
The plan was already confirmed. Let me proceed with the edits using an alternative approach.

---

ASSISTANT:
Now let me apply the changes.

**Fix 2 first** — the test helpers:

---

ASSISTANT:
Plan is confirmed. Let me proceed with the edits.

---

ASSISTANT:
Let me verify the changes were applied correctly.

---

ASSISTANT:
All changes verified. Let me run the tests now.

---

ASSISTANT:
The 4 previously-ignored HIR tests now pass. But our panic changes exposed 9 more tests with broken source inputs. Let me read these failing tests to understand and fix them.

---

ASSISTANT:
The 4 previously-ignored HIR tests pass. The other 8 parse-failures need `;` added too (same pattern). One test (`test_unknown_type`) relied on the old silent-return behavior for resolution errors.

Let me fix all of them:

---

ASSISTANT:
Almost there! `test_proc_call_args_match` still fails with a `MissingReturnAnnotation` error. The issue is that `main` needs a `-> Int` return annotation since `add(1, 2)` returns `Int`. Let me fix it:

---

ASSISTANT:
All 142 tests pass, 0 failed, 6 ignored (pre-existing). Let me conclude.

---

ASSISTANT:
## Summary

**File changed:** `rail-core/src/semantic/type_check.rs` (test-only changes)

### Fix 1: HIR test source inputs — add `;`, remove `#[ignore]`

| Test | Source before | Source after |
|------|--------------|-------------|
| `test_hir_literal_int` | `"proc f() -> Int { 42 }"` | `"proc f() -> Int { 42; }"` |
| `test_hir_binding` | `"let x = const 42 proc f() { x }"` | `"let x = const 42 proc f() { x; }"` |
| `test_hir_binary` | `"proc f() -> Int { 1 + 2 }"` | `"proc f() -> Int { 1 + 2; }"` |
| `test_hir_proc_params` | `"proc f(x: Int, y: Bool) -> Int { x }"` | `"proc f(x: Int, y: Bool) -> Int { x; }"` |

All four `#[ignore = "..."]` lines removed.

### Fix 2: Test helpers panic instead of silent empty return

- **`type_check_source`** (line 1068): `Err(_) => return vec![]` → `panic!("test source failed to parse: {source}\n{parse_errors:?}")`
- **`type_check_source`** (line 1075): resolution error → `panic!("test source had resolution errors: {errors:?}\n--- source ---\n{source}")`
- **`type_check_to_hir`** (line 1107): same parse panic
- **`type_check_to_hir`** (line 1114): same resolution panic

### Collateral fixes

The helper panic changes exposed 9 other tests with broken inputs (previously silently passing):

- **8 tests** missing `;` in expression statements — fixed (same pattern)
- **`test_unknown_type`** — relied on old silent-return for resolution errors → converted to `#[should_panic(expected = "test source had resolution errors")]`
- **`test_proc_call_args_match`** — needed `-> Int` annotation on `main` since `add(1, 2)` returns `Int`

### Test results

```
142 passed; 0 failed; 6 ignored
```
</conversation_update>
