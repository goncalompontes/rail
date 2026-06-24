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
Implement the remaining passes, CallGraph, optimize_program orchestrator, and tests in the rail compiler at /home/pontes/rail.

## 1. CallGraph + OptimizeError + orchestrator (passes/mod.rs)

Replace the content of `rail-core/src/optimizer/passes/mod.rs` completely:

```rust
//! Optimization passes for MIR.
//!
//! Contains intra-procedural and inter-procedural optimization passes,
//! CFG simplification, and dead code elimination.

pub mod cfg;
pub mod dce;
pub mod fold;
pub mod ip;

use std::collections::{HashMap, HashSet, VecDeque};
use lasso::Spur;
use crate::optimizer::mir::{Cfg, MirProgram, Op, Terminator};

/// A call graph for inter-procedural analysis.
pub struct CallGraph {
    /// Map from proc name to set of callee names.
    pub calls: HashMap<Spur, HashSet<Spur>>,
    /// Map from proc name to set of caller names.
    pub called_by: HashMap<Spur, HashSet<Spur>>,
}

impl CallGraph {
    /// Build a call graph from a MIR program.
    pub fn build(mir: &MirProgram<'_>) -> Self {
        let mut calls: HashMap<Spur, HashSet<Spur>> = HashMap::new();
        let mut called_by: HashMap<Spur, HashSet<Spur>> = HashMap::new();

        // Initialize all procs in the maps (even if they call nothing)
        for name in mir.procs.keys() {
            calls.entry(*name).or_default();
            called_by.entry(*name).or_default();
        }

        // Scan each proc's blocks for Call ops
        for (caller_name, cfg) in &mir.procs {
            for block in cfg.blocks.values() {
                for instr in &block.instructions {
                    if let Op::Call { callee, .. } = &instr.op {
                        calls.get_mut(caller_name).unwrap().insert(*callee);
                        called_by.entry(*callee).or_default().insert(*caller_name);
                    }
                }
            }
        }

        CallGraph { calls, called_by }
    }

    /// Topological sort using Kahn's algorithm.
    /// Returns `Ok(order)` with leaves first, or `Err(cycle)` with cycle-forming procs.
    pub fn topological_sort(&self) -> Result<Vec<Spur>, Vec<Spur>> {
        let mut in_degree: HashMap<Spur, usize> = HashMap::new();
        for name in self.calls.keys() {
            in_degree.entry(*name).or_insert(0);
        }
        for (_, callees) in &self.calls {
            for callee in callees {
                *in_degree.entry(*callee).or_insert(0) += 1;
            }
        }

        let mut queue: VecDeque<Spur> = VecDeque::new();
        for (name, degree) in &in_degree {
            if *degree == 0 {
                queue.push_back(*name);
            }
        }

        let mut order = Vec::new();
        while let Some(name) = queue.pop_front() {
            order.push(name);
            if let Some(callees) = self.calls.get(&name) {
                for callee in callees {
                    if let Some(degree) = in_degree.get_mut(callee) {
                        *degree -= 1;
                        if *degree == 0 {
                            queue.push_back(*callee);
                        }
                    }
                }
            }
        }

        if order.len() == self.calls.len() {
            Ok(order)
        } else {
            // Find procs still in the graph (cycles)
            let cycle: Vec<Spur> = in_degree.iter()
                .filter(|(_, degree)| **degree > 0)
                .map(|(name, _)| *name)
                .collect();
            Err(cycle)
        }
    }

    /// Find all procs reachable from an entry point via BFS.
    pub fn reachable_from(&self, entry: Spur) -> HashSet<Spur> {
        let mut visited = HashSet::new();
        let mut queue = VecDeque::new();
        queue.push_back(entry);
        while let Some(name) = queue.pop_front() {
            if visited.insert(name) {
                if let Some(callees) = self.calls.get(&name) {
                    for callee in callees {
                        queue.push_back(*callee);
                    }
                }
            }
        }
        visited
    }
}

/// Errors that can occur during optimization.
#[derive(Debug)]
pub enum OptimizeError {
    /// Recursion limit reached — procs involved in cycles.
    RecursionLimit(Vec<Spur>),
}

/// Run all optimization passes on a single CFG to fixpoint.
pub fn optimize<'tcx>(cfg: &mut Cfg<'tcx>) {
    let mut iterations = 0;
    loop {
        let mut changed = false;
        changed |= fold::fold_constants(cfg);
        changed |= fold::propagate_constants(cfg);
        changed |= fold::fold_make_composite(cfg);
        changed |= dce::dce(cfg);
        if !changed { break; }
        iterations += 1;
        if iterations > 100 { break; }
    }
}

/// Run all optimization passes on an entire MIR program.
/// Returns a list of non-fatal errors (e.g., recursion limit warnings).
pub fn optimize_program<'tcx>(mir: &mut MirProgram<'tcx>) -> Vec<OptimizeError> {
    let mut errors = Vec::new();
    let mut iteration = 0;
    const MAX_ITERATIONS: usize = 10;

    // Phase 1: Intra-procedural passes on all procs
    for cfg in mir.procs.values_mut() {
        optimize(cfg);
    }
    if let Some(ref mut cfg) = mir.startup {
        optimize(cfg);
    }

    loop {
        if iteration >= MAX_ITERATIONS { break; }
        let mut changed = false;

        // Phase 2: Build call graph
        let call_graph = CallGraph::build(mir);

        // Phase 3: Topological sort + IP constant folding
        match call_graph.topological_sort() {
            Ok(order) => {
                let const_results = ip::fold_constants_ip(mir, &order);
                // Phase 4: Inline constant calls
                for cfg in mir.procs.values_mut() {
                    changed |= ip::inline_const_calls(cfg, &const_results);
                }
                if let Some(ref mut cfg) = mir.startup {
                    changed |= ip::inline_const_calls(cfg, &const_results);
                }
            }
            Err(cycle) => {
                errors.push(OptimizeError::RecursionLimit(cycle));
            }
        }

        // Phase 5: Branch elimination
        for cfg in mir.procs.values_mut() {
            changed |= cfg::eliminate_dead_branches(cfg);
        }
        if let Some(ref mut cfg) = mir.startup {
            changed |= cfg::eliminate_dead_branches(cfg);
        }

        // Phase 6: Jump chain collapsing
        for cfg in mir.procs.values_mut() {
            changed |= cfg::collapse_jump_chains(cfg);
        }
        if let Some(ref mut cfg) = mir.startup {
            changed |= cfg::collapse_jump_chains(cfg);
        }

        // Phase 7: Re-run intra-procedural passes
        for cfg in mir.procs.values_mut() {
            changed |= fold::fold_constants(cfg);
            changed |= fold::propagate_constants(cfg);
            changed |= fold::fold_make_composite(cfg);
            changed |= dce::dce(cfg);
        }
        if let Some(ref mut cfg) = mir.startup {
            changed |= fold::fold_constants(cfg);
            changed |= fold::propagate_constants(cfg);
            changed |= fold::fold_make_composite(cfg);
            changed |= dce::dce(cfg);
        }

        // Phase 8: Program-level DCE
        let call_graph = CallGraph::build(mir);
        changed |= dce::dce_program(mir, &call_graph);

        if !changed { break; }
        iteration += 1;
    }

    errors
}
```

