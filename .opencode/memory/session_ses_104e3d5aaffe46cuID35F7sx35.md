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
Fix all issues found in Phase 6b verification in the rail compiler at /home/pontes/rail.

## Fix 1: CRITICAL — panic in collapse_jump_chains (cfg.rs:84)

**Problem**: When blocks are inserted in linear order A, B, C, `blocks_to_remove` is `[(A,B), (B,C)]`. Processing (A,B) removes B, then (B,C) tries to access removed block B — panic.

**Fix**: Skip pairs where the source or target was already removed:

In `collapse_jump_chains` in `rail-core/src/optimizer/passes/cfg.rs`, after the `for (source, target)` loop starts, add:
```rust
// Skip if target block was already removed by a previous iteration
if !cfg.blocks.contains_key(*target) || !cfg.blocks.contains_key(*source) {
    continue;
}
```

## Fix 2: MEDIUM — CallGraph::build ignores mir.startup (mod.rs:28-51)

**Problem**: Startup CFG is not scanned for Call ops. Procs called only from startup appear unreachable and get removed by dce_program.

**Fix**: In `CallGraph::build` in `passes/mod.rs`, after scanning `mir.procs`, also scan `mir.startup`:

```rust
// Also scan startup CFG for calls
if let Some(ref startup_cfg) = mir.startup {
    for block in startup_cfg.blocks.values() {
        for instr in &block.instructions {
            if let Op::Call { callee, .. } = &instr.op {
                called_by.entry(*callee).or_default().insert(Spur::from_raw(u32::MAX)); // sentinel
            }
        }
    }
}
```

Actually, a cleaner approach: just treat startup as an entry point for reachability. In `dce_program` in `passes/dce.rs`, change the entry point detection to also include "startup has a Some(cfg)" as an intrinsic entry.

**Fix for dce_program (dce.rs)**: Change the entry point detection:

```rust
pub fn dce_program<'tcx>(
    mir: &mut crate::optimizer::mir::MirProgram<'tcx>,
    call_graph: &super::CallGraph,
) -> bool {
    let mut entry_points = Vec::new();
    
    // Find entry points by name
    for name in mir.procs.keys() {
        let name_str = crate::interner::resolve(*name);
        if name_str == "main" || name_str == "startup" {
            entry_points.push(*name);
        }
    }
    
    // If there's a startup block, treat all procs called from it as reachable
    // by also scanning startup blocks for call targets
    if let Some(ref startup_cfg) = mir.startup {
        for block in startup_cfg.blocks.values() {
            for instr in &block.instructions {
                if let Op::Call { callee, .. } = &instr.op {
                    entry_points.push(*callee);
                }
            }
        }
    }
    
    // Compute reachable set
    let mut reachable: HashSet<Spur> = HashSet::new();
    for entry in &entry_points {
        reachable.extend(call_graph.reachable_from(*entry));
    }
    for entry in &entry_points {
        reachable.insert(*entry);
    }
    
    // Remove unreachable procs
    let before = mir.procs.len();
    mir.procs.retain(|name, _| reachable.contains(name));
    mir.procs.len() != before
}
```

## Fix 3: Clippy fixes (5 errors)

### 3a. cfg.rs:23 — collapsible_if
Collapse nested if let. Look at line 23 and combine the conditions using `&& let`.

### 3b. dce.rs:107 — let_and_return
Change:
```rust
let changed = mir.procs.len() != before;
changed
```
To:
```rust
mir.procs.len() != before
```

### 3c. ip.rs:48 — collapsible_if
Same pattern — collapse nested if let.

### 3d. mod.rs:60 — for_kv_map
Change:
```rust
for (_, callees) in &self.calls {
```
To:
```rust
for callees in self.calls.values() {
```

### 3e. mod.rs:106 — collapsible_if
Same pattern — collapse nested if let.

## Verify

```bash
cargo clippy -p rail-core -- -D warnings 2>&1 && cargo build -p rail-core 2>&1 && cargo test -p rail-core 2>&1
```

All must pass cleanly. Return the output.

---

ASSISTANT:
Now I have a clear picture of all the files and the required changes. Let me apply all 5 fixes.

---

ASSISTANT:
Fix 3a: collapsible_if in cfg.rs

---

ASSISTANT:
Fix 3b: let_and_return in dce.rs

---

ASSISTANT:
Fix 3c: collapsible_if in ip.rs

---

ASSISTANT:
Fix 3d: for_kv_map in mod.rs

---

ASSISTANT:
Fix 3e: collapsible_if in mod.rs

---

ASSISTANT:
Now Fix 2: dce_program needs to handle startup CFG calls. Let me read the current state of dce.rs after the earlier edit.

---

ASSISTANT:
Now let me update the `test_dce_program_startup_is_entry_point` test to actually verify the startup call scanning fix:

---

ASSISTANT:
I already have the test content from the initial read. Let me update the startup test to actually verify the fix:

---

ASSISTANT:
All changes applied. Now let me verify with the three checks:

---

ASSISTANT:
The brace structure got messed up after collapsing. Let me fix it:

---

ASSISTANT:
Let me verify the other files had correct brace structure:

---

ASSISTANT:
The ip.rs braces are off. Let me fix them:

---

ASSISTANT:
Clippy passes cleanly. Now build and test:

---

ASSISTANT:
All three checks pass cleanly. Here's a summary of the changes:

## Files Changed

### `rail-core/src/optimizer/passes/cfg.rs` (2 changes)
- **Fix 1** (lines 74-78, +4): Added guard in `collapse_jump_chains` to skip pairs where source or target was already removed by a previous iteration, preventing the panic when chains like A→B→C are processed in linear order.
- **Fix 3a** (line 23, -2): Collapsed nested `if let` into `&& let` chain.

### `rail-core/src/optimizer/passes/dce.rs` (3 changes)
- **Fix 2** (lines 92-101, +10): Added scanning of `mir.startup` blocks for `Op::Call` instructions in `dce_program`. Callees found are treated as entry points, preventing them from being incorrectly removed as unreachable.
- **Fix 3b** (line 106, -2): Removed redundant `let changed = ...` and direct return — just returns the expression directly.
- **Test update**: Renamed and rewrote `test_dce_program_startup_is_entry_point` → `test_dce_program_startup_calls_preserved` to properly verify that a proc called only from startup is preserved.

### `rail-core/src/optimizer/passes/ip.rs` (1 change)
- **Fix 3c** (line 48, -3): Collapsed nested `if let` into `&& let` chain.

### `rail-core/src/optimizer/passes/mod.rs` (2 changes)
- **Fix 3d** (line 60, -1): Changed `for (_, callees) in &self.calls` to `for callees in self.calls.values()`.
- **Fix 3e** (line 106, -3): Collapsed nested `if let` into `&& let` chain and fixed brace structure.

## Verification
- `cargo clippy -p rail-core -- -D warnings` — **passes cleanly**
- `cargo build -p rail-core` — **compiles successfully**
- `cargo test -p rail-core` — **252 passed, 0 failed, 7 ignored** (pre-existing)
</conversation_update>
