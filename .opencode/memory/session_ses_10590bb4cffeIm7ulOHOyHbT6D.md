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
Create a detailed implementation plan for Phase 6a of the rail compiler at /home/pontes/rail.

## Phase 6a: MIR Verifier Refinement

### Decisions to trace
D-16: Remove Terminator::Unreachable — dead code is optimizer concern
D-17: Add TyKind::Never — properly integrated (Display, hash/eq, interning)
D-18: Unit displays as "Unit" not "Void"
D-19: Direct construction for terminators — lower_if returns BlockId

### Current state

**TyKind in type_check.rs:**
```rust
pub enum TyKind<'tcx> {
    Int, Float, Bool, String, Unit, Unknown,
    FnDef { params: &'tcx [Ty<'tcx>], ret: Ty<'tcx> },
    Composite(Spur),
}
```
Display: `Unit => write!(f, "Void")` — change to "Unit"

**Terminator in mir.rs:**
```rust
pub enum Terminator {
    Return, Jump(BlockId),
    Branch { cond: TempId, then_block: BlockId, else_block: BlockId },
    Unreachable,  // REMOVE
}
```

**Lowerer patterns using Unreachable (3 sites in lower_item, 3 in lower_if):**
```rust
// lower_item creates entry block with Unreachable, then overwrites:
let entry_block = blocks.insert(BasicBlock { instructions: vec![], terminator: Terminator::Unreachable });
// ... later:
if matches!(cfg.blocks[entry_block].terminator, Terminator::Unreachable) {
    cfg.blocks[entry_block].terminator = Terminator::Return;
}

// lower_if creates then/else/join with Unreachable, then overwrites:
let then_block = blocks.insert(BasicBlock { ..., terminator: Terminator::Unreachable });
// ... then patched to Jump(join_block)
```

**lower_if currently returns `Value<'tcx>` — needs to return `(Value<'tcx>, BlockId)`**

**MirVerify currently checks:**
- Temps defined
- MakeComposite args not Unknown
- Binary operands are Int
- Unary operand is Int or Bool

### Implementation Steps

**Step 1 — TyKind changes** (type_check.rs):
- Add `Never` to TyKind enum
- Change `Unit` Display from "Void" to "Unit"
- Add `Never` Display arm: `Never => write!(f, "Never")`
- Update `hash_tykind` for Never (nothing to hash — just the discriminant)
- Verify build compiles

**Step 2 — Remove Terminator::Unreachable** (mir.rs):
- Remove `Unreachable` variant from Terminator enum
- Fix all match arms on Terminator that reference Unreachable

**Step 3 — Fix lowerer terminator construction** (mir.rs):
- lower_item: create entry block with `Terminator::Return` directly (remove the check-and-overwrite)
- lower_if: create then/else blocks with `Terminator::Jump(join_block)` directly
- lower_if: return `(Value<'tcx>, BlockId)` where BlockId is the join block
- lower_block: accept and propagate the join BlockId
- lower_expr: handle the `(Value, BlockId)` return from lower_if — in expression position, use the join block as the new current_block
- lower_item (for ProcDef): after lower_block, set the final block's terminator to Return
- Update all call sites that destructure lower_if's return

**Step 4 — Strengthen MirVerify** (mir.rs):
- Add Call arg validation: look up callee's FnDef type, check arg count matches params.len(), check arg types match param types
- Add Return type check: compare return value type against proc's declared return type
- Add Branch cond check: cond must be Bool
- Update Binary check: lhs/rhs must have matching types (both Int, both Float, both Bool for And/Or)
- Update Binary check: accept Float alongside Int
- Update Unary check: accept Float alongside Int/Bool
- Remove the `_config` pattern — MirVerify needs access to the proc's declared return type

**Step 5 — Tests** (mir.rs test module):
- MirVerify passes on existing MIR (no regressions)
- New tests: Binary type mismatch, Branch non-Bool cond, Return type mismatch, Call arg count mismatch, Call arg type mismatch
- New tests: lowerer produces valid terminators on all blocks (no Unreachable reference left)
- New tests: Never type integration

### Wave structure

- Step 1 and Step 2 are independent (TyKind vs Terminator in different files)
- Step 3 depends on Step 2 (Terminator removal)
- Step 4 depends on Steps 1+3 (needs Never type + new terminator structure)
- Step 5 depends on all above

Return the full PLAN.md content as text.

---

ASSISTANT:
I'll start by reading the existing planning state and key source files to ground the plan in actual code.

---

ASSISTANT:
Let me also check how the optimizer module is structured and look at the HIR for `lower_if` return type context.

---

ASSISTANT:
Now I have a full picture. Let me write the detailed implementation plan.

---

ASSISTANT:
The plan has been written to `.planning/phases/phase-6/PLAN.md` (26,343 bytes, 5 implementation steps across 2 files, structured in 4 waves). The key changes:

1. **type_check.rs**: Add `TyKind::Never`, rename `Unit` display "Void"→"Unit", update `hash_tykind` and `resolve_type_to_ty`
2. **mir.rs**: Remove `Terminator::Unreachable` variant
3. **mir.rs lowerer**: Rewrite block construction to use direct terminators, change `lower_if`→`(Value, BlockId)`, propagate through `lower_block`/`lower_expr` via `&mut BlockId`, add `Cfg.params`/`Cfg.ret_ty` fields and `MirProgram.proc_sigs`
4. **mir.rs MirVerify**: Add Branch cond type check (must be Bool), Binary accepts Float + type-matching check, Unary accepts Float, Call arg count/type validation via `proc_sigs` map, Return type comparison with `ret_ty`
5. **Tests**: New verification edge cases, `lower_to_mir` helper updated for new `MirVerify` constructor

The plan also records the `Terminator::Return { value: Option<Value> }` refinement to enable return type checking — the value field connects the return site to the expression being returned. If this is too invasive for this phase, let me know and I can revise to keep `Return` operand-less and defer the full return type check.

Ready to proceed. Say "go" when you want me to start implementing.
</conversation_update>
