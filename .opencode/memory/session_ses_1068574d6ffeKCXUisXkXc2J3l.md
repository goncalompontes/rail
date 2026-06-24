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

D-08: **No Phi in Phase 4a.** If-expressions use a shared-temp approach — both branches write to the same pre-allocated temp, join block reads it directly. Phi/SSA can be added in later optimization phases if needed.

## Remaining Topics (ONE at a time)

### Topic 4: Verification / Acceptance criteria
Ask what defines Phase 4a as "done" beyond compiling:
- Lowering test cases for each HIR expression kind?
- What specific HIR→MIR mappings need test coverage?
- Should tests verify the MIR structure (specific block layout, instruction sequence)?
- Any integration test that compiles a Rail program all the way through MIR?

### Topic 5: Risks
Ask about potential risks:
- TempId generation — how to ensure unique IDs across blocks? Simple counter in MirBuilder?
- Ty<'tcx> lifetime — MIR will carry Ty references that are arena-backed. How does this affect the module structure? Should MIR be generic over 'tcx like HIR?
- Block ordering — any constraints on how blocks are laid out in the slotmap?

## Guidance
Ask ONE question at a time. Decisions D-05 through D-08 are settled. Focus on Phase 4a scope only.

---

ASSISTANT:
Both D-07 and D-08 are now recorded. Moving to **Topic 4: Verification / Acceptance criteria**.

Question:
What defines Phase 4a as "done" — specifically, what lowering test cases should exist for each HIR expression kind in scope?

Recommendation:
Cover every HIR expression kind that enters scope with: (1) a lowering test that asserts the exact MIR block layout and instruction sequence for each kind, (2) a smoke test that round-trips a trivial Rail program through HIR→MIR and verifies no panics, (3) an edge-case test per kind (e.g. empty block, deeply nested if, unit-typed expression).

Rationale:
- Scope in D-06 includes eight expression kinds. Without per-kind tests, regressions are silent.
- D-03 (block-as-single-block lowering) makes the MIR structure predictable — exact block-layout assertions are cheap to write and highly diagnostic.
- A smoke integration test catches module wiring errors (arena lifetimes, slotmap plumbing) that unit tests miss.
- The edge-case tests guard against the bugs most likely to surface during Phase 5 codegen.

The question is deliberately limited to *lowering test cases* first. Acceptance criteria for docs, performance, and MIR structural invariants can follow as a separate question.

Alternatives:
- Only test that lowering succeeds (no assertions on MIR shape) — faster to write but misses structural regressions.
- Only integration tests (full Rail→MIR compile) — higher confidence but harder to debug failures.

Default if no response:
Require: per-kind lowering tests with exact block assertions, plus one smoke integration test.
</conversation_update>
