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

Return: pass/fail/ignored counts.

---

ASSISTANT:
**Result: 252 passed, 0 failed, 7 ignored**

Full breakdown:

| Metric | Count |
|--------|-------|
| **Passed** | 252 |
| **Failed** | 0 |
| **Ignored** | 7 |
| **Measured** | 0 |
| **Filtered out** | 0 |
| **Doc-tests** | 0 (all passed) |

**1 warning** (not an error): unused import `interner` at `rail-core/src/semantic/resolution.rs:728`.

The 7 ignored tests are expected — they're annotated with `#[ignore]` and correspond to features not yet implemented in the parser (if-expressions, float literals, string literals).
</conversation_update>
