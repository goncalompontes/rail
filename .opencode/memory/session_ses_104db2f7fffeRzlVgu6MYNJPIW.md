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
Enable pedantic clippy lints in the rail compiler at /home/pontes/rail.

## Step 1: Create clippy.toml

Create `rail-core/clippy.toml`:
```toml
# Rail core clippy configuration
# Enable pedantic lints to maintain high code quality
# Individual lints can be suppressed below

# Allow certain pedantic lints that are too noisy for this project
allow = [
    "too_many_lines",     # Some compiler functions are inherently long
    "module_name_repetitions",  # rail-core prefix is fine
    "similar_names",      # Overly strict for short variable names
]

# Raise the cognitive complexity threshold for compiler code
cognitive-complexity-threshold = 30
```

Also create a workspace-level `clippy.toml` at `/home/pontes/rail/clippy.toml`:
```toml
# Workspace clippy configuration
# Rail compiler workspace
```

## Step 2: Enable pedantic lints in lib.rs

At the top of `rail-core/src/lib.rs` (after the module declarations), add:
```rust
// Enable pedantic clippy lints for high code quality
#![warn(clippy::pedantic)]
// Suppress lints that are too noisy for compiler code
#![allow(
    clippy::too_many_lines,        // compiler functions are inherently long
    clippy::module_name_repetitions, // rail-core naming is fine
    clippy::similar_names,          // overly strict for short variables
    clippy::cast_possible_truncation, // necessary for usize→u32 conversions
    clippy::cast_sign_loss,         // necessary for some conversions
    clippy::cast_precision_loss,    // necessary for int→float conversions
)]
```

## Step 3: Run clippy to confirm RED state

```bash
cargo clippy -p rail-core 2>&1 | grep 'warning:' | head -10
```

This should show pedantic warnings now. Return the output.

Note: This is the RED phase — we want to see warnings/errors. Don't fix anything yet.

---

ASSISTANT:
I'll start by reading the files I need to modify.

---

ASSISTANT:
Now I'll create both `clippy.toml` files and edit `lib.rs` to enable pedantic lints.

---

ASSISTANT:
Files created and lib.rs updated. Now let me run clippy to see the warnings.

---

ASSISTANT:
No warnings with that grep. Let me run clippy directly to see full output.

---

ASSISTANT:
The `allow` field isn't valid in `clippy.toml` — those suppressions should be source-level only. Let me fix that.

---

ASSISTANT:
RED state confirmed. Let me show the first 10 warnings as requested:

---

ASSISTANT:
Done. RED state confirmed — pedantic clippy lints are now active.

**Summary:**

| File | Action |
|------|--------|
| `rail-core/clippy.toml` | Created — sets `cognitive-complexity-threshold = 30` |
| `clippy.toml` (workspace root) | Created — minimal workspace config |
| `rail-core/src/lib.rs` | Added `#![warn(clippy::pedantic)]` with 6 suppressed lints |

**Clippy output:** 138 warnings generated. Top categories visible in the first 10:
- `elidable_lifetime_names` — explicit lifetimes that could be `'_`
- `match_same_arms` — identical match arm bodies
- `must_use_candidate` — pure functions missing `#[must_use]`
- `doc_markdown` — missing backticks in docs

This is the RED phase — no fixes applied. Ready for the next step (green phase) when you are.
</conversation_update>
