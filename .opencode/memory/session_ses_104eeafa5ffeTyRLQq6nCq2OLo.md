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
Add comprehensive tests for the optimization passes in the rail compiler at /home/pontes/rail.

Tests go in the `#[cfg(test)] mod tests` block at the bottom of each file in `rail-core/src/optimizer/passes/`.

## 1. Tests for fold.rs

Add to the bottom of `rail-core/src/optimizer/passes/fold.rs`:

```rust
#[cfg(test)]
mod tests {
    use super::*;
    use crate::ast::{BinaryOp, Literal, UnaryOp};
    use crate::optimizer::mir::*;
    use slotmap::SlotMap;

    fn make_cfg(entry: BlockId, blocks: SlotMap<BlockId, BasicBlock<'static>>) -> Cfg<'static> {
        Cfg { entry_block: entry, blocks }
    }

    fn make_block(instrs: Vec<Instruction<'static>>, term: Terminator) -> BasicBlock<'static> {
        BasicBlock { instructions: instrs, terminator: term }
    }

    #[test]
    fn test_fold_int_add() {
        let mut blocks: SlotMap<BlockId, BasicBlock<'static>> = SlotMap::with_key();
        let entry = blocks.insert(make_block(vec![
            Instruction { dst: TempId(0), op: Op::Binary {
                op: BinaryOp::Add,
                lhs: Value::Const(Literal::Int(1)),
                rhs: Value::Const(Literal::Int(2)),
            }},
        ], Terminator::Return(None)));
        let mut cfg = make_cfg(entry, blocks);

        assert!(fold_constants(&mut cfg));
        let block = &cfg.blocks[entry];
        assert!(matches!(&block.instructions[0].op, Op::Copy(Value::Const(Literal::Int(3)))));
    }

    #[test]
    fn test_fold_int_sub() {
        let mut blocks: SlotMap<BlockId, BasicBlock<'static>> = SlotMap::with_key();
        let entry = blocks.insert(make_block(vec![
            Instruction { dst: TempId(0), op: Op::Binary {
                op: BinaryOp::Sub,
                lhs: Value::Const(Literal::Int(5)),
                rhs: Value::Const(Literal::Int(3)),
            }},
        ], Terminator::Return(None)));
        let mut cfg = make_cfg(entry, blocks);

        assert!(fold_constants(&mut cfg));
        let block = &cfg.blocks[entry];
        assert!(matches!(&block.instructions[0].op, Op::Copy(Value::Const(Literal::Int(2)))));
    }

    #[test]
    fn test_fold_int_eq() {
        let mut blocks: SlotMap<BlockId, BasicBlock<'static>> = SlotMap::with_key();
        let entry = blocks.insert(make_block(vec![
            Instruction { dst: TempId(0), op: Op::Binary {
                op: BinaryOp::Eq,
                lhs: Value::Const(Literal::Int(42)),
                rhs: Value::Const(Literal::Int(42)),
            }},
        ], Terminator::Return(None)));
        let mut cfg = make_cfg(entry, blocks);
        assert!(fold_constants(&mut cfg));
        let block = &cfg.blocks[entry];
        assert!(matches!(&block.instructions[0].op, Op::Copy(Value::Const(Literal::Bool(true)))));
    }

    #[test]
    fn test_fold_bool_and() {
        let mut blocks: SlotMap<BlockId, BasicBlock<'static>> = SlotMap::with_key();
        let entry = blocks.insert(make_block(vec![
            Instruction { dst: TempId(0), op: Op::Binary {
                op: BinaryOp::And,
                lhs: Value::Const(Literal::Bool(true)),
                rhs: Value::Const(Literal::Bool(false)),
            }},
        ], Terminator::Return(None)));
        let mut cfg = make_cfg(entry, blocks);
        assert!(fold_constants(&mut cfg));
        let block = &cfg.blocks[entry];
        assert!(matches!(&block.instructions[0].op, Op::Copy(Value::Const(Literal::Bool(false)))));
    }

    #[test]
    fn test_fold_neg_int() {
        let mut blocks: SlotMap<BlockId, BasicBlock<'static>> = SlotMap::with_key();
        let entry = blocks.insert(make_block(vec![
            Instruction { dst: TempId(0), op: Op::Unary {
                op: UnaryOp::Neg,
                operand: Value::Const(Literal::Int(42)),
            }},
        ], Terminator::Return(None)));
        let mut cfg = make_cfg(entry, blocks);
        assert!(fold_constants(&mut cfg));
        let block = &cfg.blocks[entry];
        assert!(matches!(&block.instructions[0].op, Op::Copy(Value::Const(Literal::Int(-42)))));
    }

    #[test]
    fn test_propagate_constants() {
        let mut blocks: SlotMap<BlockId, BasicBlock<'static>> = SlotMap::with_key();
        let entry = blocks.insert(make_block(vec![
            Instruction { dst: TempId(0), op: Op::Copy(Value::Const(Literal::Int(42))) },
            Instruction { dst: TempId(1), op: Op::Copy(Value::Temp(TempId(0), todo!())) },
        ], Terminator::Return(None)));
        // Can't easily construct Value::Temp without a real Ty reference
        // So test propagation through the existing lower_to_mir flow instead
    }

    #[test]
    fn test_fold_no_change_on_non_const() {
        let mut blocks: SlotMap<BlockId, BasicBlock<'static>> = SlotMap::with_key();
        let entry = blocks.insert(make_block(vec![], Terminator::Return(None)));
        let mut cfg = make_cfg(entry, blocks);
        assert!(!fold_constants(&mut cfg)); // nothing to fold
    }
}
```

