//! Optimization passes for MIR.
//!
//! Contains intra-procedural and inter-procedural optimization passes,
//! CFG simplification, and dead code elimination.

pub mod cfg;
pub mod dce;
pub mod fold;
pub mod ip;

pub use dce::*;
pub use fold::*;

use crate::optimizer::mir::{Cfg, MirProgram, Op};
use crate::semantic::ir::ProcId;
use std::collections::{HashMap, HashSet, VecDeque};

/// A call graph for inter-procedural analysis.
#[derive(Debug)]
pub struct CallGraph {
    /// Map from proc id to set of callee ids.
    pub calls: HashMap<ProcId, HashSet<ProcId>>,
    /// Map from proc id to set of caller ids.
    pub called_by: HashMap<ProcId, HashSet<ProcId>>,
}

impl CallGraph {
    /// Build a call graph from a MIR program.
    ///
    /// # Panics
    /// Panics if a caller is missing from the calls map (should not
    /// happen since all procs are initialized upfront).
    #[must_use]
    pub fn build(mir: &MirProgram<'_>) -> Self {
        let mut calls: HashMap<ProcId, HashSet<ProcId>> = HashMap::new();
        let mut called_by: HashMap<ProcId, HashSet<ProcId>> = HashMap::new();

        // Initialize all procs in the maps (even if they call nothing)
        for id in mir.procs.keys() {
            calls.entry(*id).or_default();
            called_by.entry(*id).or_default();
        }

        // Scan each proc's blocks for Call ops
        for (caller_id, cfg) in &mir.procs {
            for block in cfg.blocks.values() {
                for instr in &block.instructions {
                    if let Op::Call { callee, .. } = &instr.op {
                        calls.get_mut(caller_id).unwrap().insert(*callee);
                        called_by.entry(*callee).or_default().insert(*caller_id);
                    }
                }
            }
        }

        CallGraph { calls, called_by }
    }

