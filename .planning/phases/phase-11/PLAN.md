# Plan: Phase 11 — Full Compile-Time Resolution (inlining + all-constant verification)

## Overview

Rail targets DCC-EX EXRAIL, which has no runtime call/return mechanism. Every
instruction operand must be a compile-time constant, and every `Op::Call` and
`Value::Temp` must be resolved before codegen. This phase extends the optimizer
to inline all procedure calls and verify that all values are compile-time constant.

## D-01

Extend `fold_constants_ip` to scan ALL blocks in the CFG, not just the entry block's
terminator. Any block terminating with `Return(Some(Value::Const(lit)))` marks the
proc as constant; if multiple return blocks disagree, the proc is non-constant.
(Approach A — localized to ip.rs, no changes to fold.rs or other intra-procedural passes.)

## Steps

### Wave 1 (parallel)

#### Step 0 — Research inlining algorithms
**Files:** research notes
**Research sources:** Dragon Book §12.3 (inline heuristics, cost model), LLVM `InlinerPass`
documentation (cost model, `InlineFunction`), Appel §15 (tail calls, argument mapping),
Muchnick §18 (CFG merging, SSA renaming).
**Output:** Understanding of:
- How to copy callee CFG blocks into caller
- How to remap `TempId`s (offset namespace or slotmap key ranges)
- How to replace procedure parameters with call argument values
- How to convert `Return` into `Copy` at the call site
- What safety checks to apply (side effects, recursion)

#### Step 1 — Extend fold_constants_ip to multi-block
**Files:** `rail-core/src/optimizer/passes/ip.rs`
**Task:** Replace the entry-block-only check with iteration over ALL blocks in the CFG:
```rust
pub fn fold_constants_ip(mir: &MirProgram<'_>, topo_order: &[ProcId]) -> HashMap<ProcId, Option<Literal>> {
    let mut const_results: HashMap<ProcId, Option<Literal>> = HashMap::new();
    for proc_id in topo_order {
        let Some(cfg) = mir.procs.get(proc_id) else { continue; };
        // Scan ALL blocks (not just entry) for Return(Some(Const))
        let mut constant: Option<Literal> = None;
        let mut conflict = false;
        for block in cfg.blocks.values() {
            if let Terminator::Return(Some(Value::Const(lit))) = &block.terminator {
                match &constant {
                    None => constant = Some(lit.clone()),
                    Some(existing) if existing != lit => { conflict = true; break; },
                    _ => {},
                }
            }
        }
        const_results.insert(*proc_id, if conflict { None } else { constant });
    }
    const_results
}
```
**Verify:** `cargo build -p rail-core && cargo test -p rail-core`
**D-XX trace:** D-01

### Wave 2 (sequential, after Wave 1)

#### Step 2 — Research proc body inlining in CFG IR
**Files:** research notes
**Research sources:** LLVM `InlineFunction` source (how it copies blocks, remaps values),
Dragon Book §12.3.3 (inline substitution), Appel §15.2 (converting calls to jumps).
**Output:** Detailed algorithm for:
1. Creating a new `BlockId` range for callee blocks
2. Mapping callee `TempId`s to fresh caller temp IDs
3. Replacing `Param` values with `Copy(Const(arg))` at the top of each inlined block
4. Replacing `Return(Some(Value::Temp(n)))` → `Copy(Value::Temp(remapped_n))` at the call site, removing the call instruction
5. Replacing `Return(None)` → remove the call instruction only
6. Handling callees with side effects (`Op::Call`, `Op::MethodCall`) — do NOT inline (would lose semantics)

#### Step 3 — Implement proc body inlining
**Files:** `rail-core/src/optimizer/passes/ip.rs` (new `inline_procs` function),
`rail-core/src/optimizer/passes/mod.rs` (wire into pipeline)
**Task:** Implement the inline algorithm from Step 2:
```rust
pub fn inline_procs(mir: &mut MirProgram<'_>) -> bool {
    let mut changed = false;
    // Collect all call sites (callee -> list of (caller_id, block_id, instr_idx))
    // Process leaf-first (topological order)
    // For each call site where callee has no side effects:
    //   1. Copy callee blocks, remap TempIds
    //   2. Replace params with Copy(arg) instructions
    //   3. Replace Return(Some(Temp(n))) with Copy(Temp(remapped_n)) at call site
    //   4. Replace Return(None) with no-op (just remove the call)
    //   5. Remove the call instruction
    //   6. changed = true
    changed
}
```
**Verify:** `cargo build -p rail-core && cargo test -p rail-core`

