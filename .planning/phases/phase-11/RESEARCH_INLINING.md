# Research: Procedure Inlining in Rail's CFG-based MIR

## Overview

This document records research into implementing a general procedure inlining pass for Rail's MIR (Mid-level IR). The current optimizer has a limited inliner (`inline_const_calls`) that only handles constant-returning callees with no arguments. The goal is a full inliner that integrates any non-recursive procedure's CFG into the caller's CFG.

---

## 1. Rail MIR Data Structures (Review)

### Key Types

| Type | Nature | Collision Concern |
|------|--------|-------------------|
| `TempId(u32)` | Dense u32 wrapper, allocated from 0 | **YES** — callee temps collide with caller temps |
| `BlockId` | SlotMap key (`slotmap::new_key_type!`) | **YES** — keys are unique per `SlotMap` instance |
| `ProcId` | SlotMap key | Global — no collision concern |
| `Value::Temp(TempId, Ty)` | Reference to a temp | Must be remapped during copy |
| `Value::Const(Literal)` | Constant value | Safe to copy as-is |

### Op Kinds Relevant to Inlining

- `Op::Call { callee: ProcId, args: Vec<Value> }` — the instruction being inlined
- `Op::MethodCall { receiver, method, args }` — EXRAIL runtime operation, NOT a procedure call
- All other ops (`Copy`, `Binary`, `Unary`, `Field`, `MakeComposite`) — safe to clone

### Terminators

- `Terminator::Return(Option<Value>)` — callee's exit point, must be converted to jump
- `Terminator::Jump(BlockId)` — within callee or after inlining, must remap BlockId
- `Terminator::Branch { cond, then_block, else_block }` — must remap BlockIds

---

## 2. Algorithm: `inline_procs`

### 2.1 High-Level Flow

```
inline_procs(mir: &mut MirProgram) -> bool
  changed = false
  call_graph = CallGraph::build(mir)

  for each (caller_id, caller_cfg) in mir.procs:
    for each block in caller_cfg.blocks:
      for each instr in block.instructions:
        if instr.op is Call { callee, args }:
          if should_inline(callee_id, caller_id, &call_graph, &mir.procs):
            inline_proc(caller_cfg, block_id, instr_idx, callee_cfg, args)
            changed = true
            // Re-scan this block (new instructions may contain calls)
            // After inlining, re-run intra-procedural passes

  return changed
```

### 2.2 `should_inline` — Safety & Cost Heuristics

```rust
fn should_inline(callee: ProcId, caller: ProcId, cg: &CallGraph, procs: &HashMap<ProcId, Cfg>) -> bool {
    // 1. NO self-recursion
    if callee == caller { return false; }

    // 2. NO mutual recursion (cycle in call graph)
    if cg.calls[&callee].contains(&caller) { return false; }

    // 3. DO inline if callee is a leaf (no Op::Call internals)
    //    or if callee's calls are all small/computational
    //
    //    For Rail: leaf = callee's CFG has zero Op::Call or Op::MethodCall
    let callee_cfg = &procs[&callee];
    let has_calls = callee_cfg.blocks.values()
        .flat_map(|b| &b.instructions)
        .any(|i| matches!(i.op, Op::Call { .. } | Op::MethodCall { .. }));

    // If callee itself makes calls, inlining increases code size significantly.
    // For MVP: only inline leaf procs.
    // Enhancement: cost model based on instruction count.
    if has_calls { return false; }

    // 4. Size heuristic (optional, prevents code bloat)
    let instr_count: usize = callee_cfg.blocks.values()
        .map(|b| b.instructions.len())
        .sum();
    if instr_count > MAX_INLINE_SIZE { return false; }

    true
}
```

**Source:** Dragon Book §12.3 (safety: no recursion), LLVM `InlineCost.cpp` (cost model), Appel §15 (leaf-first inlining).

### 2.3 `inline_proc` — Core Algorithm

