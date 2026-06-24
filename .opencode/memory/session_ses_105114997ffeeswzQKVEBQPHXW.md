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
Implement constant folding and optimization passes in the rail compiler at /home/pontes/rail.

## File: `rail-core/src/optimizer/mir.rs`

All passes go in this single file, appended after MirVerify and before the test module.

## 1. fold_constants

Fold Binary/Unary ops where both/all operands are Value::Const:

```rust
/// Fold constant expressions within a basic block.
/// Returns true if any instruction was modified.
pub fn fold_constants<'tcx>(cfg: &mut Cfg<'tcx>) -> bool {
    let mut changed = false;
    for block in cfg.blocks.values_mut() {
        for instr in &mut block.instructions {
            match &instr.op {
                // Integer arithmetic
                Op::Binary { op: BinaryOp::Add, lhs: Value::Const(Literal::Int(a)), rhs: Value::Const(Literal::Int(b)) } => {
                    instr.op = Op::Copy(Value::Const(Literal::Int(a + b)));
                    changed = true;
                }
                Op::Binary { op: BinaryOp::Sub, lhs: Value::Const(Literal::Int(a)), rhs: Value::Const(Literal::Int(b)) } => {
                    instr.op = Op::Copy(Value::Const(Literal::Int(a - b)));
                    changed = true;
                }
                // Integer comparisons
                Op::Binary { op: BinaryOp::Eq, lhs: Value::Const(Literal::Int(a)), rhs: Value::Const(Literal::Int(b)) } => {
                    instr.op = Op::Copy(Value::Const(Literal::Bool(a == b)));
                    changed = true;
                }
                Op::Binary { op: BinaryOp::Ne, lhs: Value::Const(Literal::Int(a)), rhs: Value::Const(Literal::Int(b)) } => {
                    instr.op = Op::Copy(Value::Const(Literal::Bool(a != b)));
                    changed = true;
                }
                Op::Binary { op: BinaryOp::Lt, lhs: Value::Const(Literal::Int(a)), rhs: Value::Const(Literal::Int(b)) } => {
                    instr.op = Op::Copy(Value::Const(Literal::Bool(a < b)));
                    changed = true;
                }
                Op::Binary { op: BinaryOp::Gt, lhs: Value::Const(Literal::Int(a)), rhs: Value::Const(Literal::Int(b)) } => {
                    instr.op = Op::Copy(Value::Const(Literal::Bool(a > b)));
                    changed = true;
                }
                Op::Binary { op: BinaryOp::Le, lhs: Value::Const(Literal::Int(a)), rhs: Value::Const(Literal::Int(b)) } => {
                    instr.op = Op::Copy(Value::Const(Literal::Bool(a <= b)));
                    changed = true;
                }
                Op::Binary { op: BinaryOp::Ge, lhs: Value::Const(Literal::Int(a)), rhs: Value::Const(Literal::Int(b)) } => {
                    instr.op = Op::Copy(Value::Const(Literal::Bool(a >= b)));
                    changed = true;
                }
                // Bool comparisons
                Op::Binary { op: BinaryOp::Eq, lhs: Value::Const(Literal::Bool(a)), rhs: Value::Const(Literal::Bool(b)) } => {
                    instr.op = Op::Copy(Value::Const(Literal::Bool(a == b)));
                    changed = true;
                }
                Op::Binary { op: BinaryOp::Ne, lhs: Value::Const(Literal::Bool(a)), rhs: Value::Const(Literal::Bool(b)) } => {
                    instr.op = Op::Copy(Value::Const(Literal::Bool(a != b)));
                    changed = true;
                }
                // Bool logical ops
                Op::Binary { op: BinaryOp::And, lhs: Value::Const(Literal::Bool(a)), rhs: Value::Const(Literal::Bool(b)) } => {
                    instr.op = Op::Copy(Value::Const(Literal::Bool(a && b)));
                    changed = true;
                }
                Op::Binary { op: BinaryOp::Or, lhs: Value::Const(Literal::Bool(a)), rhs: Value::Const(Literal::Bool(b)) } => {
                    instr.op = Op::Copy(Value::Const(Literal::Bool(a || b)));
                    changed = true;
                }
                // Float arithmetic
                Op::Binary { op: BinaryOp::Add, lhs: Value::Const(Literal::Float(a)), rhs: Value::Const(Literal::Float(b)) } => {
                    instr.op = Op::Copy(Value::Const(Literal::Float(a + b)));
                    changed = true;
                }
                Op::Binary { op: BinaryOp::Sub, lhs: Value::Const(Literal::Float(a)), rhs: Value::Const(Literal::Float(b)) } => {
                    instr.op = Op::Copy(Value::Const(Literal::Float(a - b)));
                    changed = true;
                }
                // Float comparisons
                Op::Binary { op: BinaryOp::Eq, lhs: Value::Const(Literal::Float(a)), rhs: Value::Const(Literal::Float(b)) } => {
                    instr.op = Op::Copy(Value::Const(Literal::Bool(a == b)));
                    changed = true;
                }
                Op::Binary { op: BinaryOp::Ne, lhs: Value::Const(Literal::Float(a)), rhs: Value::Const(Literal::Float(b)) } => {
                    instr.op = Op::Copy(Value::Const(Literal::Bool(a != b)));
                    changed = true;
                }
                Op::Binary { op: BinaryOp::Lt, lhs: Value::Const(Literal::Float(a)), rhs: Value::Const(Literal::Float(b)) } => {
                    instr.op = Op::Copy(Value::Const(Literal::Bool(a < b)));
                    changed = true;
                }
                Op::Binary { op: BinaryOp::Gt, lhs: Value::Const(Literal::Float(a)), rhs: Value::Const(Literal::Float(b)) } => {
                    instr.op = Op::Copy(Value::Const(Literal::Bool(a > b)));
                    changed = true;
                }
                // Unary ops
                Op::Unary { op: UnaryOp::Neg, operand: Value::Const(Literal::Int(v)) } => {
                    instr.op = Op::Copy(Value::Const(Literal::Int(-v)));
                    changed = true;
                }
                Op::Unary { op: UnaryOp::Neg, operand: Value::Const(Literal::Float(v)) } => {
                    instr.op = Op::Copy(Value::Const(Literal::Float(-v)));
                    changed = true;
                }
                Op::Unary { op: UnaryOp::Not, operand: Value::Const(Literal::Bool(v)) } => {
                    instr.op = Op::Copy(Value::Const(Literal::Bool(!v)));
                    changed = true;
                }
                _ => {}
            }
        }
    }
    changed
}
```