Also add a `pub use` at the top for convenience:
```rust
pub use fold::*;
pub use dce::*;
```

## 2. Inter-procedural passes (passes/ip.rs)

Replace the stub with:

```rust
//! Inter-procedural optimization passes.

use std::collections::HashMap;
use lasso::Spur;
use crate::ast::Literal;
use crate::optimizer::mir::{Cfg, MirProgram, Op, Value, Terminator};

/// Fold constants across procedure boundaries.
/// Processes procs in topological order (leaves first) so that leaf proc
/// constants are folded before their callers are analyzed.
/// Returns a map of proc name → constant literal result (if the proc is
/// a pure constant expression).
pub fn fold_constants_ip<'tcx>(
    mir: &MirProgram<'tcx>,
    topo_order: &[Spur],
) -> HashMap<Spur, Option<Literal>> {
    let mut const_results: HashMap<Spur, Option<Literal>> = HashMap::new();

    for proc_name in topo_order {
        // Skip procs that don't exist (shouldn't happen, but be safe)
        let cfg = match mir.procs.get(proc_name) {
            Some(cfg) => cfg,
            None => continue,
        };

        // Check if the entry block ends with Return(Some(Const(lit)))
        let entry = &cfg.blocks[cfg.entry_block];
        let const_result = match &entry.terminator {
            Terminator::Return(Some(Value::Const(lit))) => Some(lit.clone()),
            _ => None,
        };

        const_results.insert(*proc_name, const_result);
    }

    const_results
}

/// Replace Call instructions where the callee is a known constant expression
/// with a Copy(Const) of the result.
pub fn inline_const_calls<'tcx>(
    cfg: &mut Cfg<'tcx>,
    const_results: &HashMap<Spur, Option<Literal>>,
) -> bool {
    let mut changed = false;
    for block in cfg.blocks.values_mut() {
        for instr in &mut block.instructions {
            if let Op::Call { callee, .. } = &instr.op {
                if let Some(Some(result)) = const_results.get(callee) {
                    instr.op = Op::Copy(Value::Const(result.clone()));
                    changed = true;
                }
            }
        }
    }
    changed
}
```

## 3. CFG passes (passes/cfg.rs)

Replace the stub with:
