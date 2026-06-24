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
Continue the Phase 4 MIR discussion for the rail compiler.

## New Decision Captured

D-05: Multi-phase MIR rollout. Phase 4a covers expression lowering only (sufficient to start codegen). Phase 4b = composite instantiation. Phase 4c = optimizations (constant folding/propagation). Phase 4d = state machine registration.

## Focus for Remaining Questions

Now narrow the discussion to **Phase 4a: HIR expression lowering to MIR**. This phase needs to handle:
- All HirExprKind variants (Lit, Path, Binary, Unary, If, Call, MethodCall, Field, Block, Paren)
- All HirStmt variants (Expr, Block, Binding)
- HirItem::ProcDef and HirItem::Startup
- Basic blocks, Instructions, Terminators, Phi nodes
- Producing a valid MIR suitable for codegen to start working against

Continue with ONE question at a time. Here's the remaining order:

### Topic 2: MIR data structure design
Ask about the concrete Rust types for MIR:
- BasicBlock ID type (slotmap new_key_type?)
- MirInstruction enum (which variants? Assign, Call, Field, etc.)
- MirTerminator enum (Br, BrCond, Return, Unreachable)
- MirValue / SSA value representation
- Phi nodes
- MirProgram / MirBody structure
- How type_table from HIR is carried into MIR

Recommendation:
- Use `slotmap::new_key_type! { pub struct BasicBlock; }` for block IDs
- `MirInstruction` enum: `Assign { dest: Place, src: MirRvalue }` where MirRvalue covers Use(ValueRef), Constant(Literal), BinaryOp, UnaryOp, Call, Field
- `MirTerminator` enum: `Goto(BasicBlock)`, `If { cond: ValueRef, then: BasicBlock, else_: BasicBlock }`, `Return`, `Unreachable`
- Values as indices into a flat `Vec<MirValue>` similar to HIR's `hir_exprs` arena
- Phi: `MirStatement::Phi { dest: Place, sources: Vec<(BasicBlock, ValueRef)> }`
- MirProgram { bodies: HashMap<Spur, MirBody> } where MirBody holds its blocks, values, locals
- Carry `type_table: Vec<Ty<'tcx>>` through MIR so codegen can query types

### Topic 3: Lowering strategy
Ask how specific HIR constructs map:
- `HirExprKind::If { cond, then, else_ }` → how many basic blocks?
- `HirBlock` → inline statements, how to handle the block's "value" (last expression)?
- `HirStmt::Binding { name, value }` → SSA name binding?
- Procedures with params → entry block setup
- Startup block → special MIR body?

### Topic 4: Verification / Acceptance criteria
What makes Phase 4a "done"? Test cases for the lowering.

### Topic 5: Risks
Lifetime of type_table, Tcx relationship, etc.

Ask ONE question at a time. Wait for the user's answer before proceeding.

## Suppression Rules

Don't ask about:
- Whether slotmap is available (D-04 already confirmed it)
- What HIR looks like (exploration evidence above)
- The tech stack (known)
- Prior decisions D-01 through D-05 (already captured)

---

ASSISTANT:
Let me check the current discussion state before proceeding.

---

ASSISTANT:
Let me read the HIR definition file to anchor the discussion in actual types.

---

ASSISTANT:
Good. I've reviewed the HIR types and the discussion context. Phase 4 has no directory yet — we're building the first decisions. Let me start narrowing Topic 2.

---

**Question:**

For the `MirProgram` structure — should we embed `type_table` directly inside `MirProgram` (mirroring how `HirProgram` carries it), or should MIR reference the HIR program's type_table by shared reference?

**Recommendation:**
Embed `type_table` directly inside `MirProgram`. The MIR lowering pass will build a new (possibly refined) type table, and codegen should not reach back into HIR for type information.

**Rationale:**
- `HirProgram<'tcx>` is consumed by the lowering pass — keeping a reference alive creates lifetime entanglement between HIR and MIR that we don't need.
- Codegen only needs types referenced by MIR values (locals, temps). A self-contained `MirProgram` with its own type table means codegen has exactly one dependency to fulfill.
- Carrying `type_table` through is already the pattern used in `HirProgram` — consistent design.

**Alternatives:**
- Reference `HirProgram.type_table` by `&'tcx Vec<Ty<'tcx>>` — avoids duplicating entries but ties MIR lifetime to HIR.

**Default if no response:**
Embed `type_table` inside `MirProgram`.
</conversation_update>
