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
Record the decision and wrap up the discussion. Move to verification criteria as the final topic.

## Decision Captured

D-19: **Direct construction for terminators** — Remove Terminator::Unreachable. Set correct terminators at each creation site (Return for entry block, Jump(join_block) for then/else in lower_if). lower_if returns (Value, BlockId) so the caller knows which block to continue from. No placeholder, no post-processing.

## Final topic: Verification criteria

Ask what defines Phase 6a as "done". Suggest:

### Verifier checks (strengthened MirVerify)
1. Binary operand type match — lhs/rhs must share same type (both Int, both Float, both Bool for And/Or)
2. Float accepted by Binary/Unary — existing checks extended to include Float
3. Call arg count and type matching callee FnDef — requires looking up the callee signature
4. Return type — check that Return terminator's value type matches proc's declared return type
5. Branch cond must be Bool

### TyKind::Never integration
- Add to TyKind enum
- Display impl
- hash/eq for interning

### Lowerer fixes
- Remove Terminator::Unreachable from enum
- Update all creation sites to use proper terminators
- lower_if returns BlockId for continuation
- Verify no Unreachable remains in the codebase

### Tests
- MirVerify passes on existing MIR (no regressions)
- Tests for each new check: Binary type mismatch, Branch non-Bool cond, Return type mismatch, Call arg mismatch
- Tests that lowerer produces valid terminators (no Unreachable on any block)
- TyKind::Never integrated: compiles, Display works, hash works
- Full test suite: all existing 160 tests still pass

Ask about verification criteria as the final question.

---

ASSISTANT:
Everything is recorded. One last area to confirm:

Question:
What defines Phase 6a as "done"? Here's what the task requires — does this cover it?

Recommendation:
Accept the following verification criteria as completion gates:

**Verifier checks (strengthened MirVerify)**
1. Binary operand type match — lhs/rhs must share same type (both Int, both Float, both Bool for And/Or)
2. Float accepted by Binary/Unary — existing checks extended to include Float
3. Call arg count and type matching callee FnDef — requires looking up the callee signature
4. Return type — Return terminator's value type matches proc's declared return type
5. Branch cond must be Bool

**TyKind::Never integration**
- Add to TyKind enum
- Display impl
- hash/eq for interning

**Lowerer fixes**
- Remove Terminator::Unreachable from enum
- Update all creation sites to use proper terminators
- lower_if returns BlockId for continuation
- Verify no Unreachable remains in the codebase

**Tests**
- MirVerify passes on existing MIR (no regressions)
- Tests for each new check: Binary type mismatch, Branch non-Bool cond, Return type mismatch, Call arg mismatch
- Tests that lowerer produces valid terminators (no Unreachable on any block)
- TyKind::Never integrated: compiles, Display works, hash works
- Full test suite: all existing ~160 tests still pass

Rationale:
These criteria directly map to the three work areas identified across D-16 through D-19: stronger MIR verification, TyKind::Never integration, and lowerer correctness. Each is independently verifiable via tests.

Alternatives:
- Narrower scope: only fix the verifier, defer lowerer cleanup and TyKind::Never
- Broader scope: also add MIR validator pass between lowerer and verifier

Default if no response:
These criteria define Phase 6a completion. Ready for `/fd-plan`.
</conversation_update>
