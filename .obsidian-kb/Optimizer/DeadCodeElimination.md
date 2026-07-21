# Dead Code Elimination

**File:** `loco-core/src/optimizer/passes/dce.rs`

A liveness-based dead code elimination pass that removes unused expressions and unreachable bindings from the [[HirBuilder#HirProgram|HirProgram]].

```mermaid
flowchart TB
    subgraph DCE["Dead Code Elimination"]
        direction TB
        mark["Mark Phase<br/>Always-live constructs"]
        prop["Propagate liveness<br/>through data deps"]
        sweep["Sweep Phase<br/>Remove unmarked stmts"]
        clean["Cleanup<br/>Remove unreachable<br/>specialized procs"]

        mark --> prop --> sweep --> clean
    end

    subgraph always_live["Always-Live"]
        ic["IntrinsicCall — HW side effects"]
        call["Call — unknown side effects"]
        launch["Launch — fire-and-forget"]
    end

    subgraph removable["Removable if Unused"]
        bindref["BindRef"]
        constv["Const(Value)"]
        bin["Binary / Unary"]
        ifexpr["If (unless condition has side effects)"]
    end

    mark --> always_live
    sweep --> removable

    style DCE fill:#4a6fa5,color:#fff
```

## Algorithm

### Mark Phase (Liveness Analysis)

1. Walk all expressions in all blocks and procs
2. **Mark as live:**
   - All `IntrinsicCall` nodes (conservative — never safe to remove device operations)
   - All `Call` nodes (conservative — calls may have side effects)
   - All `Launch` nodes (fire-and-forget, side effects)
   - Any expression whose result is used by a live expression (transitive)
3. Walk all bindings — mark as live if referenced by a live expression

### Sweep Phase (Removal)

1. Remove unmarked expressions from each block's expression pool
2. Remove bindings for unmarked `BindDef` entries
3. Remove specialized procs created by [[Specialization]] if no references remain

## Conservative Choices

The pass is deliberately conservative:

| Construct | Always Live? | Reason |
|---|---|---|
| `IntrinsicCall` | Yes | Device operations have hardware side effects |
| `Call` | Yes | Function calls may have side effects (unknowable without purity analysis) |
| `Launch` | Yes | Fire-and-forget has side effects by definition |
| `BindRef` | No | May be unused (dead binding) |
| `Const(Value)` | No | Pure value, removable if unused |
| `Binary`, `Unary` | No | Pure computation, removable if unused |
| `If` | No | Removable if result unused and no side effects in condition |

## Known Bug: Forward-Order Liveness

The liveness analysis processes the terminator first, then statements in **forward** order. This means an early binding is checked against `live` before any later use has populated it. Combined with `IntrinsicCall`'s arm never recursing into operands, a binding used only as an intrinsic-call argument may be incorrectly marked dead.

The bug does not cause crashes (DCE only removes `stmts` entries, never `IdVec<HirExpr>` entries that `BindRef`s index into), but it can produce incorrect output with missing device operations.

## Example

```rail
proc main() {
    let x = 42;           // Might be eliminated if x is never read
    sig.green();          // Always live (IntrinsicCall)
    let y = x + 1;        // Might be eliminated if y is unused
}
```

## Interaction

- **Follows** [[Specialization]] — specialized procs that became unreachable are removed
- **Follows** [[ConstantFolding]] — folded expressions may render their sub-expressions dead
- **Final pass** in each [[Optimizer]] iteration — runs after all other passes
