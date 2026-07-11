# Discussion: Full codebase refactor

**Phase:** 13
**Date:** 2026-06-26T20:10:00Z
**Topic:** Full codebase refactor — improve readability, organization, and cohesion

## Preflight Evidence Used

- Tech stack: Rust (edition 2024, nightly), lasso, logos, chumsky, bumpalo, slotmap
- Prior decisions loaded: 13 decisions from prior attempt (lost after revert to clean HEAD)
- Questions suppressed by evidence: 1

## Decisions

D-01: **Scope** — Confirmed all 7 priority areas: (1) Function Decomposition — split files exceeding 800 lines (type_check.rs 1968, mir.rs 1535, pretty.rs 1360, fold.rs 1203, resolution.rs 957), (2) Code Deduplication — extract repeated patterns, (3) Naming — improve identifier/module clarity, (4) Module Organization — rationalize file layout, (5) Free Function Consolidation — group related functions, (6) Error Types — centralize inline error types, (7) Public API Cleanup — audit visibility/docs/re-exports in lib.rs.
D-02: **Priority Order** — Highest-complexity-first, module-by-module: Wave 1=type_check.rs, 2=resolution.rs, 3=mir.rs, 4=optimizer/passes/, 5=pretty.rs, 6=parser/, 7=ast.rs, 8=lexer.rs, 9=interner+lib+unit. All 7 priority areas applied per module before moving on.
D-03: **Acceptance Criteria** — 7 gates per wave: (1) all 252+ tests pass, (2) clippy --all-targets -- -D warnings passes clean, (3) cargo build succeeds zero warnings, (4) no refactored file exceeds 800 lines (target 200-400), (5) no new pub items added (helpers stay pub(crate) or private), (6) rustdoc on all new pub items, (7) no behavior change (EXRAIL output matches pre-refactor).
D-04: **Out of Scope** — 9 exclusions: (1) no behavior changes, (2) no architecture redesign, (3) no new features, (4) no test restructuring, (5) no dependency changes, (6) no module renaming in lib.rs, (7) no formatting crusade beyond cargo fmt, (8) no doc overhaul, (9) no railc CLI refactoring. Exclusion #10 (no performance tuning) relaxed — performance improvements arising naturally from structural cleanup are acceptable.
D-05: **Risks** — 8 risks acknowledged with mitigations: (1) type_check.rs highest risk — extract 1 group at a time, compile after each, (2) resolution.rs moderate risk — do immediately after type_check, (3) mir.rs — examine type/lowering split feasibility, (4) fold.rs — check for dead code, (5) pretty.rs low risk, (6) inline test migration critical — move tests with extracted functions, (7) commit after each wave, (8) rename first then restructure. Incremental compile/test discipline throughout.

## Answered Recommendations

RQ-01: Which areas of rail-core/src should be refactored? — D-01: All 7 priority areas.
RQ-02: What order should refactoring waves proceed in? — D-02: Highest-complexity-first module-by-module.
RQ-03: Acceptance criteria per wave? — D-03: 7 gates (tests, clippy, size, API, docs, behavior).
RQ-04: What is out of scope? — D-04: 9 exclusions + relaxed perf tuning.
RQ-05: What risks exist? — D-05: 8 risks with mitigations.

## Suppressed Questions

- "Is this task user-facing?" — answered by: exploration evidence — rail-core is a compiler library, no UI component. Workflow class: standard.

## Open Questions

None.

## Next Steps

Run `/fd-plan` to create a 9-wave implementation plan from these decisions.
