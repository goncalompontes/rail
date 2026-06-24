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
Run a requirements discussion for Phase 6 of the rail compiler.

## Topic
MIR type system refinement and verifier strengthening, borrowing concepts from LLVM IR.

## Context from research

**Our current MIR types** (TyKind): Int, Float, Bool, String, Unit, Unknown, FnDef { params, ret }, Composite(Spur)

**Our current MirVerify checks:**
- Temp defined (basic)
- MakeComposite args not Unknown
- Binary operands are Int
- Unary operand is Int or Bool

**LLVM Verifier gaps identified:**

### Critical gaps (should fix):
1. Binary operand type match — lhs/rhs must have matching types
2. Float operands — Binary/Unary ops should accept Float
3. Call arg count/type — Op::Call args must match callee FnDef
4. Return type — Terminator::Return type must match proc's declared type
5. Branch condition — Terminator::Branch cond must be Bool

### Medium gaps (follow-up):
6. Semantic op checking — Add on Float is fine, And on Float should error
7. Terminator exists — every block must have a non-Unreachable terminator
8. MakeComposite field types should match composite definition
9. Unary op semantic checks — Neg accepts Int/Float but not Bool
10. Field access validity — Op::Field receiver should be a composite

### New types to consider:
- Never/Unreachable type (for diverging code paths)

## Topics (ONE at a time):

### Scope
Should Phase 6 cover ALL the verification gaps, or just the critical 5 (1-5)?
The critical 5 are: binary type match, float support, call arg validation, return type check, branch cond type.

### Types
Should we add a `Never`/`Unreachable` type? (LLVM has one — used for diverging functions, infinite loops, panic paths. Enables dead code elimination.)

### Constant folding
Should Phase 6 include constant folding for MIR? (LLVM's IRBuilder does this automatically). This was mentioned in C-01 (EXRAIL needs const-folded MakeComposite). Or defer to a separate sub-phase?

Ask ONE question at a time. Start with Scope.

---

ASSISTANT:
Let me first load context to understand the current state of the project and prior decisions.

---

ASSISTANT:
Let me look at the current MIR type system and verification pass to ground the discussion.

---

ASSISTANT:
Good — Phase 6 hasn't been started yet. I have full context: the current `TyKind`, `MirVerify`, and the roadmap. Here's the first question.

---

## Scope

The roadmap originally scopes Phase 6 as "Optimization passes (constant folding, propagation)". You're proposing a refocus on MIR type system refinement and verifier strengthening, with constant folding as a sub-topic.

There are two dimensions to scope here:

- **Verification depth**: critical 5 only, or include medium items too
- **vs. roadmap intent**: does this *replace* or *precede* the optimization passes the roadmap describes?

Question:
Should Phase 6 focus primarily on verifier/type refinement (covering some or all of the 10 gaps), with constant folding as a secondary concern? Or should it split into a Phase 6a (verifier) and Phase 6b (optimization)?

Recommendation:
Phase 6 should focus on the **critical 5 verification gaps + Never type + the roadmap's constant folding**. Scope:
1. Binary operand type match (lhs/rhs types must match)
2. Float accepted by Binary/Unary
3. Call arg count and type matching callee FnDef
4. Return type matches proc's declared return type
5. Branch condition must be Bool
6. Add `Never` type for diverging code paths
7. Constant folding (especially `MakeComposite` for EXRAIL — per C-01)

Defer the 5 medium gaps (semantic op checks, terminator existence, MakeComposite field type match, unary semantic checks, field access validity) to a follow-up sub-phase.

Rationale:
- The critical 5 are correctness bugs in the verifier, not enhancements — Binary should not accept `1 + true`, Call should validate arg counts, etc. These must be fixed for any optimization pass to trust the MIR.
- `Never` type is a prerequisite for constant folding (dead code elimination after folding unreachable paths).
- Constant folding was the roadmap's original scope; it pairs naturally with a strengthened verifier (the verifier ensures the MIR is well-typed before the folder runs).
- The medium gaps are real but add complexity (semantic checking requires op→type tables; terminator checking requires lattice analysis) and don't block constant folding or EXRAIL codegen.
- This keeps Phase 6 to a coherent, ship-able scope without scope creep.

Alternatives:
- Scope A: All 10 gaps + Never + constant folding (larger, risk of scope creep)
- Scope B: Critical 5 only, defer Never and constant folding to Phase 6b (safer but Phase 6 feels thin)
- Scope C: Pure optimization (roadmap original), defer all verification to Phase 6b (risky — verifier bugs undermine optimization correctness)

Default if no response:
Proceed with the recommended scope (critical 5 + Never + constant folding).
</conversation_update>
