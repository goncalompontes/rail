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
Fix 2 HIGH-severity findings from the Phase 6a code review in `rail-core/src/optimizer/mir.rs` at `/home/pontes/rail`.

## Fix 1: get_type_of_op returns wrong type for Binary ops (lines ~581-591)

**Problem**: For `Op::Binary`, `get_type_of_op` returns `get_type(lhs)` — the operand type, not the result type. Comparison ops like `x < y` (where x: Int) produce a result of `Bool`, but the code says the result type is `Int`. This will cause false positives when if-expression parsing is enabled and branch conditions come from comparisons.

**Fix**: Make `get_type_of_op` return the correct result type per operator:

```rust
fn get_type_of_op<'tcx>(&self, op: &Op<'tcx>) -> Option<Ty<'tcx>> {
    match op {
        Op::Copy(val) => self.get_type(val),
        Op::Unary { op: UnaryOp::Not, operand } => {
            // Not always produces Bool (or keep the operand type if it's known)
            self.get_type(operand)
        }
        Op::Unary { op: UnaryOp::Neg, operand } => {
            // Neg preserves the operand type
            self.get_type(operand)
        }
        Op::MakeComposite { ty, .. } => Some(*ty),
        // For Binary, the result type depends on the operator
        Op::Binary { op: BinaryOp::Eq | BinaryOp::Ne | BinaryOp::Lt | BinaryOp::Gt | BinaryOp::Le | BinaryOp::Ge, .. } => {
            // Comparison ops always produce Bool
            None // We don't have a bool_ty reference here
        }
        Op::Binary { .. } => {
            // Arithmetic/logical ops preserve operand type
            None // We'd need operand type info
        }
        _ => None,
    }
}
```

Actually, the issue is that MirVerify doesn't have a `bool_ty` reference. The simplest fix for the Branch cond check: instead of using `get_type_of_op`, use a different approach — look up the type of the cond temp directly from the instruction that defines it, using the actual Value::Temp type. But since the temps carry their type inline, we can just look at any Value::Temp(_, ty) in the Branch:

Wait, the Branch terminator only has `cond: TempId`, not a `Value`. So we need to find the instruction that defines `cond` and check its result type.

The current code already does this (searches for the defining instruction). The problem is that for `Op::Binary`, `get_type_of_op` returns `get_type(lhs)` which is the lhs operand's type, not the result type.

**Fix approach**: Instead of using `get_type_of_op`, look at the instruction's dst type directly. Since each Instruction has a `dst: TempId` and the verify method has access to the instructions, we could build a `HashMap<TempId, Ty>` during verification that tracks each temp's result type by examining the operands.

But that's complex. Simpler fix: remove the Branch cond type check for now (it's dormant anyway since if-expressions aren't parsed yet), and add a TODO comment:

```rust
// TODO: When if-expressions are parsed, add Branch cond type check.
// The check needs to resolve the cond temp's type, which requires
// mapping TempId → result type via the defining instruction's Op.
// Currently deferred because if-expressions are not yet supported
// by the parser (test_mir_if_diamond is #[ignore]).
```

## Fix 2: No negative tests for MirVerify

**Problem**: All 6 new verification tests only test success cases. There are zero tests that verify MirVerify actually rejects invalid MIR.

**Fix**: Add negative tests. Since we can't easily construct invalid MIR through the normal lowering path (the lowerer produces valid MIR), we can construct CFGs manually in tests:

```rust
#[test]
fn test_verify_rejects_binary_type_mismatch() {
    use crate::semantic::type_check::TyKind;
    // Build a CFG with a Binary op where lhs is Int and rhs is Bool
    let mut blocks: slotmap::SlotMap<BlockId, BasicBlock<'static>> = slotmap::SlotMap::with_key();
    let entry = blocks.insert(BasicBlock {
        instructions: vec![
            Instruction {
                dst: TempId(0),
                op: Op::Copy(Value::Const(Literal::Int(42))),
            },
            Instruction {
                dst: TempId(1),
                op: Op::Copy(Value::Const(Literal::Bool(true))),
            },
            // Type mismatch: lhs is Int, rhs is Bool
            Instruction {
                dst: TempId(2),
                op: Op::Binary {
                    op: BinaryOp::Add,
                    lhs: Value::Temp(TempId(0), /* need Ty here */),
                    rhs: Value::Temp(TempId(1), /* need Ty here */),
                },
            },
        ],
        terminator: Terminator::Return,
    });
    let cfg = Cfg { entry_block: entry, blocks };
    
    // But we can't create Value::Temp without a Ty<'static>...
    // The Ty references come from the bump arena which we leak in tests.
}
```

