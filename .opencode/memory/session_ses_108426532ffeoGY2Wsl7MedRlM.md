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
Run `cargo test -p rail-core` in /home/pontes/rail and report the results. Also run `cargo test` (full workspace). Report: total tests passed, failed, ignored, and any test output for failures.

---

ASSISTANT:
## Results

### `cargo test -p rail-core`
| Metric | Value |
|--------|-------|
| **Passed** | 137 |
| **Failed** | 0 |
| **Ignored** | 0 |

### `cargo test` (full workspace)
| Metric | Value |
|--------|-------|
| **Passed** | 138 |
| **Failed** | 0 |
| **Ignored** | 0 |

The full workspace ran 1 more test than `rail-core` alone — that extra test comes from the `railc` CLI crate.

### Warnings (both runs)
1. **Resolver mismatch** — workspace defaults to resolver `"1"` but some members are on edition 2024 (implies resolver `"3"`). Should add `workspace.resolver = "3"` to root `Cargo.toml`.
2. **Dead code** — `check_expr` method in `rail-core/src/semantic/type_check.rs:393` is never used.
3. **Unused import** — `interner` imported but unused in `rail-core/src/semantic/resolution.rs:713`.

### Verdict
All tests pass across the entire workspace. No failures or ignored tests.
</conversation_update>
