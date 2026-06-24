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
Record the decision and ask about the inter-procedural approach.

## Decision Captured

D-22: **Optimization rework scope** — Option C: Move passes to passes.rs + tests + inter-procedural folding/propagation/DCE + branch elimination + Jump chain collapsing.

## Next topic: Inter-procedural approach

The inter-procedural passes need to look up callee bodies. Since MIR lives in `MirProgram { procs: HashMap<Spur, Cfg> }`, we pass the full program to the optimization functions.

**Question**: How should inter-procedural optimization handle recursive calls?
- For now, just skip recursive calls (detect by checking if callee == caller)
- Or process in topological order (procs that call nothing first, then their callers)

Recommendation: skip recursive calls for now. Topological ordering is more correct but adds complexity. Simple skip is safe and gets most real-world benefit (most call chains are acyclic).

Also: how should constant propagation work across calls?
- If a proc is called with all-Const args and its body is a single Copy(Const), inline the result
- This is essentially a lightweight inlining that only works for pure constant expressions

Ask ONE question.

---

ASSISTANT:
Let me check the current planning state.

---

ASSISTANT:
Phase 6b (optimization passes) is done, and Phase 7 (architecture audit) is done. This discussion doesn't match the planned Phase 8 ("State machine registration"). I'll record D-22 provisionally here and we can confirm the phase assignment.

Let me record D-22 and ask the one question.

---

ASSISTANT:
---

## Decision Recorded

**D-22**: Optimization rework scope — Option C (move passes to `passes.rs` + tests + inter-procedural folding/propagation/DCE + branch elimination + jump chain collapsing). Phase assignment TBD — noted as open question.

---

Now one question on the inter-procedural approach:

Question:
How should inter-procedural optimization handle recursive calls?

Recommendation:
Skip recursive calls for now — detect callee == caller and don't attempt to inline or analyze recursively.

Rationale:
- The current MIR stores all procs as `HashMap<Spur, Cfg>` — there's no call graph structure to topologically sort.
- Most real-world Rail programs have acyclic call chains (utility procs called by top-level logic).
- Topological ordering would require building a call graph and detecting SCCs, which is significant infrastructure for an edge case.
- This approach is safe: skipping recursive calls means they just don't get inter-procedural optimization, which is no worse than the current state (intra-procedural only).

Alternatives:
- Topological order — build call graph, sort, process leaf procs first. More correct (handles mutual recursion cycles) but adds significant complexity. Deferrable to later phase.
- Full fixed-point across all procs — iterate all procs until no change. Would handle recursion correctly but could be slow and may not terminate for self-mutual recursion without a widening step.

Default if no response:
Skip recursive calls (recommendation applied).

---

The related question about constant propagation across calls (inlining pure-const callees) follows from the recursive-call decision — if we skip recursive calls, we can still inline non-recursive const-proc calls as a lightweight optimization. But I'll wait on the recursive call decision first.
</conversation_update>
