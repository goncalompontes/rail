# Discussion: extend IP constant folding to multi-block procs

**Phase:** 11
**Date:** 2026-06-25
**Topic:** Extending fold_constants_ip (inter-procedural constant folding) to detect constant-returning procedures that span multiple basic blocks.

## Preflight Evidence Used

- Tech stack: Rust edition 2024, bumpalo arena, lasso interner, slotmap, chumsky parser
- Prior decisions loaded: D-01 through D-10 from phases 1-10
- Questions suppressed by evidence: 0

## Decisions

D-01: **Approach** — Extend fold_constants_ip to scan ALL blocks in the CFG, not just the entry block's terminator. Any block terminating with Return(Some(Value::Const(lit))) makes the proc constant; if multiple return blocks disagree, the proc is non-constant. (Approach A — localized to ip.rs, no changes to fold.rs or other intra-procedural passes.)

## Answered Recommendations

RQ-01: Should we scan all blocks (Approach A, ip.rs only) or propagate into terminators first (Approach B, fold.rs)?
  Recommendation: Approach A — blast radius limited to one file, intra-procedural behavior unchanged.
  User choice: "Scan all blocks (localized to ip.rs)"
  Rationale: The design already anticipated this extension per the existing doc comment. propagate_constants already resolves temps-to-consts before IP passes run.
  Asked by: discusser
  Stage: discuss
  Timestamp: 2026-06-25T17:00:00Z

## Suppressed Questions

- "What are the acceptance criteria?" — answered by evidence: existing test patterns in ip.rs (make_cfg, make_ids, assert on fold_constants_ip results) define the pattern.
- "What is the risk?" — answered by evidence: blast radius is ip.rs only, fixpoint loop in optimize_program catches any missed cases in the next iteration.
- "Should we extend inline_const_calls too?" — answered by evidence: inline_const_calls already works correctly regardless of how const_results is populated.

## Open Questions

None.

## Next Steps

Run /fd-plan to create implementation plan from this decision.
