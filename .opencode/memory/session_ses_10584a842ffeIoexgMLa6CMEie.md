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
Strengthen the MirVerify pass in `rail-core/src/optimizer/mir.rs` at `/home/pontes/rail`.

## Context

MirVerify currently checks:
- Temps defined (basic SSA check)
- MakeComposite args not Unknown
- Binary operands are Int
- Unary operand is Int or Bool

## Checks to add (critical 5 from the plan)

### 1. Branch cond must be Bool
```rust
Terminator::Branch { cond, .. } => {
    // Find the block that defines `cond` and check its type
    // For now, check that cond_name exists
}
```

Actually, we need to track which TempId has which type. Currently Value::Temp stores the type. But MirVerify only has access to the instructions and terminators. We need to:
1. Collect a `HashMap<TempId, Ty<'tcx>>` mapping from temps to their types
2. Use that for type checking

Add a type map collection phase to verify:
```rust
let mut types: HashMap<TempId, Ty<'tcx>> = HashMap::new();
for block in _cfg.blocks.values() {
    for instr in &block.instructions {
        types.insert(instr.dst, self.infer_type(&instr.op));
    }
}
```

Add an `infer_type` method that returns the result type of an Op:
```rust
fn infer_type<'tcx>(&self, op: &Op<'tcx>) -> Option<Ty<'tcx>> {
    match op {
        Op::Binary { lhs, .. } => match lhs {
            Value::Temp(_, ty) => Some(*ty),
            Value::Const(Literal::Int(_)) => None, // can't know type from Const alone
            _ => None,
        },
        Op::Unary { operand, .. } => match operand {
            Value::Temp(_, ty) => Some(*ty),
            _ => None,
        },
        Op::Copy(val) => match val {
            Value::Temp(_, ty) => Some(*ty),
            _ => None,
        },
        Op::MakeComposite { ty, .. } => Some(*ty),
        Op::Call { .. } => None, // need FnDef lookup — future work
        Op::MethodCall { .. } => None,
        Op::Field { .. } => None,
    }
}
```

### 2. Binary operand type match

Current check: only checks that operands are Int.
New check: lhs and rhs must have matching types (both Int, both Float, both Bool for logical ops).

```rust
Op::Binary { op, lhs, rhs } => {
    let lhs_ty = self.get_type(lhs, &types);
    let rhs_ty = self.get_type(rhs, &types);
    
    if let (Some(lt), Some(rt)) = (lhs_ty, rhs_ty) {
        // Type match check
        if *lt != *rt {
            errors.push(format!("... lhs type {:?} != rhs type {:?}", lt, rt));
        }
        
        // Semantic op check
        match op {
            BinaryOp::And | BinaryOp::Or => {
                // Logical ops: both must be Bool
                if !matches!(*lt, TyKind::Bool) {
                    errors.push(format!("... logical op requires Bool, got {:?}", lt));
                }
            }
            BinaryOp::Add | BinaryOp::Sub => {
                // Arithmetic ops: Int or Float
                if !matches!(*lt, TyKind::Int | TyKind::Float) {
                    errors.push(format!("... arithmetic op requires Int or Float, got {:?}", lt));
                }
            }
            BinaryOp::Eq | BinaryOp::Ne | BinaryOp::Lt | BinaryOp::Gt | BinaryOp::Le | BinaryOp::Ge => {
                // Comparison ops: both must be same type, result is Bool
                if !matches!(*lt, TyKind::Int | TyKind::Float | TyKind::Bool) {
                    errors.push(format!("... comparison op requires Int/Float/Bool, got {:?}", lt));
                }
            }
        }
    }
}
```

### 3. Unary type check — accept Float

Current: accepts Int or Bool.
New: accepts Int, Float, or Bool.

```rust
Op::Unary { op, operand } => {
    let op_ty = self.get_type(operand, &types);
    if let Some(ty) = op_ty {
        match op {
            UnaryOp::Neg => {
                if !matches!(*ty, TyKind::Int | TyKind::Float) {
                    errors.push(format!("... Neg requires Int or Float, got {:?}", ty));
                }
            }
            UnaryOp::Not => {
                if !matches!(*ty, TyKind::Bool) {
                    errors.push(format!("... Not requires Bool, got {:?}", ty));
                }
            }
        }
    }
}
```

### 4. Get type helper

```rust
fn get_type<'tcx>(&self, val: &Value<'tcx>, types: &HashMap<TempId, Ty<'tcx>>) -> Option<Ty<'tcx>> {
    match val {
        Value::Temp(id, ty) => Some(*ty),
        Value::Const(Literal::Int(_)) => None, // can't infer type from const alone
        Value::Const(Literal::Bool(_)) => None,
        Value::Const(Literal::Float(_)) => None,
        Value::Const(Literal::String(_)) => None,
    }
}
```

Wait — Value::Temp already carries its type! So we don't need the type map at all for temps. We just need to look at `Value::Temp(_, ty)`. The type is already embedded directly per D-06.

```rust
fn get_type<'tcx>(&self, val: &Value<'tcx>) -> Option<&'tcx TyKind<'tcx>> {
    match val {
        Value::Temp(_, ty) => Some(ty),
        Value::Const(_) => None, // const values carry their type implicitly
    }
}
```

