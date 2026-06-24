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
Continue the Phase 5 composite discussion. Record the new decision.

## Decision Captured

D-10: **HirItem::Composite** — Add variant to HIR with name, fields, methods. Used as structural metadata for init_expr lowering and name resolution. Produces no MIR directly. Mirrors existing pattern of HIR as complete resolved view.

Ask the next topic. ONE question at a time.

### Topic 2: MIR operations for composite construction
What MIR `Op` variants are needed?
- `Op::MakeComposite { ty: Ty, fields: Vec<(Spur, Value)> }` — construct composite with named fields
- `Op::MakeCompositePos { ty: Ty, args: Vec<Value> }` — positional version
- `Op::Field { receiver: Value, name: Spur }` — already exists in MIR

### Topic 3: InitExpr lowering
How does `let c = new Point(1, 2)` lower to MIR?
- Evaluate each arg → Value
- Emit MakeComposite/MakeCompositePos
- Store result temp in locals for `c`

### Topic 4: Verification
What tests make Phase 5 done?

---

ASSISTANT:
Let me check what's already been decided to avoid asking answered questions.

---

ASSISTANT:
Let me understand the existing MIR architecture to ground the discussion.

---

ASSISTANT:
Good. I now see the current MIR `Op` enum. `Op::Field` already exists. Let me check the existing lowering pattern and the HIR types.

---

ASSISTANT:
Now I have a clear picture of the codebase. Here's the question for **Topic 2: MIR operations for composite construction**.

Question:
Should we add one or two MIR `Op` variants for composite construction?

Recommendation:
**One variant**: `Op::MakeComposite { ty: Ty<'tcx>, args: Vec<Value<'tcx>> }` — positional only.

Rationale:
- The existing `Op::Field { receiver, name }` already handles field access.
- For construction, field order is determined at the HIR → MIR boundary because the resolver/type checker already knows the composite definition's field list (from `HirItem::Composite`). Named-field construction (`new Point { x: 1, y: 2 }`) can be resolved to positional order during lowering — there's no need to carry field names into MIR.
- A single variant is simpler and avoids the combinatorial explosion of named vs. positional encoding in MIR. If we keep named fields, we need two variants (`MakeComposite` and `MakeCompositePos`) or a complex enum that distinguishes them — neither adds value since the lowering pass already has full name→position mapping.
- The `args` vec naturally handles zero fields (`new Empty` → empty vec), and the `ty` discriminates which composite type is being constructed.
- Pattern matches on `Op` in passes (constant folding, dead code elimination) remain simpler with one variant.

Alternatives:
1. Two variants: `Op::MakeComposite { ty, fields: Vec<(Spur, Value)> }` + `Op::MakeCompositePos { ty, args: Vec<Value> }` — preserves named structure through MIR for debug/inspection, but adds complexity.
2. Single named-only variant — forces positional construction to look up field names, adding unnecessary work.
3. No new variant — lower `new` to `Call` with magic name. Breaks the direct representation; would need special handling everywhere.

Default if no response:
Proceed with `Op::MakeComposite { ty: Ty<'tcx>, args: Vec<Value<'tcx>> }` (positional only).
</conversation_update>