### Wave 3 (parallel, after Wave 2)

#### Step 4 — Wire inlining into optimize_program fixpoint
**Files:** `rail-core/src/optimizer/passes/mod.rs`
**Task:** Add `ip::inline_procs` to the `optimize_program` fixpoint loop. The order:
```
Phase 1: Intra-procedural passes on all procs (fold, propagate)
Loop:
  Phase 2: Build call graph → topological sort
  Phase 3: fold_constants_ip (now multi-block)
  Phase 4: inline_const_calls (constant replacement)
  Phase 5: inline_procs (general inlining)
  Phase 6: Intra-procedural passes (fold, propagate, DCE)
  Phase 7: CFG simplification (dead branches, jump chains)
Until no change or 100 iterations
```
**Verify:** `cargo build -p rail-core && cargo test -p rail-core`

#### Step 5 — Research completeness verification
**Files:** research notes
**Research sources:** LLVM `VerifierPass` design (what constitutes a valid final IR),
existing `MirVerify` pass in `rail-core/src/optimizer/mir.rs`.
**Output:** Specification for a post-optimization verifier that checks:
- No `Value::Temp` remains in any instruction operand (all must be `Value::Const`)
- No `Op::Call` remains (all calls must be inlined or const-replaced)
- No `Op::MethodCall` remains
- No `Op::Field` remains
- Only allowed ops: `Copy(Const)`, `MakeComposite` (with all-const args), `Binary`/`Unary` (with all-const operands)
- Exception: `Op::Call`/`Op::MethodCall` with side effects are allowed if they represent actual EXRAIL runtime operations (not procedure calls)

### Wave 4 (after Wave 3)

#### Step 6 — Implement post-optimization verifier
**Files:** `rail-core/src/optimizer/passes/mod.rs` or new `rail-core/src/optimizer/passes/verify.rs`
**Task:** Implement the verifier from Step 5. Wire into `optimize_program` as the final
step (after the fixpoint loop converges):
```rust
pub fn verify_all_constant(cfg: &Cfg<'_>) -> Result<(), Vec<String>> {
    let mut errors = Vec::new();
    for (block_id, block) in &cfg.blocks {
        for instr in &block.instructions {
            // Check every value operand: must be Const
            // Check every op: must not be Call/MethodCall/Field
            // (unless the call represents a runtime EXRAIL operation)
            // If not, push error with block_id, instr_idx, details
        }
    }
    if errors.is_empty() { Ok(()) } else { Err(errors) }
}
```
**Verify:** `cargo build -p rail-core && cargo test -p rail-core`

#### Step 7 — Tests
**Files:** `rail-core/src/optimizer/passes/ip.rs` tests, `rail-core/src/optimizer/passes/mod.rs` tests
**Test cases:**
- `test_fold_constants_ip_multi_block_constant`: 2-block proc where block2 returns const → `Some(lit)`
- `test_fold_constants_ip_multi_block_non_constant`: 2-block proc with no Return(Const) → `None`
- `test_fold_constants_ip_conflicting_returns`: 2 return blocks with diff consts → `None`
- `test_inline_proc_single_block`: Call to single-block callee → inlined correctly
- `test_inline_proc_multi_block`: Call to multi-block callee → all blocks inlined, temps remapped
- `test_inline_proc_return_value`: Callee returns Temp(n) → replaced with Copy(Temp(remapped_n))
- `test_inline_proc_no_return`: Callee returns None → call instruction removed
- `test_inline_proc_side_effect`: Callee with Call/MethodCall → NOT inlined (preserved)
- `test_inline_proc_chain`: A calls B calls C → chain fully inlined after fixpoint
- `test_verify_all_constant_passes`: Fully-resolved program → pass
- `test_verify_all_constant_fails_on_temp`: Program with remaining Temp → error
- `test_verify_all_constant_fails_on_call`: Program with remaining Call → error
- `test_optimize_program_full_resolution`: End-to-end: MIR with calls → optimized output has zero temps/calls

**Verify:** `cargo build -p rail-core && cargo test -p rail-core && cargo clippy -p rail-core -- -D warnings`

## Verification (after each step)
```bash
cargo build -p rail-core && cargo test -p rail-core && cargo clippy -p rail-core -- -D warnings
```

## Rollback
If any step fails:
1. `git checkout -- rail-core/src/optimizer/passes/ip.rs` for Step 1/3 issues
2. `git checkout -- rail-core/src/optimizer/passes/mod.rs` for Step 4 issues
3. Revert only the failed step, re-verify, and retry with smaller changes