```rust
fn inline_proc(
    caller: &mut Cfg,
    call_block: BlockId,
    call_instr_idx: usize,        // index of Call within call_block.instructions
    callee: &Cfg,
    args: &[Value],
) {
    // ── Phase 1: Compute TempId offset ──────────────────────
    let max_temp = compute_max_temp_id(caller);
    let temp_offset = max_temp.map_or(0, |m| m.0 + 1);

    // ── Phase 2: Clone callee blocks into caller ────────────
    let mut block_map: HashMap<BlockId, BlockId> = HashMap::new();
    for (old_id, old_block) in &callee.blocks {
        let mut new_block = old_block.clone();
        // Remap TempIds in instructions and terminators
        remap_block_temps(&mut new_block, temp_offset);
        // Remap param temps to arg values
        replace_params(&mut new_block, callee_params, args);
        let new_id = caller.blocks.insert(new_block);
        block_map.insert(old_id, new_id);
    }

    // ── Phase 3: Remap terminators within cloned blocks ────
    // (BlockId references inside Jump/Branch terminators)
    for (_old_id, new_id) in &block_map {
        let block = &mut caller.blocks[*new_id];
        remap_terminator_block_ids(&mut block.terminator, &block_map);
    }

    // ── Phase 4: Split the call block ──────────────────────
    // Split call_block at call_instr_idx into:
    //   - before_block: instructions[0..call_instr_idx], Jump(callee_entry)
    //   - after_block: instructions[call_instr_idx+1..], original terminator
    let after_block = split_block_after(caller, call_block, call_instr_idx);

    // Replace call_block's terminator with Jump(callee_entry)
    let callee_entry = block_map[&callee.entry_block];
    caller.blocks[call_block].terminator = Terminator::Jump(callee_entry);

    // ── Phase 5: Convert returns to jumps ─────────────────
    let call_dst = caller.blocks[call_block].instructions[call_instr_idx].dst;
    for (_old_id, new_id) in &block_map {
        let block = &mut caller.blocks[*new_id];
        match &block.terminator {
            Terminator::Return(Some(Value::Temp(ret_temp, ty))) => {
                // Return with value: emit Copy before returning
                let copy_dst = call_dst;
                block.instructions.push(Instruction {
                    dst: copy_dst,
                    op: Op::Copy(Value::Temp(*ret_temp, *ty)),
                });
                block.terminator = Terminator::Jump(after_block);
            }
            Terminator::Return(Some(Value::Const(lit))) => {
                block.instructions.push(Instruction {
                    dst: call_dst,
                    op: Op::Copy(Value::Const(lit.clone())),
                });
                block.terminator = Terminator::Jump(after_block);
            }
            Terminator::Return(None) => {
                block.terminator = Terminator::Jump(after_block);
            }
            _ => {} // Jump/Branch — leave unchanged
        }
    }

    // ── Phase 6: Remove the Call instruction ──────────────
    // (It's now dead — the inline expanded it)
    caller.blocks[call_block].instructions.remove(call_instr_idx);
}
```

**Source:** LLVM `InlineFunction.cpp` (mechanics), Dragon Book §12.3 (CFG merging), Muchnick §18.3 (parameter substitution).

---

## 3. Data Structures Needed

### 3.1 Block Mapping

```rust
/// Maps old callee BlockIds to new caller BlockIds after insertion.
type BlockMap = HashMap<BlockId, BlockId>;
```

Since `BlockId` is a slotmap key, it is unique per `SlotMap` instance. Inserting a callee's blocks into the caller's `SlotMap` produces new, unique keys. The mapping is needed to rewrite terminators (`Jump`, `Branch`) that reference callee-internal blocks.

### 3.2 TempId Offset

```rust
/// Compute the maximum TempId used in a Cfg.
fn compute_max_temp_id(cfg: &Cfg) -> Option<TempId> {
    cfg.blocks
        .values()
        .flat_map(|b| b.instructions.iter().map(|i| i.dst))
        .max_by_key(|t| t.0)
}
```

All callee TempIds are shifted by `max_temp + 1`. This is safe because:
- `TempId`s are densely allocated from 0 during lowering
- No temp is ever reused
- The offset guarantees no overlap with caller temps

