# Discussion: rustc-like interned types + dedicated error type + HIR

**Phase:** 2
**Date:** 2026-06-24
**Topic:** Refactoring the type checker data structures

## Preflight Evidence Used

- Tech stack: Rust edition 2024, bumpalo arena, lasso interner, chumsky parser, slotmap, ariadne
- Prior decisions loaded: D-01 through D-04 from Phase 1
- Questions suppressed by evidence: 2

## Decisions

D-01: **TyKind variants** — Int, Float, Bool, String, Unit, Unknown, FnDef, Composite(Spur) with `'tcx` lifetime, derives Debug, Clone, PartialEq.
D-02: **Interning strategy** — Full rustc pattern: TypeInterner with dedup table + intern_ty() + pointer equality for Ty<'tcx>.
D-03: **CompileError refactor** — enum CompileError { Resolution(ResolutionError), TypeCheck(TypeError) } with Display impls. Eliminate message: String.
D-04: **Scope** — 10 items: TyKind enum, TypeInterner dedup, TypeChecker rewrite to Ty, TypeErrorKind rewrite, CompileError enum, Display impls, ariadne diagnostics with spans/to_report, HIR creation with slotmap/indexmap IDs, pipeline wiring, tests.

## Answered Recommendations

RQ-01: TyKind variants — user chose recommended Int/Float/Bool/String/Unit/Unknown/FnDef/Composite
RQ-02: Interning strategy — user said "same approach as rustc" (dedup + intern_ty)
RQ-03: CompileError refactor — user chose recommended enum approach
RQ-04: Scope — user added ariadne diagnostics and HIR to the proposed scope

## Suppressed Questions

- "What are the acceptance criteria?" — already in FEATURE.md
- "What is the current state of Phase 1?" — STATE.md shows verified

## Open Questions

None.

## Next Steps

Run /fd-plan to create implementation plan from these decisions.
