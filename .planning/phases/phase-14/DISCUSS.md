# Discussion: Improve diagnostic quality

**Phase:** 14
**Date:** 2026-06-26T20:10:00Z
**Topic:** Improve diagnostic quality — thread spans and context through all compiler stages

## Preflight Evidence Used

- Tech stack: Rust (edition 2024, nightly), chumsky (parser, SimpleSpan), ariadne (available but not used)
- Prior decisions loaded: Phase 13 decisions (codebase refactor)
- Questions suppressed by evidence: 0

## Decisions

D-01: **Scope** — All-at-once. Thread spans through ALL 6 compiler stages in one pass: Lexer, Parser (preserve structure at boundary), Resolution (add span field), Type Checker (fix 27 zero-span sites), HIR (add span fields to HirExpr/HirStmt/HirBlock), MIR Lowering (add span to LowerError), Optimization (add span to OptimizeError). Also includes NodeId→SpanMap creation and multi-error pipeline.

D-02: **Rendering Approach** — Ariadne in `railc` CLI only. Each error type implements a `to_report()` method that produces an `ariadne::Report`. No custom DiagnosticBuilder abstraction. `rail-core` library stays clean of rendering dependencies.

D-03: **Acceptance Criteria** — 8 verifiable gates: (1) all tests pass, (2) clippy clean, (3) every error carries a meaningful span (no 0..0), (4) NodeId→Span map exists, (5) parser errors preserve structured span info at boundary, (6) HIR nodes carry spans, (7) CLI renders source snippets with ariadne, (8) pipeline collects multiple errors instead of first-only.

D-04: **Out of Scope** — Error codes, warnings infrastructure, LSP/IDE output, multi-file error navigation ALL excluded. Error recovery/continuation parsing and autofix/suggestions KEPT in scope.

## Answered Recommendations

RQ-01: Which compiler stages to prioritize? — D-01: All 6 stages including HIR/MIR.
RQ-02: Diagnostic rendering approach? — D-02: ariadne in CLI, to_report() methods.
RQ-03: Acceptance criteria? — D-03: 8 gates (tests, spans, SpanMap, HIR, CLI, multi-error).
RQ-04: Out of scope? — D-04: 4 exclusions, recovery and autofix kept in scope.

## Suppressed Questions

None.

## Open Questions

None.

## Next Steps

Run `/fd-plan` to create an implementation plan from these decisions.
