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
Run full build and test for rail-core at /home/pontes/rail:

1. `cargo build -p rail-core 2>&1`
2. `cargo test -p rail-core 2>&1`

Return both outputs.

---

ASSISTANT:
## Execution Complete

**Mode:** direct-stock-tools
**Files touched:** none
**Summary:** Ran cargo build and cargo test for `rail-core`.

### Build Output
**Result:** PASS (with one warning)
```
warning: virtual workspace defaulting to `resolver = "1"` despite one or more workspace members being on edition 2024 which implies `resolver = "3"`
    Finished `dev` profile [unoptimized + debuginfo] target(s) in 0.05s
```

### Test Output
**Result:** FAILED — 157 passed, **3 failed**, 7 ignored

| Failed Test | Root Cause |
|---|---|
| `optimizer::mir::tests::test_mir_make_composite_named` | `InitArgType` errors: expected `Int`, found `Unknown` for both fields |
| `semantic::type_check::tests::test_init_named` | Same `InitArgType` errors — field types not resolving |
| `semantic::type_check::tests::test_init_named_reordered` | Same — reordered named fields also fail |

All 3 failures share the same symptom: when type-checking a named composite initialization (e.g., `Foo(a: 1, b: 2)`), the field types are resolving to `Unknown` instead of `Int`. This looks like the name resolver isn't resolving composite field types before the type checker validates init arguments. The 7 ignored tests are expected (if-expressions, float/string literals not yet implemented in the parser).

**Verification:** Both commands ran to completion with visible output.
**Issues:** 3 test failures — all related to named composite init type resolution.
</conversation_update>
