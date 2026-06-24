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
Run a focused discussion for reworking optimization passes in the rail compiler at /home/pontes/rail.

## Current state

All 6 optimization functions live in `mir.rs` (1601 lines). `passes.rs` is empty (4 lines). The optimizer module has `pub mod mir; pub mod passes;`.

### Functions to move to passes.rs:
- `fold_constants`
- `propagate_constants`
- `fold_make_composite`
- `dce`
- `optimize` (fixpoint runner)
- `optimize_program` (runs on all procs)
- Plus helper functions: `replace_value_temps`, `replace_in_value`, `collect_op_temps`, `collect_value_temps`

### New things to add:
1. **Inter-procedural folding** — fold across procedure boundaries: if proc A calls proc B and B is a pure constant expression, inline B's result at A's call site
2. **Inter-procedural propagation** — propagate constant args through calls
3. **Inter-procedural DCE** — remove unreachable procs (procs never called from any entry point)
4. **Tests** — all opt functions need test coverage
5. **Additional optimization exploration** — What else is useful? (e.g., constant propagation through MakeComposite fields, branch elimination when cond is constant, simplify CFG by collapsing Jump chains)

### What passes.rs needs:
- Imports for all MIR types (from mir.rs and crate)
- All 6 functions moved from mir.rs
- New inter-procedural functions
- Tests module

## Topics (ONE at a time)

### Scope
What should this rework cover?
a) Move + tests + inter-procedural folding/propagation/DCE
b) Move + tests only (inter-procedural deferred)
c) Move + tests + inter-procedural + branch elimination + Jump chain collapsing

### Inter-procedural approach
How should inter-procedural optimization work?
- Pass a `HashMap<Spur, Cfg<'tcx>>` to opt functions so they can look up callee bodies
- Start with simple cases: direct calls only, no recursion

Ask ONE question at a time about scope.

---

ASSISTANT:
Let me examine the current state of the relevant files before asking the first question.

---

ASSISTANT:
Good. I've read all three files and now have a clear picture. Let me check if there are any existing planning artifacts for this phase.

---

ASSISTANT:
Now I have a clear picture. The optimization functions currently live in `mir.rs` (lines 784-1087), with no optimization-specific tests in the test module. Let me start the discussion.

---

**First topic: Scope**

Question:
What should this rework cover?

Recommendation:
**Option (a) — Move + tests + inter-procedural folding/propagation/DCE**

Rationale:
- The move from `mir.rs` to `passes.rs` is overdue — `passes.rs` was created as the dedicated module for optimization passes in Phase 4, but the Phase 6b implementation placed everything in `mir.rs` instead. Moving now restores the intended architecture.
- The optimization functions in `mir.rs` (lines 784-1087) have **zero test coverage** — no `fold_constants`, `dce`, `propagate_constants`, or `optimize` tests exist in the `#[cfg(test)]` module. Tests are essential before adding more passes.
- Inter-procedural optimization is the natural next step after intra-procedural passes are cleanly extracted.
- Option (c) would add "branch elimination" and "Jump chain collapsing" on top — these are also intra-procedural and could be bundled, but that inflates scope further. Option (b) defers inter-procedural work which is reasonable but means revisiting the architecture again soon.

Alternatives:
- **(b) Move + tests only** — defer inter-procedural. Simpler, faster, but the inter-procedural passes will need another rework cycle.
- **(c) Move + tests + inter-procedural + branch elimination + Jump chain collapsing** — broader scope, more value in one pass. Risk: scope creep on what's already a significant refactor.

Default if no response:
Proceed with option (a) — move, add tests, and add inter-procedural folding/propagation/DCE.
</conversation_update>
