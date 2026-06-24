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
Run the full test suite for rail-core at /home/pontes/rail:

```bash
cargo test -p rail-core 2>&1
```

Return: pass/fail/ignored counts and any failures.

---

ASSISTANT:
## rail-core Test Results

| Result | Count |
|--------|-------|
| **Passed** | 150 |
| **Failed** | 0 |
| **Ignored** | 7 |
| **Filtered** | 0 |

### All 150 tests passed. No failures.

### 7 Ignored (expected — features not yet implemented)

All ignored tests are for parser features still pending:

- `optimizer::mir::tests::test_mir_if_diamond` — if-expression parser not implemented yet
- `semantic::type_check::tests::test_if_*` (4 tests) — If-expressions not yet supported by the parser
- `semantic::type_check::tests::test_literal_float` — Float literals not yet supported by the parser
- `semantic::type_check::tests::test_literal_string` — String literals not yet supported by the parser

### 1 Warning (non-blocking)

```
warning: unused import: `interner`
   --> rail-core/src/semantic/resolution.rs:736:9
```

Unused import lint — harmless, easy to clean up with `cargo fix`.
</conversation_update>