Hmm, the `Value::Temp(TempId(0), todo!())` won't work because we need a real Ty<'static>. Let me use a different approach for propagation tests — construct temps via a shared helper that uses the bump arena.

Actually, the simplest approach: use the existing `lower_to_mir()` function from `mir.rs`'s test module to test the full pipeline rather than testing individual functions in isolation. Those are already tested via the existing 172 tests (which call `optimize()` through the wrappers).

For the new passes (CallGraph, IP folding, inlining, branch elimination, jump chains, and program DCE), write focused tests using `lower_to_mir`. These tests go in `mir.rs`'s test module or in a new test module in `passes/mod.rs`.

## 2. Tests for passes/mod.rs — CallGraph

Add to the bottom of `rail-core/src/optimizer/passes/mod.rs`:

```rust
#[cfg(test)]
mod tests {
    use super::*;
    use crate::ast::Literal;
    use crate::optimizer::mir::*;
    use slotmap::SlotMap;
    use std::collections::HashMap;
    use lasso::Spur;

    #[test]
    fn test_call_graph_build_empty() {
        let mir = MirProgram {
            procs: HashMap::new(),
            startup: None,
        };
        let cg = CallGraph::build(&mir);
        assert!(cg.calls.is_empty());
        assert!(cg.called_by.is_empty());
    }

    #[test]
    fn test_topological_sort_linear() {
        // A calls B calls C — order should be A, then B, then C (leaves first)
        // Actually topological sort processes nodes with 0 in-degree first.
        // If A calls B, B calls C: A has in-degree 0, B has 1, C has 1.
        // Order: A, B, C (if using standard Kahn's where we remove A first, then B).
        // But the user wants "leaf procs first" — C (no outgoing calls) should be first.
        // The standard Kahn's gives A, B, C (starting from nodes with no deps).
        // We need REVERSE topological order for leaf-first processing.
        let mut mir = MirProgram {
            procs: HashMap::new(),
            startup: None,
        };
        
        // We need a different approach — construct MIR with calls.
        // For now, test that build doesn't panic.
        let cg = CallGraph::build(&mir);
        assert!(cg.calls.is_empty());
    }

    #[test]
    fn test_reachable_from() {
        let mut calls: HashMap<Spur, HashSet<Spur>> = HashMap::new();
        let mut called_by: HashMap<Spur, HashSet<Spur>> = HashMap::new();
        
        // main calls a, b; a calls c
        let main = crate::interner::intern("main");
        let a = crate::interner::intern("a");
        let b = crate::interner::intern("b");
        let c = crate::interner::intern("c");
        let d = crate::interner::intern("d"); // unreachable
        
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
        
        assert!(reachable.contains(&main));
        assert!(reachable.contains(&a));
        assert!(reachable.contains(&b));
        assert!(reachable.contains(&c));
        assert!(!reachable.contains(&d));
    }
}
```

Actually, let me simplify this. The best approach: use `lower_to_mir()` from mir.rs's test module, since it already works and gives us valid MIR programs to test against. The test module in mir.rs already has `lower_to_mir` — let me add the optimization tests there.

## 3. Add tests to mir.rs test module

Append these tests to the existing `#[cfg(test)] mod tests` block in `rail-core/src/optimizer/mir.rs`:

```rust
    // ── Optimization pass tests ─────────────────────────────────

    #[test]
    fn test_optimize_folds_constants() {
        let mir = lower_to_mir("proc f() -> Int { 1 + 2; }");
        let f_name = crate::interner::intern("f");
        let mut mir = mir;
        super::passes::optimize_program(&mut mir);
        let cfg = mir.procs.get(&f_name).unwrap();
        let entry = &cfg.blocks[cfg.entry_block];
        // The add should be folded to Copy(Const(3))
        // Check that there's no Binary instruction
        assert!(
            !entry.instructions.iter().any(|i| matches!(i.op, Op::Binary { .. })),