### 3.3 Parameter Substitution Map

```rust
/// Build a map from callee param TempId → caller argument Value.
fn build_param_map(callee: &Cfg, args: &[Value]) -> HashMap<TempId, Value> {
    // Callee's params are the first N TempIds starting from 0
    // (allocated during lowering in lower_proc_data)
    let mut map = HashMap::new();
    for (i, arg) in args.iter().enumerate() {
        map.insert(TempId(i as u32), arg.clone());
    }
    map
}
```

**Key insight:** Callee parameters in Rail MIR have no defining instruction — they are temps that "arrive" via the calling convention. During lowering, they are registered in the `locals` map but no `Copy` instruction is emitted. When inlining, references to these param temps must be replaced with the actual argument values.

**Source:** Appel §15.1 (parameter substitution = value replacement), Muchnick §18.3.2 (formal-to-actual mapping).

### 3.4 Helper Functions

```rust
/// Remap all TempIds in a block by an offset.
fn remap_block_temps(block: &mut BasicBlock, offset: u32) {
    for instr in &mut block.instructions {
        remap_op_temps(&mut instr.op, offset);
    }
    remap_terminator_temps(&mut block.terminator, offset);
}

/// Replace param temps with actual argument values.
fn replace_params(block: &mut BasicBlock, param_map: &HashMap<TempId, Value>) {
    for instr in &mut block.instructions {
        replace_op_params(&mut instr.op, param_map);
    }
    replace_terminator_params(&mut block.terminator, param_map);
}
```

---

## 4. Block Splitting Details

The call site must be split into two blocks: the code before the Call, and the code after. This mirrors how LLVM handles it in `InlineFunction.cpp`.

```
Before:                    After:
┌──────────────────┐       ┌──────────────────┐
│ instr1           │       │ instr1           │
│ instr2           │       │ instr2           │
│ Call foo(args)   │       │ Jump(callee_entry)│──┐
│ instr4           │       └──────────────────┘  │
│ instr5           │                              │
│ Return(val)      │       ┌──────────────────┐  │
└──────────────────┘       │ (callee blocks)  │◄─┘
                            │ ...              │
                            │ ────────────────  │
                            │ Copy(ret) → dst  │
                            │ Jump(after_block)│──┐
                            └──────────────────┘  │
                                                  │
                            ┌──────────────────┐  │
                            │ instr4           │◄─┘
                            │ instr5           │
                            │ Return(val)      │
                            └──────────────────┘
```

**Implementation approach:** Use the same block-splitting pattern as `lower_if` in `mir.rs` (lines 654-720): create new blocks via `cfg.blocks.insert()`, then set terminators accordingly. No "block splitting" utility exists yet — create one:

```rust
/// Split a block at instruction index `split_at`.
/// Returns the new "after" block id.
/// The original block keeps instructions[0..split_at] and gets Jump(after).
fn split_block(cfg: &mut Cfg, block_id: BlockId, split_at: usize) -> BlockId {
    let block = &cfg.blocks[block_id];
    let after_instructions: Vec<_> = block.instructions[split_at..].to_vec();
    let after_terminator = block.terminator.clone();

    // Truncate original block
    let block = &mut cfg.blocks[block_id];
    block.instructions.truncate(split_at);
    block.terminator = Terminator::Jump(after_id); // placeholder

    // Create continuation block
    let after_id = cfg.blocks.insert(BasicBlock {
        instructions: after_instructions,
        terminator: after_terminator,
    });

    // Fix up original block's terminator
    cfg.blocks[block_id].terminator = Terminator::Jump(after_id);

    after_id
}
```

---

## 5. Return Value Handling

The callee may have multiple `Return` terminators (one per exit path). All must be routed to the continuation block.

| Callee Terminator | Inlined Action |
|---|---|
| `Return(Some(Value::Temp(id, ty)))` | Emit `Copy(Value::Temp(shifted_id, ty))` → `call_dst`, then `Jump(after_block)` |
| `Return(Some(Value::Const(lit)))` | Emit `Copy(Value::Const(lit))` → `call_dst`, then `Jump(after_block)` |
| `Return(None)` | Just `Jump(after_block)` — no value to forward |

