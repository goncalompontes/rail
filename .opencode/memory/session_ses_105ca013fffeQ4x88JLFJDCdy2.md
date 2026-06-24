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
Add comprehensive tests for Phase 5 (composite instantiation lowering) in the rail compiler at /home/pontes/rail.

Tests go in two files:

## 1. Type checker tests — add to `rail-core/src/semantic/type_check.rs` test module

Add tests for `check_init_expr`:

```rust
#[test]
fn test_init_positional() {
    let errors = type_check_source("
        composite Point { x: Int, y: Int }
        let p = new Point(1, 2)
        proc f() -> Int { p.x }
    ");
    assert!(errors.is_empty(), "expected no errors, got: {errors:?}");
}

#[test]
fn test_init_named() {
    let errors = type_check_source("
        composite Point { x: Int, y: Int }
        let p = new Point { x: 1, y: 2 }
        proc f() -> Int { p.x }
    ");
    assert!(errors.is_empty(), "expected no errors, got: {errors:?}");
}

#[test]
fn test_init_named_reordered() {
    let errors = type_check_source("
        composite Point { x: Int, y: Int }
        let p = new Point { y: 2, x: 1 }
        proc f() -> Int { p.x }
    ");
    assert!(errors.is_empty(), "expected no errors, got: {errors:?}");
}

#[test]
fn test_init_empty_composite() {
    let errors = type_check_source("
        composite Empty { }
        let e = new Empty()
        proc f() { }
    ");
    assert!(errors.is_empty(), "expected no errors, got: {errors:?}");
}

#[test]
fn test_init_arg_count_mismatch() {
    let errors = type_check_source("
        composite Point { x: Int, y: Int }
        let p = new Point(1)
    ");
    assert!(!errors.is_empty(), "expected InitArgCount error");
    assert!(errors.iter().any(|e| matches!(e.kind, TypeErrorKind::InitArgCount { .. })));
}
```

## 2. MIR lowering tests — add to `rail-core/src/optimizer/mir.rs` test module

Add tests for Op::MakeComposite in MIR:

```rust
#[test]
fn test_mir_make_composite_positional() {
    let mir = lower_to_mir("
        composite Point { x: Int, y: Int }
        let p = new Point(1, 2)
        proc f() -> Int { p.x }
    ");
    // The binding should produce a CFG with a MakeComposite instruction
    let p_name = interner::intern("p");
    let cfg = mir.procs.get(&p_name).expect("expected binding p to have a CFG");
    let entry = &cfg.blocks[cfg.entry_block];
    assert!(
        entry.instructions.iter().any(|i| matches!(i.op, Op::MakeComposite { .. })),
        "expected MakeComposite instruction"
    );
}

#[test]
fn test_mir_make_composite_named() {
    let mir = lower_to_mir("
        composite Point { x: Int, y: Int }
        let p = new Point { x: 1, y: 2 }
    ");
    let p_name = interner::intern("p");
    let cfg = mir.procs.get(&p_name).expect("expected binding p to have a CFG");
    let entry = &cfg.blocks[cfg.entry_block];
    assert!(
        entry.instructions.iter().any(|i| matches!(i.op, Op::MakeComposite { .. })),
        "expected MakeComposite instruction for named init"
    );
}

#[test]
fn test_mir_make_composite_empty() {
    let mir = lower_to_mir("
        composite Empty { }
        let e = new Empty()
    ");
    let e_name = interner::intern("e");
    let cfg = mir.procs.get(&e_name).expect("expected binding e to have a CFG");
    let entry = &cfg.blocks[cfg.entry_block];
    let has_make = entry.instructions.iter().any(|i| matches!(i.op, Op::MakeComposite { .. }));
    assert!(has_make, "expected MakeComposite for empty composite");
}
```

## 3. MIR verification tests

Add a test module or extend the existing test module in `rail-core/src/optimizer/mir.rs`:

```rust
#[test]
fn test_mir_verify_passes() {
    let mir = lower_to_mir("
        composite Point { x: Int, y: Int }
        let p = new Point(1, 2)
    ");
    // Get the CFG for binding p
    let p_name = interner::intern("p");
    let cfg = mir.procs.get(&p_name).unwrap();
    let verify = MirVerify::new();
    let errors = verify.verify(cfg);
    assert!(errors.is_empty(), "verification failed: {errors:?}");
}

#[test]
fn test_mir_verify_binary() {
    let mir = lower_to_mir("proc f() -> Int { 1 + 2 }");
    let f_name = interner::intern("f");
    let cfg = mir.procs.get(&f_name).unwrap();
    let verify = MirVerify::new();
    let errors = verify.verify(cfg);
    assert!(errors.is_empty(), "verification failed: {errors:?}");
}
```

## Important

- The test sources may need `proc f() { }` as a dummy proc if the parser requires at least one proc definition. Check by running the tests.
- Named init uses `new Type { field: value }` syntax — the parser may or may not support this. Check and adjust test sources accordingly.
- `lower_to_mir` helper already exists in `mir.rs`'s test module.

## Verify

Run:
```bash
cargo test -p rail-core 2>&1
```

All tests must pass. Report pass/fail counts.

---

ASSISTANT:
Let me look at the HIR types and the init expression syntax to make sure the test sources will parse correctly.

---

ASSISTANT:
Good, I now understand the codebase. Let me first run the existing tests to get a baseline, then add the tests.

---

ASSISTANT:
Let me check if there are existing field access tests to understand how the type checker handles field access types.

---

ASSISTANT:
Now I have all the context I need. Let me add the tests in both files.

First, the type checker tests — I'll add them at the end of the test module in `type_check.rs`:

---

ASSISTANT:
Plan confirmed and implementation steps 1-5 are complete. Now adding Step 6 tests. Let me write them.

---

ASSISTANT:
Good, the type checker tests are added. Now let me add the MIR tests. Let me first check the structure of the test module in `mir.rs`:

---

ASSISTANT:
Now let me run the tests:

---

ASSISTANT:
The issue is the composite field syntax — fields are separated by whitespace, not commas. Let me check:

---

ASSISTANT:
The parser doesn't use commas in composite field declarations. Let me fix all test sources.
</conversation_update>
