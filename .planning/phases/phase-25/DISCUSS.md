# Discussion: inline pass

**Phase:** 25
**Date:** 2026-07-10
**Topic:** HIR inlining pass implementation

## Preflight Evidence Used

- Tech stack: Rust, Cargo workspace
- Prior decisions: Phase 24 (HIR→EXRAIL lowering) completed via UltraWork
- Existing code: inline.rs (stub), mod.rs (run_all fixpoint loop), specialize.rs (substitution pattern), hir.rs (CallGraph + CallSite on HirProgram)
- Questions suppressed by evidence: All inline design decisions derived from existing pass patterns

## Decisions

D-01: **Inline heuristic** — Only inline calls where: (a) callee has exactly one call site, (b) callee body ≤ 10 expressions, (c) not self-recursive, (d) callee has no params OR all args are Const values. Single-call-site constraint ensures inlining doesn't duplicate code. Const-args constraint ensures safe expression cloning without duplicating side effects.

D-02: **Expression rebasing** — When merging the callee's expression pool into the caller's, add an offset of `caller.exprs.len()` to every `Id<HirExpr>` in the callee's block. Implement `rebase_block()` as a structural clone of `for_children_mut` that modifies stored IDs instead of visiting children.

D-03: **Parameter substitution** — For callees with const args, replace `BindRef { id: param_bind_id }` in the cloned body with the corresponding `Const(Value)` from the call site args. Follow the same pattern as `specialize::block_subst_binds`.

D-04: **Integration** — `inline::apply()` returns `bool` (changed flag). The existing fixpoint loop in `run_all()` already calls `inline::apply()` — no changes needed to mod.rs.

D-05: **Scope** — Inline only within `Proc` bodies (not `InitBody` expressions). Skip `Route` and `Automation` proc kinds for MVP.

## Answered Recommendations

RQ-01: How should the rebasing work at the IdVec level?
  Recommendation: `IdVec::len()` gives the current pool size; `IdVec::insert()` appends cloned expressions; `IdVec::iter()` yields (Id, &T) pairs for cloning. Rebase is done by walking all HirExprKind variants and adding offset to stored Id<HirExpr> fields.
  User choice: Approved in prior design discussion.

## Suppressed Questions

- "Where should CallGraph live?" → Already implemented on HirProgram in Phase 24 (suppressed by codebase evidence)
- "What pass pattern to follow?" → specialize.rs substitution pattern + for_children_mut traversal (suppressed by codebase evidence)

## Open Questions

None.

## Next Steps

Workflow class: standard.
Next step: Run `/fd-plan` to create the implementation plan.
