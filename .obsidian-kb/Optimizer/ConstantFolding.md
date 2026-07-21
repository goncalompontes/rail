# Constant Folding

**File:** `loco-core/src/optimizer/passes/const_fold.rs`

A bottom-up constant evaluation pass that runs as part of the [[Optimizer]] fixed-point loop.

```mermaid
flowchart TB
    subgraph FoldPass["ConstantFolding Pass"]
        walk["Walk init_bodies + proc_bodies<br/>bottom-up (children before parents)"]
        classify["Classify expression node"]
        fold_bin["Binary op: both Const(Int)?<br/>→ compute + replace"]
        fold_un["Unary op: operand Const?<br/>→ compute + replace"]
        fold_if["If: condition Const(Bool)?<br/>→ replace with taken branch"]
        fold_mc["MakeComposite: all Const?<br/>→ fold to Const(Composite(...))"]
        fold_fa["FieldAccess on folded composite<br/>→ replace with field value"]
        fold_br["BindRef: Const target?<br/>→ replace; Device? → preserve"]
        changed["Return changed flag"]

        walk --> classify
        classify --> fold_bin & fold_un & fold_if & fold_mc & fold_fa & fold_br
        fold_bin --> changed
        fold_un --> changed
        fold_if --> changed
        fold_mc --> changed
        fold_fa --> changed
        fold_br --> changed
    end
```

## Scope

Operates on both `init_bodies` and `proc_bodies` in [[HirBuilder#HirProgram|HirProgram]].

## Operations Folded

| Expression | When Folded | Result |
|---|---|---|
| `MakeComposite` | All fields constant | `Value::Composite { def, fields }` |
| `MakeComposite` (device) | All fields constant | `Value::Device { def, fields }` |
| `FieldAccess` | Receiver evaluates to constant composite | Inner constant |
| `Binary + - * /` | Both operands constant | Computed `Int` or `Float` |
| `Binary == != < > <= >=` | Both operands constant | Computed `Bool` |
| `Unary !` | Operand constant | Negated `Bool` |
| `Unary -` | Operand constant | Negated `Int` |
| `if` | Condition constant | Either then- or else-branch |
| `Call` | Never folded | Conservatively preserved |

## Key Design Decision: Device Preservation

Device-typed `MakeComposite` nodes are **intentionally preserved** after folding. The device fields' `Value::UnallocatedPin` sentinels must survive constant folding to be replaced by [[HardwareAllocation]].

```rust
fn fold_make_composite(ty: &Ty, args, program) -> Option<Value> {
    match ty {
        Ty::Device(_) => None,  // ← PRESERVED: wait for HW allocation
        // ...
    }
}
```

## Algorithm

Bottom-up walk of each expression pool (`IdVec<HirExpr>`):

1. For each expression, recursively fold children first
2. If all children folded to constants and the operation is foldable, replace the expression with `Const(Value)`
3. Set `changed = true` if any replacement occurred
4. Return `changed` to the [[Optimizer]] fixed-point loop

## Interaction with Other Passes

- **Precedes** [[Optimizer/Specialization]] in each iteration — folded constants enable more specialization opportunities
- **Precedes** [[Optimizer/DeadCodeElimination]] — constant-folded `if` conditions may make branches unreachable
- **Follows** [[HardwareAllocation]] — constant folding runs on allocated HIR with concrete VPIN values

## Known Limitation

`BindRef`s whose bound value is a `Value::Device` are deliberately not folded (device instance identity must survive to lowering). However, the folding pass also does not fold `BindRef`s to constant integers that were never actually lowered to `Const` — a `let` binding whose value is a proc parameter is never foldable regardless, since const-fold can't know the parameter's value.