    /// Topological sort using Kahn's algorithm.
    /// Returns `Ok(order)` with leaves first, or `Err(cycle)` with cycle-forming procs.
    ///
    /// # Errors
    /// Returns `Err(cycle)` containing the procs that form a cycle if the
    /// call graph is not a DAG.
    pub fn topological_sort(&self) -> Result<Vec<ProcId>, Vec<ProcId>> {
        let mut in_degree: HashMap<ProcId, usize> = HashMap::new();
        for id in self.calls.keys() {
            in_degree.entry(*id).or_insert(0);
        }
        for callees in self.calls.values() {
            for callee in callees {
                *in_degree.entry(*callee).or_insert(0) += 1;
            }
        }

        let mut queue: VecDeque<ProcId> = VecDeque::new();
        for (id, degree) in &in_degree {
            if *degree == 0 {
                queue.push_back(*id);
            }
        }

        let mut order = Vec::new();
        while let Some(id) = queue.pop_front() {
            order.push(id);
            if let Some(callees) = self.calls.get(&id) {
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
            let cycle: Vec<ProcId> = in_degree
                .iter()
                .filter(|(_, degree)| **degree > 0)
                .map(|(id, _)| *id)
                .collect();
            Err(cycle)
        }
    }

    /// Find all procs reachable from an entry point via BFS.
    #[must_use]
    pub fn reachable_from(&self, entry: ProcId) -> HashSet<ProcId> {
        let mut visited = HashSet::new();
        let mut queue = VecDeque::new();
        queue.push_back(entry);
        while let Some(id) = queue.pop_front() {
            if visited.insert(id)
                && let Some(callees) = self.calls.get(&id)
            {
                for callee in callees {
                    queue.push_back(*callee);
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
    RecursionLimit(Vec<ProcId>),
}

impl std::fmt::Display for OptimizeError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            OptimizeError::RecursionLimit(procs) => {
                write!(
                    f,
                    "recursion limit reached — cycle involving {} procs",
                    procs.len()
                )
            }
        }
    }
}

impl std::error::Error for OptimizeError {}

/// Run all optimization passes on a single CFG to fixpoint.
pub fn optimize(cfg: &mut Cfg<'_>) {
    let mut iterations = 0;
    loop {
        let mut changed = false;
        changed |= fold::fold_constants(cfg);
        changed |= fold::propagate_constants(cfg);
        changed |= fold::fold_make_composite(cfg);
        changed |= dce::dce(cfg);
        if !changed {
            break;
        }
        iterations += 1;
        if iterations > 100 {
            break;
        }
    }
}

/// Run all optimization passes on an entire MIR program.
/// Returns a list of non-fatal errors (e.g., recursion limit warnings).
const MAX_ITERATIONS: usize = 10;

/// Run all optimization passes on an entire MIR program.
/// Returns a list of non-fatal errors (e.g., recursion limit warnings).
pub fn optimize_program(mir: &mut MirProgram<'_>) -> Vec<OptimizeError> {
    let mut errors = Vec::new();
    let mut iteration = 0;

    // Phase 1: Intra-procedural passes on all procs
    for cfg in mir.procs.values_mut() {
        optimize(cfg);
    }
    if let Some(ref mut cfg) = mir.startup {
        optimize(cfg);
    }

    loop {
        if iteration >= MAX_ITERATIONS {
            break;
        }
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

        if !changed {
            break;
        }
        iteration += 1;
    }

    errors
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ast::{BinaryOp, Literal};
    use crate::optimizer::mir::{
        BasicBlock, BlockId, Cfg, Instruction, MirProgram, Op, TempId, Terminator, Value,
    };
    use slotmap::SlotMap;
    use std::collections::{HashMap, HashSet};

    /// Create a single-block CFG.
    fn make_cfg(
        instructions: Vec<Instruction<'static>>,
        terminator: Terminator<'static>,
    ) -> Cfg<'static> {
        let mut blocks: SlotMap<BlockId, BasicBlock<'static>> = SlotMap::with_key();
        let entry = blocks.insert(BasicBlock {
            instructions,
            terminator,
        });
        Cfg {
            entry_block: entry,
            blocks,
            ret_ty: None,
        }
    }

    /// Helper: create a fresh SlotMap for generating test ProcIds.
    fn make_ids() -> slotmap::SlotMap<ProcId, ()> {
        slotmap::SlotMap::with_key()
    }

    // ── CallGraph ────────────────────────────────────────────────

    #[test]
    fn test_call_graph_build() {
        let mut ids = make_ids();
        let main_id = ids.insert(());
        let helper_id = ids.insert(());
        let standalone_id = ids.insert(());

        let mut mir = MirProgram {
            procs: HashMap::new(),
            proc_names: HashMap::new(),
            startup: None,
        };

        // main calls helper
        let main_cfg = make_cfg(
            vec![Instruction {
                dst: TempId(0),
                op: Op::Call {
                    callee: helper_id,
                    args: vec![],
                },
            }],
            Terminator::Return(None),
        );
        let helper_cfg = make_cfg(vec![], Terminator::Return(None));
        let standalone_cfg = make_cfg(vec![], Terminator::Return(None));

        mir.procs.insert(main_id, main_cfg);
        mir.procs.insert(helper_id, helper_cfg);
        mir.procs.insert(standalone_id, standalone_cfg);

        let cg = CallGraph::build(&mir);

        assert!(cg.calls.contains_key(&main_id));
        assert!(cg.calls.contains_key(&helper_id));
        assert!(cg.calls.contains_key(&standalone_id));

        // main calls helper
        assert!(
            cg.calls
                .get(&main_id)
                .unwrap()
                .contains(&helper_id)
        );
        // helper calls nothing
        assert!(
            cg.calls
                .get(&helper_id)
                .unwrap()
                .is_empty()
        );
        // standalone calls nothing
        assert!(
            cg.calls
                .get(&standalone_id)
                .unwrap()
                .is_empty()
        );

        // helper is called by main
        assert!(
            cg.called_by
                .get(&helper_id)
                .unwrap()
                .contains(&main_id)
        );
        // main is not called by anyone
        assert!(
            cg.called_by
                .get(&main_id)
                .unwrap()
                .is_empty()
        );
    }

    #[test]
    fn test_call_graph_build_empty() {
        let mir = MirProgram {
            procs: HashMap::new(),
            proc_names: HashMap::new(),
            startup: None,
        };
        let cg = CallGraph::build(&mir);
        assert!(cg.calls.is_empty());
        assert!(cg.called_by.is_empty());
    }

    #[test]
    fn test_call_graph_build_no_calls() {
        let mut ids = make_ids();
        let a_id = ids.insert(());
        let b_id = ids.insert(());
        let mut mir = MirProgram {
            procs: HashMap::new(),
            proc_names: HashMap::new(),
            startup: None,
        };
        mir.procs.insert(
            a_id,
            make_cfg(vec![], Terminator::Return(None)),
        );
        mir.procs.insert(
            b_id,
            make_cfg(vec![], Terminator::Return(None)),
        );

        let cg = CallGraph::build(&mir);
        assert_eq!(cg.calls.len(), 2);
        assert!(
            cg.calls
                .get(&a_id)
                .unwrap()
                .is_empty()
        );
        assert!(
            cg.calls
                .get(&b_id)
                .unwrap()
                .is_empty()
        );
    }

    #[test]
    fn test_call_graph_transitive_call() {
        let mut ids = make_ids();
        let a_id = ids.insert(());
        let b_id = ids.insert(());
        let c_id = ids.insert(());

        let mut mir = MirProgram {
            procs: HashMap::new(),
            proc_names: HashMap::new(),
            startup: None,
        };

        // a -> b -> c
        let a_cfg = make_cfg(
            vec![Instruction {
                dst: TempId(0),
                op: Op::Call {
                    callee: b_id,
                    args: vec![],
                },
            }],
            Terminator::Return(None),
        );
        let b_cfg = make_cfg(
            vec![Instruction {
                dst: TempId(0),
                op: Op::Call {
                    callee: c_id,
                    args: vec![],
                },
            }],
            Terminator::Return(None),
        );
        let c_cfg = make_cfg(vec![], Terminator::Return(None));

        mir.procs.insert(a_id, a_cfg);
        mir.procs.insert(b_id, b_cfg);
        mir.procs.insert(c_id, c_cfg);

        let cg = CallGraph::build(&mir);

        assert!(
            cg.calls
                .get(&a_id)
                .unwrap()
                .contains(&b_id)
        );
        assert!(
            cg.calls
                .get(&b_id)
                .unwrap()
                .contains(&c_id)
        );
        assert!(
            cg.calls
                .get(&c_id)
                .unwrap()
                .is_empty()
        );
    }

    // ── Topological sort ─────────────────────────────────────────

    #[test]
    fn test_topological_sort_linear() {
        let mut ids = make_ids();
        let a = ids.insert(());
        let b = ids.insert(());
        let c = ids.insert(());

        // a calls b, b calls c — Kahn's gives a, b, c (roots first)
        let mut calls: HashMap<ProcId, HashSet<ProcId>> = HashMap::new();
        let mut called_by: HashMap<ProcId, HashSet<ProcId>> = HashMap::new();

        calls.insert(a, [b].into_iter().collect());
        calls.insert(b, [c].into_iter().collect());
        calls.insert(c, HashSet::new());
        called_by.insert(a, HashSet::new());
        called_by.insert(b, [a].into_iter().collect());
        called_by.insert(c, [b].into_iter().collect());

        let cg = CallGraph { calls, called_by };

        match cg.topological_sort() {
            Ok(order) => {
                // a must come before b, b must come before c
                let pos_a = order.iter().position(|x| *x == a).unwrap();
                let pos_b = order.iter().position(|x| *x == b).unwrap();
                let pos_c = order.iter().position(|x| *x == c).unwrap();
                assert!(pos_a < pos_b, "a should be before b");
                assert!(pos_b < pos_c, "b should be before c");
            }
            Err(cycle) => panic!("unexpected cycle: {cycle:?}"),
        }
    }

    #[test]
    fn test_topological_sort_single_node() {
        let mut ids = make_ids();
        let a = ids.insert(());

        let mut calls: HashMap<ProcId, HashSet<ProcId>> = HashMap::new();
        let mut called_by: HashMap<ProcId, HashSet<ProcId>> = HashMap::new();
        calls.insert(a, HashSet::new());
        called_by.insert(a, HashSet::new());
        let cg = CallGraph { calls, called_by };

        match cg.topological_sort() {
            Ok(order) => {
                assert_eq!(order, vec![a]);
            }
            Err(cycle) => panic!("unexpected cycle: {cycle:?}"),
        }
    }

    #[test]
    fn test_topological_sort_disconnected() {
        let mut ids = make_ids();
        let a = ids.insert(());
        let b = ids.insert(());

        let mut calls: HashMap<ProcId, HashSet<ProcId>> = HashMap::new();
        let mut called_by: HashMap<ProcId, HashSet<ProcId>> = HashMap::new();
        calls.insert(a, HashSet::new());
        calls.insert(b, HashSet::new());
        called_by.insert(a, HashSet::new());
        called_by.insert(b, HashSet::new());
        let cg = CallGraph { calls, called_by };

        match cg.topological_sort() {
            Ok(order) => {
                assert_eq!(order.len(), 2);
                assert!(order.contains(&a));
                assert!(order.contains(&b));
            }
            Err(cycle) => panic!("unexpected cycle: {cycle:?}"),
        }
    }

    #[test]
    fn test_topological_sort_detects_cycle() {
        let mut ids = make_ids();
        let a = ids.insert(());
        let b = ids.insert(());

        // a calls b, b calls a — direct cycle
        let mut calls: HashMap<ProcId, HashSet<ProcId>> = HashMap::new();
        let mut called_by: HashMap<ProcId, HashSet<ProcId>> = HashMap::new();
        calls.insert(a, [b].into_iter().collect());
        calls.insert(b, [a].into_iter().collect());
        called_by.insert(a, [b].into_iter().collect());
        called_by.insert(b, [a].into_iter().collect());
        let cg = CallGraph { calls, called_by };

        match cg.topological_sort() {
            Ok(_) => panic!("expected cycle to be detected"),
            Err(cycle) => {
                assert!(!cycle.is_empty(), "cycle should contain procs");
            }
        }
    }

    #[test]
    fn test_topological_sort_self_cycle() {
        let mut ids = make_ids();
        let a = ids.insert(());

        // a calls a — self-loop cycle
        let mut calls: HashMap<ProcId, HashSet<ProcId>> = HashMap::new();
        let mut called_by: HashMap<ProcId, HashSet<ProcId>> = HashMap::new();
        calls.insert(a, [a].into_iter().collect());
        called_by.insert(a, [a].into_iter().collect());
        let cg = CallGraph { calls, called_by };

        match cg.topological_sort() {
            Ok(_) => panic!("expected self-cycle to be detected"),
            Err(cycle) => {
                assert!(cycle.contains(&a));
            }
        }
    }

    // ── Reachability ─────────────────────────────────────────────

    #[test]
    fn test_reachable_from_entry() {
        let mut ids = make_ids();
        let main = ids.insert(());
        let a = ids.insert(());
        let b = ids.insert(());
        let c = ids.insert(());
        let d = ids.insert(()); // unreachable from main

        let mut calls: HashMap<ProcId, HashSet<ProcId>> = HashMap::new();
        let mut called_by: HashMap<ProcId, HashSet<ProcId>> = HashMap::new();

        calls.insert(main, [a, b].into_iter().collect());
        calls.insert(a, [c].into_iter().collect());
        calls.insert(b, HashSet::new());
        calls.insert(c, HashSet::new());
        calls.insert(d, HashSet::new());

        called_by.insert(main, HashSet::new());
        called_by.insert(a, [main].into_iter().collect());
        called_by.insert(b, [main].into_iter().collect());
        called_by.insert(c, [a].into_iter().collect());
        called_by.insert(d, HashSet::new());

        let cg = CallGraph { calls, called_by };
        let reachable = cg.reachable_from(main);

        assert!(reachable.contains(&main), "entry itself must be reachable");
        assert!(reachable.contains(&a));
        assert!(reachable.contains(&b));
        assert!(reachable.contains(&c));
        assert!(!reachable.contains(&d));
    }

    #[test]
    fn test_reachable_from_isolated() {
        let mut ids = make_ids();
        let a = ids.insert(());

        let mut calls: HashMap<ProcId, HashSet<ProcId>> = HashMap::new();
        let mut called_by: HashMap<ProcId, HashSet<ProcId>> = HashMap::new();
        calls.insert(a, HashSet::new());
        called_by.insert(a, HashSet::new());
        let cg = CallGraph { calls, called_by };

        let reachable = cg.reachable_from(a);
        assert_eq!(reachable.len(), 1);
        assert!(reachable.contains(&a));
    }

    #[test]
    fn test_reachable_from_transitive() {
        let mut ids = make_ids();
        let a = ids.insert(());
        let b = ids.insert(());
        let c = ids.insert(());

        let mut calls: HashMap<ProcId, HashSet<ProcId>> = HashMap::new();
        let mut called_by: HashMap<ProcId, HashSet<ProcId>> = HashMap::new();

        calls.insert(a, [b].into_iter().collect());
        calls.insert(b, [c].into_iter().collect());
        calls.insert(c, HashSet::new());

        called_by.insert(a, HashSet::new());
        called_by.insert(b, [a].into_iter().collect());
        called_by.insert(c, [b].into_iter().collect());

        let cg = CallGraph { calls, called_by };
        let reachable = cg.reachable_from(a);
        assert_eq!(reachable.len(), 3);
        assert!(reachable.contains(&c)); // transitively reachable
    }

    // ── optimize() fixpoint ──────────────────────────────────────

    #[test]
    fn test_optimize_folds_and_dce() {
        // Create a cfg with 1+2 (foldable) followed by an unused temp
        let mut blocks: SlotMap<BlockId, BasicBlock<'static>> = SlotMap::with_key();
        let entry = blocks.insert(BasicBlock {
            instructions: vec![
                Instruction {
                    dst: TempId(0),
                    op: Op::Binary {
                        op: BinaryOp::Add,
                        lhs: Value::Const(Literal::Int(1)),
                        rhs: Value::Const(Literal::Int(2)),
                    },
                },
                Instruction {
                    dst: TempId(1),
                    op: Op::Copy(Value::Const(Literal::Int(99))),
                },
            ],
            terminator: Terminator::Return(None),
        });
        let mut cfg = Cfg {
            entry_block: entry,
            blocks,
            ret_ty: None,
        };

        // optimize runs to fixpoint
        super::optimize(&mut cfg);

        // After folding: Binary(Add, 1, 2) -> Copy(Const(3))
        // After DCE: TempId(0) definition (now Copy(Const(3))) is used (last instr)
        // But TempId(0) is the first instruction... let's check.
        // After fold: instr 0 is Copy(Const(3)), instr 1 is Copy(Const(99))
        // After DCE: TempId(0) (instr 0) is the first instruction, not the last.
        // TempId(1) (instr 1) is the last, so its dst is used. TempId(0) is unused.
        // So DCE removes instr 0, leaving only instr 1.
        let block = &cfg.blocks[cfg.entry_block];
        assert_eq!(
            block.instructions.len(),
            1,
            "expected DCE to remove unused folded result"
        );
    }

    #[test]
    fn test_optimize_no_change() {
        let mut cfg = make_cfg(vec![], Terminator::Return(None));
        super::optimize(&mut cfg);
        let block = &cfg.blocks[cfg.entry_block];
        assert_eq!(block.instructions.len(), 0);
    }

    #[test]
    fn test_optimize_multi_block() {
        let mut blocks: SlotMap<BlockId, BasicBlock<'static>> = SlotMap::with_key();
        let b1 = blocks.insert(BasicBlock {
            instructions: vec![Instruction {
                dst: TempId(0),
                op: Op::Binary {
                    op: BinaryOp::Add,
                    lhs: Value::Const(Literal::Int(10)),
                    rhs: Value::Const(Literal::Int(20)),
                },
            }],
            terminator: Terminator::Return(None),
        });
        let b2 = blocks.insert(BasicBlock {
            instructions: vec![Instruction {
                dst: TempId(0),
                op: Op::Binary {
                    op: BinaryOp::Sub,
                    lhs: Value::Const(Literal::Int(100)),
                    rhs: Value::Const(Literal::Int(50)),
                },
            }],
            terminator: Terminator::Return(None),
        });
        let mut cfg = Cfg {
            entry_block: b1,
            blocks,
            ret_ty: None,
        };

        super::optimize(&mut cfg);

        // Both blocks should have their Binary ops folded
        assert!(matches!(
            &cfg.blocks[b1].instructions[0].op,
            Op::Copy(Value::Const(Literal::Int(30)))
        ));
        assert!(matches!(
            &cfg.blocks[b2].instructions[0].op,
            Op::Copy(Value::Const(Literal::Int(50)))
        ));
    }

    // ── optimize_program ─────────────────────────────────────────

    #[test]
    fn test_optimize_program_folds_multi_proc() {
        let mut ids = make_ids();
        let main_id = ids.insert(());

        let mut mir = MirProgram {
            procs: HashMap::new(),
            proc_names: HashMap::new(),
            startup: None,
        };

        // Proc named "main" so it's not removed by program DCE
        mir.procs.insert(
            main_id,
            make_cfg(
                vec![Instruction {
                    dst: TempId(0),
                    op: Op::Binary {
                        op: BinaryOp::Add,
                        lhs: Value::Const(Literal::Int(3)),
                        rhs: Value::Const(Literal::Int(4)),
                    },
                }],
                Terminator::Return(None),
            ),
        );
        mir.proc_names.insert(main_id, crate::interner::intern("main"));

        let errors = optimize_program(&mut mir);
        assert!(errors.is_empty(), "expected no optimization errors");

        let f_cfg = mir.procs.get(&main_id).unwrap();
        let block = &f_cfg.blocks[f_cfg.entry_block];
        // The binary add should be folded to Copy(Const(7))
        assert!(matches!(
            &block.instructions[0].op,
            Op::Copy(Value::Const(Literal::Int(7)))
        ));
    }

    #[test]
    fn test_optimize_program_empty() {
        let mut mir = MirProgram {
            procs: HashMap::new(),
            proc_names: HashMap::new(),
            startup: None,
        };
        let errors = optimize_program(&mut mir);
        assert!(errors.is_empty());
    }
}
