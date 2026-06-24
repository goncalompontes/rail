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
Create an implementation plan for the optimization rework in the rail compiler at /home/pontes/rail.

## Decisions

D-22: Scope — Option C: move to passes.rs + tests + inter-procedural folding/propagation/DCE + branch elimination + Jump chain collapsing + call graph + topological sort + recursion limit + inlining.

### Inter-procedural details
- Build a call graph (which proc calls which)
- Topological sort: process leaf procs (those that call nothing) first
- Recursion limit: emit a compiler error if recursion limit is hit, but continue processing other procs (don't early exit)
- Inlining: replace calls with constant results when the callee is a pure constant expression

## Current state

All 6 optimization functions live in `mir.rs` (1601 lines, lines 784-1087). `passes.rs` is empty (4 lines). No optimization tests exist.

### Functions to extract from mir.rs:
- `fold_constants` — folds Binary/Unary with const operands
- `propagate_constants` — replaces Temp refs with Const when Copy(Const)
- `fold_make_composite` — folds MakeComposite with all-const args
- `dce` — removes unused instructions
- `optimize` — fixpoint loop over intra-procedural passes
- `optimize_program` — runs optimize on all procs
- Helper functions: `replace_value_temps`, `replace_in_value`, `collect_op_temps`, `collect_value_temps`

### Key MIR types (from mir.rs)
All are `pub`, importable via `crate::optimizer::mir::*`:
- `Cfg<'tcx>` — slots for type definitions
- `Cfg<'tcx>` — entry_block, blocks (SlotMap), ret_ty
- `Cfg<'tcx>` functions like fold_constants operate on &mut Cfg
- `MirProgram<'tcx>` — procs: HashMap, startup: Option
- `Terminator::Return(Option, TempId)` — carries return value

## Implementation plan

### Step 1 — Move existing passes from mir.rs to passes.rs
- Move all 6 optimization functions + 4 helpers from mir.rs to passes.rs
- Add proper imports in passes.rs for MIR types, BinaryOp, UnaryOp, Literal, etc.
- Update optimizer/mod.rs if needed (it already has pub mod passes)
- Keep the original functions in mir.rs as thin wrappers that delegate to passes.rs for backward compatibility (or remove entirely)

### Step 2 — Add call graph + topological sort
- Define `CallGraph` struct in passes.rs:
```rust
pub struct CallGraph {
    /// Map from proc name to set of callee names
    calls: HashMap<Spur, HashSet<Spur>>,
    /// Map from proc name to set of caller names
    called_by: HashMap<Spur, HashSet<Spur>>,
}
```
- Build call graph by scanning all CFGs for Op::Call instructions
- Topological sort using Kahn's algorithm (in-degree based)
- Detect cycles and report as compiler errors (recursion limit)

### Step 3 — Inter-procedural passes
- Add `fold_constants_ip(mir: &mut MirProgram)` that processes procs in topological order, propagating constants across call boundaries
- Add `dce_ip(mir: &mut MirProgram)` that removes unreachable procs
- Use the call graph to determine which procs are reachable from entry points (main proc, startup)
- Add recursion limit that returns error but doesn't stop processing

### Step 4 — Inlining
- Add `inline_const_calls(cfg: &mut Cfg, call_graph: &CallGraph, all_procs: &HashMap)` — for each Call instruction where the callee is a pure constant expression (single Copy(Const) after folding), replace the call instruction with Copy(Const) directly
- This is essentially selective inlining for constant expressions

### Step 5 — Branch elimination + Jump chain collapsing
- `eliminate_dead_branches(cfg)` — if Branch cond is Const(Bool(true)), replace with Jump(then_block); if Const(Bool(false)), replace with Jump(else_block)
- `collapse_jump_chains(cfg)` — if a block ends with Jump(next) and next has only one predecessor, merge the blocks
- These are standard intra-procedural CFG simplifications

### Step 6 — Tests
- Test each moved function still works (fold_constants, propagate, dce, optimize)
- Test inter-procedural: proc A calls proc B where B is constant → B's result propagated to A
- Test call graph construction and topological sort
- Test branch elimination on constant conditions
- Test Jump chain collapsing
- Test recursion limit error reporting
- Test that unreachable procs are removed by DCE

### Step 7 — Update optimize/optimize_program
- `optimize_program(mir)` now:
  1. Build call graph
  2. Run intra-procedural passes on each proc (fold → propagate → fold_make → dce)
  3. Run branch elimination
  4. Run Jump chain collapsing
  5. Run inter-procedural passes (inline const calls, propagate across boundaries)
  6. Run DCE again (removes now-unreachable procs)
  7. Repeat until no change or iteration limit reached

Return the full PLAN.md content.

---

ASSISTANT:
Now let me read the MIR file to understand the optimization functions and types.

---

ASSISTANT:
Now let me check the lib.rs exports and see if there are existing optimizer tests.

---

ASSISTANT:
Now let me check what's imported from ast to understand Literal/BinaryOp/UnaryOp.

---

ASSISTANT:
I now have a complete picture of the codebase. Let me write the plan.

---

ASSISTANT:
Now I have full understanding of the codebase. Here's the implementation plan:

---

# Plan: Optimization Rework — Inter-procedural Passes, Branch Elimination, CFG Simplification

## Overview

Extends the existing intra-procedural optimization passes (fold_constants, propagate_constants, fold_make_composite, dce) with inter-procedural analysis: call graph construction, topological sort, constant propagation across calls, selective inlining of constant expressions, branch elimination, and jump chain collapsing. All pass logic moves from `mir.rs` (1601 lines) to `passes.rs` (currently 4 lines) with proper tests.

## Requirements

- Move all 6 optimization functions + 4 helpers from `mir.rs` to `passes.rs`
- Build a call graph + topological sort; process leaf procs first
- Propagate constants across call boundaries (inter-procedural constant folding)
- Inline calls to pure constant callees (single Copy(Const) after folding)
- Eliminate dead branches where cond is a constant Bool
- Collapse jump chains (block ending with Jump(next) where next has one predecessor)
- Dead code elimination at program level (remove unreachable procs)
- Recursion limit: emit compiler error but continue processing other procs
- Full test suite for each pass
- `optimize_program` becomes a multi-phase fixpoint loop using all passes

## Architecture Changes

- **Modified**: `rail-core/src/optimizer/passes.rs` — all pass logic (empty → ~500 lines)
- **Modified**: `rail-core/src/optimizer/mir.rs` — remove optimization functions, keep thin wrappers or delete
- **Modified**: `rail-core/src/optimizer/mod.rs` — if new types need to be re-exported
- **New types in passes.rs**: `CallGraph`, `OptimizeError`, `RecursionLimit`
- **No changes** to: MIR types, Cfg, MirProgram, MirLower, MirVerify — these stay in mir.rs

## Implementation Steps

### Step 1 — Move existing passes from mir.rs to passes.rs

**Files**: `rail-core/src/optimizer/passes.rs`, `rail-core/src/optimizer/mir.rs`

**Task**: Move all 6 optimization functions + 4 helpers from mir.rs (lines 784-1087) to passes.rs. Add proper imports in passes.rs for MIR types (`Cfg`, `MirProgram`, `TempId`, `Value`, `Op`, `Terminator`, `Instruction`, `BlockId`), `BinaryOp`, `UnaryOp`, `Literal`, `Spur`. Keep the original functions in mir.rs as thin public wrappers that delegate to passes.rs (preserving the existing public API surface).

Functions to move:
- `fold_constants(cfg: &mut Cfg) -> bool`
- `propagate_constants(cfg: &mut Cfg) -> bool`
- `replace_value_temps(op: &mut Op, const_values: &HashMap<TempId, Value>) -> bool`
- `replace_in_value(val: &mut Value, const_values: &HashMap<TempId, Value>) -> bool`
- `fold_make_composite(cfg: &mut Cfg) -> bool`
- `dce(cfg: &mut Cfg) -> bool`
- `collect_op_temps(op: &Op, temps: &mut HashSet<TempId>)`
- `collect_value_temps(val: &Value, temps: &mut HashSet<TempId>)`
- `optimize(cfg: &mut Cfg)`
- `optimize_program(mir: &mut MirProgram)`

Imports needed in passes.rs:
```rust
use std::collections::{HashMap, HashSet};
use lasso::Spur;
use crate::ast::{BinaryOp, Literal, UnaryOp};
use crate::optimizer::mir::{
    Cfg, MirProgram, TempId, Value, Op, Terminator, Instruction, BlockId,
};
```

**Verify**: `cargo build -p rail-core` passes (functions still accessible from mir.rs), all MIR type imports resolve. Wrappers in mir.rs work by `use super::passes::{fold_constants, ...};`.

### Step 2 — Add CallGraph struct + topological sort

**File**: `rail-core/src/optimizer/passes.rs`

**Task**: Define `CallGraph` struct:
```rust
pub struct CallGraph {
    /// Map from proc name to set of callee names
    calls: HashMap<Spur, HashSet<Spur>>,
    /// Map from proc name to set of caller names
    called_by: HashMap<Spur, HashSet<Spur>>,
}
```

Implement:
- `CallGraph::build(mir: &MirProgram) -> Self` — scan every `Cfg` block for `Op::Call { callee, .. }`, record edges
- `CallGraph::topological_sort(&self) -> Result<Vec<Spur>, Vec<Spur>>` — Kahn's algorithm (in-degree based). On success: ordered procs (leaves first). On failure: returns the cycle-forming procs for error reporting
- `CallGraph::reachable_from(&self, entry: Spur) -> HashSet<Spur>` — BFS/DFS from entry point for DCE
- `CallGraph::is_leaf(&self, proc: Spur) -> bool` — proc has no outgoing calls

Recursion limit: define `const RECURSION_LIMIT: usize = 64`. When building the sort, if the sort exceeds this depth, return `Err(RecursionLimit(procs_in_cycle))`. The error is emitted as a compiler diagnostic but processing continues for other procs.
