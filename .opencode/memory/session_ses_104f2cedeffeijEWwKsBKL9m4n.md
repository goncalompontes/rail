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
Restructure the optimizer module in the rail compiler at /home/pontes/rail.

## Step 1: Create passes directory structure

Convert `rail-core/src/optimizer/passes.rs` (currently a single file) into a directory with sub-modules:

```bash
mkdir -p rail-core/src/optimizer/passes
# Move the existing passes.rs content temporarily
```

Actually, create it directly:

1. Create directory: `rail-core/src/optimizer/passes/`
2. Create these files:

### `rail-core/src/optimizer/passes/mod.rs`
```rust
//! Optimization passes for MIR.
//!
//! Contains intra-procedural and inter-procedural optimization passes,
//! CFG simplification, and dead code elimination.

pub mod cfg;
pub mod dce;
pub mod fold;
pub mod ip;

use std::collections::{HashMap, HashSet};
use lasso::Spur;
use crate::optimizer::mir::{Cfg, MirProgram};
```

### `rail-core/src/optimizer/passes/fold.rs`
Move these functions from `mir.rs` (currently lines 790-976):
- `fold_constants`
- `propagate_constants`
- `replace_value_temps`
- `replace_in_value`
- `fold_make_composite`

Plus all their internal helpers.

File needs these imports:
```rust
use std::collections::HashMap;
use crate::ast::{BinaryOp, Literal, UnaryOp};
use crate::optimizer::mir::{Cfg, TempId, Value, Op, Instruction, Terminator, BlockId};
```

### `rail-core/src/optimizer/passes/dce.rs`  
Move these functions from `mir.rs` (currently lines 994-1054):
- `dce`
- `collect_op_temps`
- `collect_value_temps`

```rust
use std::collections::{HashMap, HashSet};
use crate::optimizer::mir::{Cfg, TempId, Value, Op, Instruction, Terminator, BlockId};
```

### `rail-core/src/optimizer/passes/ip.rs` (new, empty stub)
```rust
//! Inter-procedural optimization passes.
//!
//! Currently empty — will contain fold_constants_ip, inline_const_calls.
```

### `rail-core/src/optimizer/passes/cfg.rs` (new, empty stub)
```rust
//! CFG simplification passes.
//!
//! Currently empty — will contain eliminate_dead_branches, collapse_jump_chains.
```

### `rail-core/src/optimizer/mir.rs` — replace moved functions
Replace the moved functions in mir.rs with thin wrappers that delegate to the passes module:

At the top of mir.rs, add after existing imports:
```rust
use super::passes;
```

Then for each moved function, REPLACE the implementation with a thin wrapper:
```rust
pub fn fold_constants<'tcx>(cfg: &mut Cfg<'tcx>) -> bool {
    passes::fold::fold_constants(cfg)
}
```

Apply this for: `fold_constants`, `propagate_constants`, `fold_make_composite`, `dce`, `optimize`, `optimize_program`, and all helpers.

Make sure the optimized function and the thin wrapper have the SAME signature.

## Verify

```bash
cargo build -p rail-core 2>&1 && cargo test -p rail-core 2>&1
```

All 172 tests must still pass. Return the output.

---

ASSISTANT:
Now let me read `mir.rs` to find the functions that need to be moved:

---

ASSISTANT:
Let me read the full `mir.rs` and `mod.rs` files:

---

ASSISTANT:
Let me read the rest of mir.rs to see the remaining test code:

---

ASSISTANT:
Now I have a complete understanding of the current code. Let me implement the restructuring.

---

ASSISTANT:
Now let me create all four sub-module files and edit `mir.rs`:

---

ASSISTANT:
Now create `fold.rs` and `dce.rs`:

---

ASSISTANT:
Now let me edit `mir.rs` to add the `passes` import and replace the moved functions with thin wrappers:

---

ASSISTANT:
Now let's build and test:

---

ASSISTANT:
One warning — unused `HashMap` in `dce.rs`. Let me fix that:

---

ASSISTANT:
All 172 tests pass. The one warning (`unused import: interner` in `resolution.rs`) is pre-existing and unrelated to our changes.

Let me verify the final directory structure:

---

ASSISTANT:
Done. Here's a summary of what changed:

**Files created (4):**
- `rail-core/src/optimizer/passes/mod.rs` — module declarations for sub-modules
- `rail-core/src/optimizer/passes/fold.rs` — `fold_constants`, `propagate_constants`, `replace_value_temps`, `replace_in_value`, `fold_make_composite`
- `rail-core/src/optimizer/passes/dce.rs` — `dce`, `collect_op_temps`, `collect_value_temps`
- `rail-core/src/optimizer/passes/ip.rs` — empty stub (inter-procedural passes)
- `rail-core/src/optimizer/passes/cfg.rs` — empty stub (CFG simplification)

**Files deleted (1):**
- `rail-core/src/optimizer/passes.rs` — replaced by `passes/` directory

**Files modified (1):**
- `rail-core/src/optimizer/mir.rs` — added `use super::passes;`, replaced ~300 lines of implementation with thin delegation wrappers

**Key design decisions:**
- All 6 public functions (`fold_constants`, `propagate_constants`, `fold_make_composite`, `dce`, `optimize`, `optimize_program`) remain public in `mir.rs` with identical signatures, now delegating to `passes::fold::*` and `passes::dce::*`
- Private helper functions (`replace_value_temps`, `replace_in_value`, `collect_op_temps`, `collect_value_temps`) moved entirely into their respective sub-modules — no wrappers needed since nothing in `mir.rs` calls them directly
- `optimize` and `optimize_program` kept in `mir.rs` as they orchestrate passes rather than being passes themselves
</conversation_update>
