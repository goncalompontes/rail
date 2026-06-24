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
Continue the Phase 4a MIR discussion. Record the new decision.

## New Decision

D-09: **Verification criteria for Phase 4a**
- Per-kind lowering tests for all HIR expression kinds (Lit, Path, Binary, Unary, If, Call, MethodCall, Field, Block, Paren, Binding) with exact MIR block layout and instruction sequence assertions
- One smoke integration test (trivial Rail program through HIR→MIR, no panics)
- Edge-case tests (empty block, deeply nested if, unit-typed expression)

## Remaining Topic

### Topic 5: Risks
Ask about one final question — potential risks or concerns:
- `Ty<'tcx>` lifetime on MIR: MIR will embed `Ty<'tcx>` references that come from the type checker's arena. Should MIR types be generic over `'tcx` like HIR types (`MirProgram<'tcx>`)?
- Module placement: Should the MIR module go under `semantic/` (like `hir.rs`) or as a top-level module alongside `semantic/`?
- Block ordering: Any constraints on how blocks are laid out in the slotmap?

Ask ONE question. Pick the most important risk to surface.

---

ASSISTANT:
Now I have the evidence. The HIR already solved this problem cleanly: `Ty<'tcx>` is confined to `HirProgram`'s type table — individual HIR expression types are lifetime-free. MIR lowering should follow the same pattern.

Here is the question:

---

Question:
Should MIR types be generic over `'tcx`, or should MIR be lifetime-free like individual HIR expression types, carrying `TyIdx` references instead?

Recommendation:
**MIR should be lifetime-free.** Embed `TyIdx` (already defined in HIR) into MIR instructions instead of `Ty<'tcx>` references. The `MirProgram` can hold a `&'tcx HirProgram<'tcx>` reference for type-table lookups, keeping individual MIR types free of lifetime parameters.

Rationale:
- **HIR precedent**: The HIR already follows this pattern successfully (see `hir.rs` lines 6-10, 28-32). Individual `HirExpr`, `HirBlock`, `HirStmt` types are lifetime-free, using `TyIdx` indices. Only `HirProgram<'tcx>` carries the arena lifetime.
- **Avoids lifetime infection**: If `MirInstr<'tcx>` carried `Ty<'tcx>`, the lifetime would propagate through every MIR visitor, builder, and pass. That's unnecessary complexity since type queries always go through the program anyway.
- **No extra cost**: `TyIdx` is already `usize` — it's a cheap index type. The MIR builder already has access to the HIR program for other information (e.g., `HirExpr` kind lookups), so it can resolve `TyIdx → Ty<'tcx>` on demand.
- **Consistency**: Since MIR is defined as a further lowering of HIR, using the same type indexing scheme makes the two layers composable.

Alternatives:
- `MirProgram<'tcx>` with `Ty<'tcx>` directly in instructions — simpler to write but infects all MIR types with a lifetime parameter, making them harder to store, clone, or serialize later.

Default if no response:
Use `TyIdx` references (lifetime-free MIR types), following HIR precedent.
</conversation_update>