**Multiple returns:** The callee may have multiple blocks ending in `Return` (e.g., if branches). Each one gets the same treatment — all jump to `after_block`, and each emits the appropriate `Copy` to `call_dst` before jumping.

**Source:** Appel §15.2 (return value forwarding), LLVM `InlineFunction.cpp` return handling.

---

## 6. Temp Remapping — Detailed Rules

The temp remapping is applied during the clone phase to every instruction and terminator in the callee:

| Location | What to Remap |
|---|---|
| `Instruction.dst` | Add `temp_offset` |
| `Value::Temp(id, ty)` in `Op::Binary { lhs, rhs }` | Add `temp_offset`, BUT: if `id` is a param temp, replace entirely with argument value |
| `Value::Temp(id, ty)` in `Op::Unary { operand }` | Same as above |
| `Value::Temp(id, ty)` in `Op::Copy(val)` | Same as above |
| `Value::Temp(id, ty)` in `Op::Call { args }` | Same as above |
| `Value::Temp(id, ty)` in `Op::MethodCall { receiver, args }` | Same as above |
| `Value::Temp(id, ty)` in `Op::Field { receiver }` | Same as above |
| `Value::Temp(id, ty)` in `Op::MakeComposite { args }` | Same as above |
| `Terminator::Branch { cond }` | Shift `cond` TempId |
| `Terminator::Return(Some(Value::Temp(id)))` | Shift `id` TempId (later replaced by the return conversion step) |
| `Terminator::Jump(target)` | Remap `target` via `block_map` |
| `Terminator::Branch { then_block, else_block }` | Remap both via `block_map` |

**Order of operations per block:**
1. Clone block
2. Apply param substitution (replace param temps with arg values)
3. Apply temp offset to remaining temps
4. Apply block ID remapping to terminators

---

## 7. Edge Cases & Safety Checks

### 7.1 Recursion Detection

```rust
// Self-recursion
if callee == caller { skip; }

// Mutual recursion
if call_graph.calls[&callee].contains(&caller) { skip; }

// General cycle (detected by topological_sort returning Err)
match call_graph.topological_sort() {
    Err(cycle) => {
        // Don't inline any proc in the cycle
        // But DO still inline cycle procs into non-cycle callers
    }
    Ok(_) => {}
}
```

**Source:** Dragon Book §12.3.2 (recursive inlining prevention), Appel §15.3.

### 7.2 Op::Call vs Op::MethodCall

Both are side-effecting operations. For the MVP:
- **Don't inline a callee that contains `Op::Call`** — the inlined code would contain procedure calls that themselves could be inlined, leading to code size explosion. The outer IP loop handles multi-level inlining.
- **Don't inline a callee that contains `Op::MethodCall`** — these represent EXRAIL runtime operations with real side effects on the DCC-EX hardware. Inlining them across procedure boundaries is safe for EXRAIL codegen but meaningless for optimization (they cannot be folded or eliminated).

### 7.3 Startup Block

The `startup: Option<Cfg>` in `MirProgram` is treated as a caller during `inline_procs`. Calls within the startup block can be inlined into the startup CFG.

### 7.4 Callee Has No Return Value

When `callee.ret_ty` is `None` (void return), all return terminators are `Return(None)`. The conversion is straightforward: replace each `Return(None)` with `Jump(after_block)`. The `call_dst` temp declared by the `Op::Call` instruction may be unused — DCE will clean it up.

### 7.5 Callee Has Multi-Block CFG

The algorithm naturally handles multi-block callee CFGs:
- Every block is cloned and remapped
- Internal `Jump`/`Branch` terminators are remapped via `block_map`
- Every `Return` is converted to `Jump(after_block)`

### 7.6 TempId Collision Avoidance

The `temp_offset` approach guarantees no collisions:
- Caller temps: `0..N-1`
- Callee temps shifted: `N..N+M-1` (where M = callee temp count)
- This works because both are densely allocated from 0