## 2. propagate_constants

Replace Temp references with Const where the temp is defined by Copy(Const):

```rust
/// Replace references to temps that hold constant values with the constant directly.
pub fn propagate_constants<'tcx>(cfg: &mut Cfg<'tcx>) -> bool {
    // Collect const-defining instructions
    let mut const_values: HashMap<TempId, Value<'tcx>> = HashMap::new();
    for block in cfg.blocks.values() {
        for instr in &block.instructions {
            if let Op::Copy(val @ Value::Const(_)) = &instr.op {
                const_values.insert(instr.dst, val.clone());
            }
        }
    }
    
    if const_values.is_empty() {
        return false;
    }
    
    let mut changed = false;
    for block in cfg.blocks.values_mut() {
        for instr in &mut block.instructions {
            changed |= replace_value_temps(&mut instr.op, &const_values);
        }
    }
    changed
}

fn replace_value_temps<'tcx>(op: &mut Op<'tcx>, const_values: &HashMap<TempId, Value<'tcx>>) -> bool {
    let mut changed = false;
    match op {
        Op::Binary { lhs, rhs, .. } => {
            changed |= replace_in_value(lhs, const_values);
            changed |= replace_in_value(rhs, const_values);
        }
        Op::Unary { operand, .. } => {
            changed |= replace_in_value(operand, const_values);
        }
        Op::Copy(val) => {
            changed |= replace_in_value(val, const_values);
        }
        Op::Call { args, .. } => {
            for arg in args.iter_mut() {
                changed |= replace_in_value(arg, const_values);
            }
        }
        Op::MethodCall { receiver, args, .. } => {
            changed |= replace_in_value(receiver, const_values);
            for arg in args.iter_mut() {
                changed |= replace_in_value(arg, const_values);
            }
        }
        Op::Field { receiver, .. } => {
            changed |= replace_in_value(receiver, const_values);
        }
        Op::MakeComposite { args, .. } => {
            for arg in args.iter_mut() {
                changed |= replace_in_value(arg, const_values);
            }
        }
    }
    changed
}

fn replace_in_value<'tcx>(val: &mut Value<'tcx>, const_values: &HashMap<TempId, Value<'tcx>>) -> bool {
    if let Value::Temp(id, _) = val {
        if let Some(const_val) = const_values.get(id) {
            *val = const_val.clone();
            return true;
        }
    }
    false
}
```

## 3. fold_make_composite

Fold MakeComposite instructions where all args are Const:

```rust
/// Fold MakeComposite instructions where all arguments are constant.
pub fn fold_make_composite<'tcx>(cfg: &mut Cfg<'tcx>) -> bool {
    let mut changed = false;
    for block in cfg.blocks.values_mut() {
        for instr in &mut block.instructions {
            if let Op::MakeComposite { ty: _, args } = &instr.op {
                if args.iter().all(|a| matches!(a, Value::Const(_))) {
                    // Folding to Copy(Const(Unit)) as a placeholder — the actual
                    // composite constant representation will be refined when
                    // codegen needs it (C-01).
                    instr.op = Op::Copy(Value::Const(Literal::Unit));
                    changed = true;
                }
            }
        }
