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
Record the following decisions and continue the Phase 6a discussion.

## Decisions Captured

D-16: **Terminator::Unreachable removed** — The MIR lowerer should never produce Unreachable terminators. Dead code handling is the optimizer's domain. Every block lowered from valid HIR must have a proper terminator (Return, Jump, or Branch).

D-17: **TyKind::Never added** — All systems properly integrated from the start: type checker unification, Display impl, hash/eq for interning. Not a special case — treated like any other type. The Never type enables dead code paths in the optimizer (Phase 6b).

D-18: **TyKind::Unit** — Used instead of a void-like concept. Already exists in TyKind. Display as "Unit" not "Void".

## Remaining topics (Phase 6a)

### Verify—critical 5 checks
Now that Unreachable is removed, what should replace it? The lower_item/lower_block currently set Unreachable as a placeholder, then overwrite it. For valid MIR:

- Every lowered block must end with either `Return`, `Jump`, or `Branch`
- The lowerer should set the terminator at construction time, not overwrite a placeholder

### Verification criteria
What tests define Phase 6a "done"? Suggest:
- MirVerify passes on existing test MIR (no regressions)
- MirVerify catches: Binary with mismatched types, Branch with non-Bool cond, Return with wrong type, Call with wrong arg count
- Tests that the lowerer produces valid terminators (no Unreachable leftovers)

Ask ONE question at a time. Start with how to handle the Unreachable terminator removal in the lowerer.

---

ASSISTANT:
I'll start by loading context on the current MIR lowerer and terminator types before asking my first question.

---

ASSISTANT:
Let me read the relevant file to get the full picture.

---

ASSISTANT:
I've read the full MIR file. Here's my understanding of the Unreachable placeholder pattern:

**Current usage sites:**
- **`lower_item`** (x3): Creates entry block with `Unreachable`, calls `lower_block`, then overwrites with `Return` if still `Unreachable`
- **`lower_if`** (x3): Creates then/else/join blocks with `Unreachable`, then overwrites then → `Jump(join_block)` and else → `Jump(join_block)`. **join_block is left with `Unreachable`** — that's a pre-existing bug (the if test is `#[ignore]`)

**The core tension:** `lower_block` returns a value but doesn't set a terminator. The terminator is set _after_ it returns, back in `lower_item`. With `Unreachable` gone, we can't create a block without knowing its terminator upfront.

Question:
```
How should the lowerer handle blocks whose terminator isn't known at
construction time?

Recommendation:
Direct construction — set the right terminator at each creation site.
No placeholder, no unwinding step.

Specifically:
- lower_item: create entry block with Terminator::Return directly.
  lower_if will replace it with Branch if needed (it already does via
  direct assignment). The check-and-overwrite step becomes unnecessary.
- lower_if: create then/else blocks with Jump(join_block) at
  construction (terminator already known). For join_block itself,
  have lower_if communicate its BlockId back to the caller so the
  caller can set join_block's terminator (typically Jump to wherever
  execution continues, or Return for the final block).
- This requires lower_if to return (Value, BlockId) instead of just
  Value, so the caller knows which block to continue from.

Rationale:
- Cleanest: no optional type, no post-processing pass, no dead
  variant.
- Matches the invariant from D-16: "every lowered block must end
  with Return, Jump, or Branch."
- The join_block problem must be solved anyway — the current code
  leaves it with Unreachable, which is a latent bug.

Alternatives:
- Option<Terminator> — Make terminator optional (None = not yet set).
  Verify all terminators are Some after lowering. Less invasive but
  introduces Optional noise everywhere.
- Post-processing pass — Allow blocks to temporarily have an invalid
  state, fix it in a cleanup pass. Risk of latent bugs.

Default if no response:
Proceed with direct construction (recommendation). Remove
Unreachable, set correct terminators at each site, have lower_if
return the join_block id.
```
</conversation_update>