**Alternative (more precise):** Allocate fresh TempIds one by one instead of bulk-shifting. This is what LLVM does via `ValueMapper`. The bulk-shift is simpler and sufficient for Rail.

---

## 8. Integration with `optimize_program`

The inliner should be added as a phase within the existing `optimize_program` fixpoint loop in `passes/mod.rs`:

```
Phase sequence per iteration:
  1. Intra-procedural passes (fold, propagate, DCE)
  2. Build CallGraph
  3. IP constant folding (existing)
  4. Inline constant calls (existing)
  5. FULL PROCEDURE INLINING ← NEW
  6. Branch elimination (existing)
  7. Jump chain collapsing (existing)
  8. Re-run intra-procedural passes
  9. Program DCE (existing)
```

The inliner returns `bool` (did anything change). It operates on the entire `MirProgram`, including the startup block.

```rust
/// Inline all eligible procedure calls.
/// Returns true if any call was inlined.
pub fn inline_procs(mir: &mut MirProgram<'_>) -> bool;
```

---

## 9. Extension: Cost Model (Future Work)

For a production-quality inliner, replace the simple leaf-only heuristic with a cost model:

| Factor | Weight | Notes |
|--------|--------|-------|
| Instruction count | +1 per instr | Total cloned instructions |
| `Op::Call` in callee | +50 per call | Code size increases further |
| `Op::MethodCall` in callee | +20 per call | EXRAIL runtime op |
| Constant argument | -5 per arg | Simplifies after inlining |
| Unused result | -10 | Call dst is dead |
| Inline threshold | Configurable | Default: ~25 units |

Threshold comparison: LLVM's `DefaultInlineThreshold` is 225 (but in a much more complex IR). For Rail, a threshold of 15-30 instructions is reasonable for MVP.

---

## 10. Reference List

### Textbooks
- **Dragon Book (Aho, Lam, Sethi, Ullman) §12.3** — Inlining, call graph analysis, safety conditions
- **Appel (Modern Compiler Implementation in ML/Java/C) §15** — Procedure inlining, parameter substitution, inline cost model
- **Muchnick (Advanced Compiler Design and Implementation) §18.3** — Inline substitution algorithm, block cloning, temp renaming

### LLVM Source & Docs
- **LLVM `InlineFunction.cpp`** — `lib/Transforms/Utils/InlineFunction.cpp`. Core implementation: block cloning via `CloneFunctionInto`, value mapping via `ValueMapper`, return value handling.
  URL: https://llvm.org/doxygen/InlineFunction_8cpp_source.html
- **LLVM `Inliner.cpp`** — `lib/Transforms/IPO/Inliner.cpp`. SCC-based bottom-up inlining, cost model, call graph updates.
  URL: https://llvm.org/doxygen/Inliner_8cpp_source.html
- **LLVM `InlineCost.cpp`** — `lib/Analysis/InlineCost.cpp`. Profitability heuristics.
- **LLVM `Cloning.h`** — `CloneFunctionInto` and `ValueMapper` for remapping values during cloning.
- **LLVM Passes documentation** — `-inline` and `-always-inline` pass descriptions.
  URL: https://llvm.org/docs/Passes.html#inline-function-integration-inlining

### Rail Codebase References
- **`rail-core/src/optimizer/mir.rs`** — `MirProgram`, `Cfg`, `BasicBlock`, `Instruction`, `Op`, `Value`, `TempId`, `BlockId`, `Terminator` definitions
- **`rail-core/src/optimizer/passes/ip.rs`** — Existing `fold_constants_ip` and `inline_const_calls` passes
- **`rail-core/src/optimizer/passes/mod.rs`** — `CallGraph`, `optimize_program` loop, `MAX_ITERATIONS`
- **`rail-core/src/optimizer/passes/dce.rs`** — Program-level DCE (reference for `MirProgram` traversal)
- **`rail-core/src/optimizer/passes/cfg.rs`** — `collapse_jump_chains` (block merging pattern reference)