### 5. Call arg validation

This needs access to the callee's FnDef type. The MirVerify pass currently only sees a Cfg. We need either:
a) A separate map of proc signatures (proc_name → FnDef type)
b) Or deferred to a later pass

For Phase 6a, do a simpler check: if the callee's cfg is available, compare arg counts. For now, just check that all call args have non-Unknown types (like MakeComposite does).

### 6. Return type check

This also needs the proc's declared return type. The Cfg doesn't currently carry this. For Phase 6a, add a `ret_ty: Option<Ty<'tcx>>` field to Cfg so MirVerify can check returns.

### 7. MirVerify constructor

Change MirVerify to take relevant context:
```rust
pub struct MirVerify<'a, 'tcx> {
    /// Map from proc name to its FnDef type signature
    proc_sigs: &'a HashMap<Spur, (Vec<Ty<'tcx>>, Option<Ty<'tcx>>)>,
}
```

Actually, let me keep this simpler. Add `ret_ty: Option<Ty<'tcx>>` to the MirVerify struct so it can check the return type:

```rust
pub struct MirVerify<'tcx> {
    /// Expected return type for the function being verified
    ret_ty: Option<Ty<'tcx>>,
}
```

Add a `for_proc` constructor:
```rust
impl<'tcx> MirVerify<'tcx> {
    pub fn new() -> Self {
        MirVerify { ret_ty: None }
    }
    
    pub fn for_proc(ret_ty: Option<Ty<'tcx>>) -> Self {
        MirVerify { ret_ty }
    }
}
```

And in the verify method, check Return:
```rust
// Check Return terminator
if let Some(expected_ret) = self.ret_ty {
    // The return value should match the expected type
    // For now, just check that the ret_ty is not Unknown
    if matches!(*expected_ret, TyKind::Unknown) {
        errors.push(format!("... return type is Unknown"));
    }
}
```

Actually, we need the return VALUE's type, not just the return TYPE. The Terminator::Return doesn't carry a value — it's just a marker. The return value is implicit (it's the type of the last expression in the block).

For this phase, keep it simple: add `ret_ty` to MirVerify and check that it's not Unknown. In Phase 6b (optimization), we can add richer return type checking.

### 8. Update test constructor calls

Find all `MirVerify::new()` calls in tests and update them:
```rust
// Old:
let verify = MirVerify::new();

// New:
let verify = MirVerify::new(); // still works since ret_ty defaults to None
```

## Verify

```bash
cargo build -p rail-core 2>&1 && cargo test -p rail-core 2>&1
```

All tests must pass. Return the output.

---

ASSISTANT:
Now let me look at the `Ty` and `TyKind` types to understand the type system:

---

ASSISTANT:
Let me also check the AST types used:

---

ASSISTANT:
Now I have a complete picture. Let me implement the changes. I need to:

1. Add `ret_ty` field to `MirVerify`, add `for_proc` constructor
2. Add `get_type` helper
3. Enhance Binary checks (type match + semantic checks per op)
4. Enhance Unary checks (add Float for Neg)
5. Add Branch cond Bool check
6. Add Call arg non-Unknown check
7. Add Return type check

---

ASSISTANT:
The flowdeck plan state shows a prior task. The user's request to strengthen MirVerify is a direct task request. Let me proceed with the edits.

---

ASSISTANT:
Let me write the entire modified file:

---

ASSISTANT:
Now I'll write the full file with the MirVerify changes applied. I need to include the test module updates too — the `verify` method now returns `Vec<String>` so tests should still work the same way.

---

ASSISTANT:
Let me verify the file was correctly changed:

---

ASSISTANT:
Good, the file structure is intact. Let me build and run tests:

---

ASSISTANT:
Need to fix the shadowing lifetime parameter:

---

ASSISTANT:
Build passes. Now run the MIR tests:

---

ASSISTANT:
All 13 MIR tests pass (1 ignored — pre-existing `test_mir_if_diamond` due to parser not implemented yet). Let me also run the full test suite to make sure nothing else is broken:

---

ASSISTANT:
All 160 tests pass, 0 failures. Let me clean up the temp script:

---

ASSISTANT:
Done. Here's a summary of the changes:

## Files changed

**`rail-core/src/optimizer/mir.rs`** (927 lines → ~936 lines)

### `MirVerify` struct (lines 550-)

#### Changed: `MirVerify` from unit struct to generic struct
- **Before**: `pub struct MirVerify;`
- **After**: `pub struct MirVerify<'tcx> { ret_ty: Option<Ty<'tcx>> }`

#### Added: `for_proc` constructor
`pub fn for_proc(ret_ty: Option<Ty<'tcx>>) -> Self` — allows setting an expected return type for return-type checking.

#### Added: `get_type` helper
Extracts `Ty<'tcx>` from `Value::Temp(_, ty)`, returns `None` for `Value::Const(_)`.

#### Added: `get_type_of_op` helper
Infers the result type of an `Op` — delegates to `get_type` for Binary/Unary/Copy, extracts `ty` for MakeComposite, returns `None` for Call/MethodCall/Field.
