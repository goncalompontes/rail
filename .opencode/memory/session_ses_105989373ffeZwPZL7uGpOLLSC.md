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
Continue the Phase 6 discussion. The user chose to split into sub-phases.

## Decision Captured

D-15: **Sub-phase split** — Phase 6a = verifier refinement (critical 5 gaps + Never type). Phase 6b = constant folding + optimization passes.

## Remaining topics for Phase 6a

### 1. Never/Unreachable type
Should we add a `TyKind::Never` variant?
- LLVM has `void` and uses `unreachable` instruction
- Our MIR could use `Never` as the type for diverging code
- Enables dead code elimination in Phase 6b
- Prerequisite for constant folding (fold unreachable branches)

### 2. Verifier checks detail
For each of the critical 5 checks, how should they work?
- Binary type match: lhs/rhs must be same type (both Int, both Float, both Bool for logical ops)
- Float support: Binary/Unary accept Float alongside Int
- Call arg validation: look up callee's FnDef from resolutions/type_table, check count + types
- Return type: track each proc's declared return type, check against Return terminator
- Branch cond: must be Bool — straightforward

### 3. Verification
What tests define Phase 6a "done"?

Ask ONE question at a time. Start with the Never type.

---

ASSISTANT:
Let me check one more thing about how the MIR lowerer currently handles things that could produce diverging code:

---

ASSISTANT:
Good context gathered. Here's the first question:

---

Question:
Should we add a `TyKind::Never` variant to the type system in Phase 6a?

Recommendation:
No — defer `Never` to Phase 6b or later.

Rationale:
- The MIR already has `Terminator::Unreachable` which the lowerer emits for empty/dead paths (lines 188-498 in `mir.rs`). The verifier can already validate `Unreachable` terminators without a `TyKind::Never`.
- Rail's surface language has no diverging expressions (`panic!`, `loop {}`, etc.) — there's nothing that would produce a `Never`-typed value from the parser or type checker. Adding `Never` now means adding it speculatively before any code path produces it.
- The 5 critical verifier checks (binary type match, float support, call arg validation, return type, branch cond) are all independent of a `Never` type — they work with the existing `TyKind` variants.
- Phase 6b (constant folding) may benefit from `Never` for unreachable branch elimination, but that's a Phase 6b concern. Adding it later when the optimizer needs it avoids dead code and unused match arms now.
- YAGNI risk: if we add `Never` now, we also need to handle it in the type checker's unification logic, Display impl, hash/eq for interning, and MIR lowerer — all before it's ever emitted.

Alternatives:
- Yes — add `Never` now: enables formal dead code elimination in 6b immediately, but adds speculative code.
- Add `Never` only to `TyKind` but skip the type checker integration — minimal upfront cost, but inconsistent.

Default if no response:
Defer `Never` to Phase 6b (recommendation applied).
</conversation_update>