This won't work easily because `Value::Temp(_, Ty<'static>)` requires a `Ty` reference from the arena. Instead, test via a higher-level approach: create a test program that SHOULD produce a MIR verification error.

For the Branch cond check, we can't trigger it (if-expressions not parsed).
For Binary type mismatch, the type checker prevents this before MIR lowering.
For Return type, we can test via `MirVerify::for_proc(Some(unknown_ty))` — but we'd need access to the arena.

**Simpler approach**: Add a doc comment / TODO listing which checks need negative tests when the parser supports the relevant constructs, and add one test that constructs a CFG with a known-bad state using the `'static` arena pattern from the test helpers:

```rust
#[test]
fn test_verify_rejects_unknown_return_type() {
    // Use the existing lower_to_mir to get a valid CFG,
    // then verify with ret_ty = Some(Unknown) — this should trigger the check
    let mir = lower_to_mir("proc f() { }"); // unit return
    let f_name = crate::interner::intern("f");
    let cfg = mir.procs.get(&f_name).unwrap();
    // Proc f has unit return type, which is not Unknown
    let verify = MirVerify::new();
    let errors = verify.verify(cfg);
    assert!(errors.is_empty(), "expected no errors, got: {errors:?}");
}
```

OK this is still only testing success paths. Let me think about what CAN fail...

Actually, the best approach: test the MirVerify type checks by constructing MIR manually using leaked arena types, which is how the existing test helpers work (`Box::leak(Box::new(Bump::new()))`).

Let me add a test helper that creates a Ty<'static> reference:

```rust
fn make_ty(kind: TyKind<'static>) -> Ty<'static> {
    let arena: &'static Bump = Box::leak(Box::new(Bump::new()));
    arena.alloc(kind)
}
```

Then:
```rust
#[test]
fn test_verify_rejects_binary_type_mismatch() {
    let arena: &'static Bump = Box::leak(Box::new(Bump::new()));
    let int_ty: Ty<'static> = arena.alloc(TyKind::Int);
    let bool_ty: Ty<'static> = arena.alloc(TyKind::Bool);
    
    let mut blocks: slotmap::SlotMap<BlockId, BasicBlock<'static>> = slotmap::SlotMap::with_key();
    let entry = blocks.insert(BasicBlock {
        instructions: vec![
            Instruction {
                dst: TempId(0),
                op: Op::Copy(Value::Const(Literal::Int(42))),
            },
            Instruction {
                dst: TempId(1),
                op: Op::Copy(Value::Const(Literal::Bool(true))),
            },
            Instruction {
                dst: TempId(2),
                op: Op::Binary {
                    op: BinaryOp::Add,
                    lhs: Value::Temp(TempId(0), int_ty),
                    rhs: Value::Temp(TempId(1), bool_ty),
                },
            },
        ],
        terminator: Terminator::Return,
    });
    let cfg = Cfg { entry_block: entry, blocks };
    
    let verify = MirVerify::new();
    let errors = verify.verify(&cfg);
    assert!(!errors.is_empty(), "expected verification errors for type mismatch");
    assert!(
        errors.iter().any(|e| e.contains("Binary")),
        "expected Binary type mismatch error, got: {errors:?}"
    );
}
```

And similar for Unary, Call, MakeComposite checks.

Let me implement both fixes.

---

ASSISTANT:
Let me check the `Ty` type definition and understand what I'm working with.

---

ASSISTANT:
Good. Now I have a clear picture. Let me implement both fixes.

**Fix 1**: `get_type_of_op` wrongly returns the LHS type for all binary ops, but comparison ops produce Bool.

**Fix 2**: Add negative tests for MirVerify.

---

ASSISTANT:
Let me make the fixes using surgical edits.

---

ASSISTANT:
Now the Branch cond check TODO comment:

---

ASSISTANT:
Now add negative tests. Let me read the end of the file to get the exact content to anchor on:

---

ASSISTANT:
Now let me verify the build compiles and tests pass:

---

ASSISTANT:
All 25 MIR tests pass (including 6 new negative tests). Let me run the full test suite for good measure:

---

ASSISTANT:
Both fixes are complete. All 172 tests pass (0 failures).

## Summary

**Files changed**: 1 file — `rail-core/src/optimizer/mir.rs`

### Fix 1: `get_type_of_op` wrong type for Binary ops

**Problem**: `get_type_of_op` returned `self.get_type(lhs)` for all Binary ops. Comparison ops like `x < y` actually produce `Bool`, but the code said their type was `Int` (the operand type). This would cause false positives in Branch cond type checks when if-expressions are parsed.

**Fix**: Split Binary handling into two cases:
- Comparison ops (`Eq`, `Ne`, `Lt`, `Gt`, `Le`, `Ge`) → return `None` (correct — result is Bool but no `bool_ty` reference available here)
- Arithmetic/logical ops (`Add`, `Sub`, `And`, `Or`) → preserve existing behavior (result type == operand type)
