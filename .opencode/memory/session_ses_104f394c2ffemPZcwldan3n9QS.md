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
Write the implementation plan at `/home/pontes/rail/.planning/phases/phase-6b/PLAN.md` with this content:

```markdown
# Plan: Optimization Rework — Inter-procedural Passes, Branch Elimination, CFG Simplification

## Module Structure

```
rail-core/src/optimizer/
  mod.rs          — pub mod mir; pub mod passes;
  mir.rs          — MIR types + lowering + verify + thin opt wrappers (delegate to passes)
  passes/
    mod.rs        — re-exports + CallGraph + OptimizeError + optimize_program orchestrator
    fold.rs       — fold_constants, propagate_constants, fold_make_composite + value helpers
    dce.rs        — dce (per-CFG), dce_program (program-level), collect helpers
    ip.rs         — fold_constants_ip, inline_const_calls
    cfg.rs        — eliminate_dead_branches, collapse_jump_chains
```

Existing `pub mod passes;` in optimizer/mod.rs stays — Rust auto-detects the directory.

## Implementation Steps

### Step 1 — Move existing passes from mir.rs to passes/fold.rs + passes/dce.rs

**Move to `passes/fold.rs`:**
- `fold_constants(cfg: &mut Cfg) -> bool`
- `propagate_constants(cfg: &mut Cfg) -> bool`
- `replace_value_temps`, `replace_in_value`
- `fold_make_composite(cfg: &mut Cfg) -> bool`

**Move to `passes/dce.rs`:**
- `dce(cfg: &mut Cfg) -> bool`
- `collect_op_temps`, `collect_value_temps`

**In `passes/mod.rs`:**
- `pub mod fold; pub mod dce; pub mod ip; pub mod cfg;`
- Import and re-export all pass functions for convenience

**In `mir.rs`:**
- Keep thin public wrappers: `pub fn fold_constants(cfg) { passes::fold::fold_constants(cfg) }`
- Or just have callers use `passes::fold::fold_constants` directly

### Step 2 — CallGraph + topological sort (passes/mod.rs)

**Define in `passes/mod.rs`:**
```rust
pub struct CallGraph {
    calls: HashMap<Spur, HashSet<Spur>>,
    called_by: HashMap<Spur, HashSet<Spur>>,
}

pub enum OptimizeError {
    RecursionLimit(Vec<Spur>),
}
```

Implement:
- `CallGraph::build(mir: &MirProgram) -> Self`
- `CallGraph::topological_sort(&self) -> Result<Vec<Spur>, Vec<Spur>>` — Kahn's algorithm
- `CallGraph::reachable_from(&self, entry: Spur) -> HashSet<Spur>`

### Step 3 — Inter-procedural constant folding (passes/ip.rs)

`fold_constants_ip(mir, call_graph, topo_order)` — process procs in topological order (leaves first), run intra-procedural folding, record constant results in `HashMap<Spur, Option<Literal>>`.

### Step 4 — Inlining constant calls (passes/ip.rs)

`inline_const_calls(cfg, const_results)` — replace Call instructions where callee is a known constant with `Copy(Const(result))`.

### Step 5 — Branch elimination + Jump chain collapsing (passes/cfg.rs)

- `eliminate_dead_branches(cfg)` — Branch with Const(Bool(true))→Jump(then), Const(Bool(false))→Jump(else)
- `collapse_jump_chains(cfg)` — single-predecessor Jump → merge blocks

### Step 6 — Program-level DCE (passes/dce.rs)

`dce_program(mir, call_graph)` — remove procs not reachable from entry points.

### Step 7 — Rewrite optimize_program (passes/mod.rs)

Multi-phase fixpoint: intra-procedural → build CG → topological sort → IP folding → inline → branch elim → jump collapse → intra again → program DCE.

### Step 8 — Tests (passes/mod.rs + each sub-module)

16+ tests across all modules:
- fold.rs: fold_constants, propagate_constants, fold_make_composite
- dce.rs: dce, dce_program
- ip.rs: fold_constants_ip, inline_const_calls
- cfg.rs: eliminate_dead_branches, collapse_jump_chains
- mod.rs: CallGraph, topological_sort, cycle detection, full pipeline

## Success Criteria

- [ ] passes.rs → passes/ directory with 4 sub-modules
- [ ] All 6 opt functions + 4 helpers moved to appropriate sub-module
- [ ] `cargo build -p rail-core` passes
- [ ] `cargo clippy -D warnings` passes
- [ ] `cargo test -p rail-core` passes (≥ 185 tests)
- [ ] CallGraph, topological sort, cycle detection working
- [ ] IP folding propagates leaf proc constants to callers
- [ ] Constant call inlining replaces Call with Copy(Const)
- [ ] Branch elimination: Branch(true/false) → Jump
- [ ] Jump chain collapsing merges single-predecessor blocks
- [ ] Program DCE removes unreachable procs
- [ ] optimize_program multi-phase fixpoint loops correctly
```

Write this to the exact path.

---

ASSISTANT:
The file already exists with the previous plan. I'll overwrite it with the provided content.

---

ASSISTANT:
Done. The plan at `/home/pontes/rail/.planning/phases/phase-6b/PLAN.md` has been updated with the optimization rework plan covering the module restructure, inter-procedural passes, branch elimination, and CFG simplification.
</conversation_update>
