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
Continue the Phase 4a MIR discussion. Record these new decisions and move on.

## New Decisions Captured

D-07: **MIR data structure design** — Flat design with:
- `TempId` — typed identifier for temporaries
- `Value` — `Const(Literal)` or `Temp(TempId)`
- `Op` — enum of all operations (Binary, Unary, Call, Field, etc.)
- `Instruction` — `{ dst: TempId, op: Op }`
- `BasicBlock` — stored in SlotMap keyed by `BlockId`, contains Vec<Instruction> + Terminator
- `Terminator` — `Return`, `Jump(BlockId)`, `Branch { cond: TempId, then: BlockId, else_: BlockId }`, `Unreachable`
- `Cfg` — entry block BlockId + SlotMap<BlockId, BasicBlock>
- Values carry direct Ty (not TyIdx) per D-06
- The design is extensible for later phases.

## Remaining Topics (ONE at a time)

### Topic 3: Lowering strategy
Ask about how HIR constructs map to this MIR. Key question:

**If-expressions** — The `HirExprKind::If { cond, then, else_ }` creates a diamond CFG. How many basic blocks should this produce?
- Recommendation: 4 blocks (cond → then-branch → join, cond → else-branch → join) with phi at the join block
- The basic block layout would be: entry block branches to cond-check, cond block ends with Branch { cond, then, else }, then-block flows to join, else-block flows to join, join has phi for the result value

But the user's design doesn't mention Phi. Ask: Should we include Phi in Phase 4a? Or handle if-else by having both branches store to a common temp and not use SSA phis? Alternative: have the lowering pass allocate the phi temp and use `TempId` for the merged value, with a simple `Instruction::Phi` variant.

### Topic 4: Verification / Acceptance criteria
Ask what makes Phase 4a "done":
- Lowering test cases?
- Compilation check?
- Round-trip correctness?

### Topic 5: Risks
Any concerns about TempId generation, Ty lifetime in MIR, etc.

## Guidance
Ask ONE question at a time. Refer to the decisions above (D-05 through D-07) as settled. Focus on Phase 4a only.

---

ASSISTANT:
Good. I see Phase 3 is done, Phase 4a doesn't exist yet. The decisions D-05 through D-07 are captured above. Moving to the next topic.

Question:
**If-expressions (diamond CFG)** — The `HirExprKind::If { cond, then, else_ }` naturally lowers to a diamond CFG. Should the MIR include `Instruction::Phi` in Phase 4a to merge the result value at the join block?

Recommendation:
**No Phi in Phase 4a.** Use a simpler approach: both branches store their result to a pre-allocated temp, and the join block reads it directly. This avoids SSA phi complexity in the initial MIR design. The diamond layout is still 4 blocks (cond-branch, then-block, else-block, join-block), but the join block just reads a temp that both branches wrote to — no phi instruction needed.

```
EntryBlock → CondBlock (evaluate cond)
CondBlock: Branch { cond, then: ThenBlock, else: ElseBlock }
ThenBlock: compute result, write to %result_temp, Jump JoinBlock
ElseBlock: compute result, write to %result_temp, Jump JoinBlock
JoinBlock: ... use %result_temp ...
```

This keeps Phase 4a simple. Phis can be added in a later phase if we need SSA optimization passes.

Rationale:
- D-07 already defines `Terminator::Branch` and `Terminator::Jump` — the diamond CFG lowering works with just these
- A Phi instruction adds complexity (defining Phi args per predecessor, verification that phi args dominate correctly)
- The non-SSA approach (write same temp from both branches) is sufficient for codegen to EXRAIL
- We can always add SSA + Phi later if optimization passes demand it
- Simplifies lowering implementation: the lowering pass just allocates the merge temp upfront

Alternatives:
- Include `Instruction::Phi` now — more "proper" SSA, but adds verification complexity and isn't needed for EXRAIL codegen
- Use a `Terminator::BranchWithResult` that implicitly merges — non-standard, would need justification

Default if no response:
**No Phi.** Proceed with the shared-temp approach for if-expressions.

After this is settled, I'll ask about verification/acceptance criteria (Topic 4).
</conversation_update>
