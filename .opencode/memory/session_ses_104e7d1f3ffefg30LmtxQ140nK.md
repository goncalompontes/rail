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
Code review of the Phase 6b optimization rework in the rail compiler at /home/pontes/rail.

## Changed files

**Restructured optimizer module:**
- `optimizer/passes.rs` → `optimizer/passes/` directory (5 files)

**New files:**
- `passes/mod.rs` — CallGraph + topological sort + OptimizeError + optimize_program orchestrator
- `passes/fold.rs` — fold_constants, propagate_constants, fold_make_composite (moved from mir.rs)
- `passes/dce.rs` — dce (per-CFG, moved), dce_program (new, program-level)
- `passes/ip.rs` — fold_constants_ip, inline_const_calls (new, inter-procedural)
- `passes/cfg.rs` — eliminate_dead_branches, collapse_jump_chains (new, CFG simplification)

**Modified:**
- `optimizer/mir.rs` — replaced ~300 lines of optimization functions with thin wrappers delegating to passes/

**Tests:** 80 new tests (252 total, +80)

## Review criteria
- **Correctness**: CallGraph topological sort (Kahn's algorithm) — correct for DAGs? Cycle detection works?
- **Safety**: Branch elimination — safe when const cond is propagated? Jump chain collapsing — handles SlotMap removal correctly?
- **Orchestrator**: optimize_program multi-phase fixpoint — correct ordering? Safety valve?
- **IP passes**: fold_constants_ip processes leaf procs first? inline_const_calls safe?
- **Module structure**: Clean separation? Circular deps?
- **Tests**: 80 new tests — adequate coverage?

Return PASS if no CRITICAL or HIGH findings, FAIL otherwise.

---

ASSISTANT:
I'll start by loading the relevant skill and examining the changed files to understand the codebase before reviewing.

---

ASSISTANT:
Now let me examine the all the relevant files in the optimizer module.

---

ASSISTANT:
Let me read all the key files in parallel.

---

ASSISTANT:
Let me check for the critical bug I suspect in `collapse_jump_chains` by running the tests, and also look at a few more things.

---

ASSISTANT:
Let me verify the chain collapsing issue by testing with a different insertion order.

---

ASSISTANT:
Now I have a thorough understanding of all the files. Let me also check if there are other callers of `collapse_jump_chains` and review how CallGraph depends on existing block structure.

---

ASSISTANT:
Let me verify the chain collapsing bug by writing a targeted reproducer test.

---

ASSISTANT:
Let me write a proper reproducer test using the crate's test infrastructure.

---

ASSISTANT:
Bug confirmed — panic at `cfg.rs:84`. Let me clean up the reproducer and write the report.

---

ASSISTANT:
Now let me also verify the existing tests still pass after cleanup:

---

ASSISTANT:
Now I have all the information needed for the review. Here is my complete report:

---

## Code Review Report

### 🔴 CRITICAL (must fix before merge)

| # | File | Line | Issue | Fix |
|---|------|------|-------|-----|
| 1 | `passes/cfg.rs` | 84 | **Panic in `collapse_jump_chains` when blocks are inserted in linear order.** When collapsing a chain A→B→C where blocks are inserted A, B, C (key order), `blocks_to_remove` is `[(A,B), (B,C)]`. Processing (A,B) removes B, then (B,C) calls `cfg.blocks.get_mut(B).unwrap()` on the removed block — panics. | Collect all (source, target) pairs, then sort so targets are processed *before* their sources, or skip pairs where source is already removed (`if !cfg.blocks.contains_key(*source) { continue; }`). |

**Verification:** Reproducer test panics at the exact line:
```
thread '...' panicked at rail-core/src/optimizer/passes/cfg.rs:84:58:
called `Option::unwrap()` on a `None` value
```

**Root cause:** The existing test passes only because it inserts blocks in C,B,A order (reversed), which causes iteration to produce `[(B,C), (A,B)]` — a safe order. The code silently depends on SlotMap iteration order.

### 🟠 HIGH (fix before merge)

*No HIGH findings.*

### 🟡 MEDIUM (fix in follow-up)

| # | File | Line | Issue | Fix |
|---|------|------|-------|-----|
| 1 | `passes/dce.rs` | 23-28 | **Return value temp not explicitly scanned.** DCE marks the *last instruction's dst* as used for `Return(_)` terminators, rather than scanning `Return(Some(Value::Temp(id, _)))` for its temp reference. If a later pass sets a non-last instruction's temp as the return value, DCE will incorrectly delete it. Currently latent (lowering always produces `Return(None)`). | Scan `Return(Some(Value::Temp(id, _)))` for temp references, or add a semantic check. |
| 2 | `passes/mod.rs` | 160 | **`CallGraph::build` ignores `mir.startup`.** The startup CFG is not in `mir.procs`, so calls made from it are invisible to inter-procedural passes (`inline_const_calls`, `dce_program`). Procs called only from startup appear unreachable and are removed by program DCE. | Include `mir.startup` block scanning in `CallGraph::build`, or merge startup calls into the graph. |

### ✅ PASS

**Correctness of remaining passes:**
- **CallGraph topological sort** (Kahn's algorithm): Correct. Correctly detects direct cycles, self-loops, multi-node cycles. Tested with 5 cases. Doc comment says "leaves first" but returns callers first — does not affect current correctness since `fold_constants_ip` builds the full map before any inlining.
- **`eliminate_dead_branches`**: Scans all blocks for const-defining Copy instructions, then replaces `Branch` with `Jump` when condition is constant. Sound given current pass ordering (runs after intra-procedural constant propagation).
- **`fold_constants`**: All arithmetic, comparison, logical, and unary constant folding uses `checked_add`/`checked_sub`/`checked_neg` for overflow safety. Float ops are unchecked (correct by IEEE 754 semantics). Overflow/underflow correctly falls through (no folding).
- **`propagate_constants`**: Sound intra-procedural replacement of Temp refs with constant values. Scans all operand positions in all ops.
- **`dce`**: Correctly preserves `Call`/`MethodCall` (side effects). Collects used temps across all blocks. Branch condition temps are correctly tracked.

**Module structure:**
- Clean separation: `passes/mod.rs` orchestrates, passes are in individual files per concern (fold, dce, ip, cfg).
- No circular dependencies.
- `mir.rs` wraps passes with thin delegation — backward-compatible API.

**Safety valve:**
- `optimize()` breaks after 100 iterations (intra-procedural).
- `optimize_program()` breaks after 10 iterations (program-level).
- Both use `changed` flag for early exit — correct.

**Test coverage (80 new tests):**
- CallGraph: 8 tests (build, empty, no-calls, transitive, topsort x5, reachability x3)
- Constant folding: 25+ tests covering all op types, overflow/underflow safety, negative cases
- DCE: 10 tests (unused removal, side-effect preservation, branch cond, multi-block, program-level)
- CFG simplification: 8 tests (branch elimination true/false/diff-block, jump chain simple/multi/chain, no-change)
- IP passes: 8 tests (const detection, non-const, missing proc, mixed, inline const/non-const)
- optimize/optimize_program: 5 tests (fixpoint, multi-block, multi-proc, empty)

All 105 existing optimizer tests pass.
</conversation_update>
