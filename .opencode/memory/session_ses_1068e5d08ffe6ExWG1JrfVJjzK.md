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
Continue the Phase 4a MIR discussion for the rail compiler.

## New Decision Captured

D-06: **MIR types embedded directly** — MIR values contain `Ty` directly (not `TyIdx`). HIR should be refactored to embed spans and types directly too, replacing `TyIdx`/`HirExprId` indirection with resolved identifiers inline. This is a precursor or concurrent refactor.

## Current Phase 4a Scope

Phase 4a = HIR expression lowering to MIR. This includes:
- MirProgram, MirBody (per-proc), BasicBlock (slotmap key)
- MirInstruction / MirTerminator / MirValue types with direct type embedding
- Lowering pass from HIR → MIR for all expression kinds
- Enough output for codegen to start working against

## Remaining Questions (ONE at a time, proceed in order)

### Topic 2: MIR data structure design (cont.)
Now that types are embedded directly, ask about the concrete types:

- **MirValue** — what variants? Constant, Local, Temp? Or is everything a "value"?
- **MirInstruction** — does it assign to a destination Place? What operations exist?
- **MirTerminator** — Goto, If, Return, Unreachable?
- **BasicBlock** — should it be a slotmap key or just usize?
- **MirBody** — how do blocks reference each other? Via BasicBlock ID.

### Topic 3: Lowering strategy  
Ask about how specific HIR constructs are lowered:
- If-expression → how many blocks? (cond br → then/else → join with phi)
- Blocks → inline with last stmt as block value
- Proc params → initial assignments in entry block

### Topic 4: Verification
What test cases make Phase 4a "done"?

### Topic 5: Risks
Any concerns about this design?

## Guidance

Keep questions focused on Phase 4a only. Embed the new decisions (D-05, D-06) in context. Ask ONE question at a time.

---

ASSISTANT:
Let me quickly review the current MIR state and HIR types to ground the next question.

---

ASSISTANT:
D-05 and D-06 recorded into memory. Continuing with Topic 2.

**Question:**

For `MirValue` — should we use a single enum with distinct variants for each kind, or should we split between `MirValue` (the data) and `MirRvalue` (the operation that produces it)?

The recommendation from the prior discussion sketch:
- `MirRvalue` enum: `Use(ValueRef)`, `Constant(Literal)`, `BinaryOp`, `UnaryOp`, `Call`, `Field`
- Values as indices into a flat arena (`Vec<MirValue>`), where each `MirValue` has a `kind: MirRvalue` and a `ty: Ty<'tcx>`
- This mirrors the HIR pattern (flat arena) but with direct type embedding instead of `TyIdx`

**Recommendation:**
Use a two-layer design: `MirRvalue` (what computes the value) stored inside `MirValue` (wraps it with type + span). Values live in a flat `Vec<MirValue>` arena inside `MirBody`, referenced by `ValueRef` (usize). This matches the HIR arena pattern and makes codegen straightforward — each `MirValue` is self-contained.

**Rationale:**
- Codegen needs to iterate values by index — a flat arena is simplest.
- Separating "what kind of value" (`MirRvalue`) from "the value itself" (`MirValue`) matches the already-proven HIR pattern (`HirExpr` contains `HirExprKind` + `ty`).
- Direct `Ty<'tcx>` embedding (D-06) means codegen never needs to consult a type table by index — the type is right there on the value.

**Alternatives:**
- Single enum `MirValue` with all variants combined — simpler type hierarchy but loses the distinction between "a value slot" and "what fills it."
- SSA-style where each instruction produces exactly one value (like LLVM) — too heavyweight for our small scope.

**Default if no response:**
Proceed with `MirRvalue` / `MirValue` two-layer design (recommendation applied).
</conversation_update>
