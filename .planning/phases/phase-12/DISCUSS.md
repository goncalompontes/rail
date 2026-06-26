# Discussion: EXRAIL backend code-gen + annotation system for intrinsics/stdlib

**Phase:** 12
**Date:** 2026-06-25
**Topic:** Codegen backend architecture and intrinsic annotation design

## Preflight Evidence Used

- Tech stack: Rust edition 2024, bumpalo arena, lasso interner, slotmap, chumsky parser, ariadne
- Prior decisions loaded: D-01 through D-11 from phases 1-11
- Questions suppressed by evidence: 4

## Decisions

D-01: **EXRAIL internal representation** — Use EXRAIL AST types + pretty-printer approach (Option B). Define `ExrailProgram`, `ExrailBlock`, `ExrailStmt` types mirroring EXRAIL language structure, lower optimized MIR into this AST, then pretty-print to text. Not a string builder and not template-based.

D-02: **Intrinsic annotation system** — Attribute-based, inspired by rustc's `#[rustc_intrinsic]` pattern. Use `#[intrinsic("exrail_command")]` attribute on proc declarations to mark built-in operations (pin ON/OFF, delay, sensor reads, DCC ops). Requires proc-macro infrastructure in the parser. Preferred over registry-map or raw-match approaches for formal clarity and rustc compatibility.

D-03: **MVP scope** — Startup blocks + intrinsic calls + bindings + composites. State machines (actors) deferred to a follow-up phase. Covers the key layers: entrypoint (startup), pin config (bindings), GPIO device setup (composites).

D-04: **Testing strategy** — All three levels: structural AST equality tests (fast dev feedback), snapshot tests (human-readable output in PR review), integration tests (full pipeline in CI).

D-05: **Lowering architecture** — Recursive lowering functions matching the existing `MirLower` pattern. One function per construct (`lower_startup`, `lower_intrinsic`, `lower_binding`, `lower_composite`, `lower_proc`). Top-level `lower_program` orchestrates. State machine lowering is acknowledged as non-trivial and may require a hybrid visitor/recursive approach when implemented in a follow-up phase.

## Answered Recommendations

RQ-01: EXRAIL output format — string writer, EXRAIL AST, or template-based?
  Recommendation: EXRAIL AST types + pretty-printer.
  User choice: "EXRAIL AST types + pretty-printer"
  Rationale: Structural testability, composable emission, future-proof for intrinsics.
  Asked by: discusser, Stage: discuss, Timestamp: 2026-06-25

RQ-02: Intrinsic annotation — attribute-based, registry map, or raw match?
  Recommendation: Registry map + match dispatch (simpler, no proc-macro deps).
  User choice: "Attribute-based (rustc-inspired)"
  Rationale: Rustc compatibility, formal clarity. Tradeoff: requires proc-macro infrastructure.
  Asked by: discusser, Stage: discuss, Timestamp: 2026-06-25

RQ-03: MVP scope — startup only, +bindings, +composites, or full?
  Recommendation: Startup + intrinsics + bindings + composites.
  User choice: "Startup + intrinsics + bindings + composites"
  Rationale: Covers entrypoint, pin config, and GPIO device init. State machines deferred.
  Asked by: discusser, Stage: discuss, Timestamp: 2026-06-25

RQ-04: Testing strategy — structural, snapshot, integration, or all?
  Recommendation: All three levels.
  User choice: "All three (structural AST + snapshot + integration)"
  Rationale: Structural for dev feedback, snapshots for PR review, integration for CI.
  Asked by: discusser, Stage: discuss, Timestamp: 2026-06-25

RQ-05: Lowering architecture — visitor, recursive, or monolithic?
  Recommendation: Recursive lowering functions (matching MirLower pattern).
  User choice: "Either visitor or recursive — both viable; state machine nuance prevents direct mapping"
  Rationale: Both approaches work for basic cases; state machine lowering may need a hybrid approach when implemented.
  Asked by: discusser, Stage: discuss, Timestamp: 2026-06-25

## Suppressed Questions

- "What MIR ops survive after Phase 11?" → answered by: MirProgram has all Op::Call inlined. Only Op::MethodCall, Binary, Unary, Copy, Field, MakeComposite remain. All Value::Temp resolved to Value::Const.
- "What EXRAIL commands exist?" → answered by: EXRAIL has ~150 commands. MVP subset: ON, OFF, DELAY, SENSOR, TURNOUT, SIGNAL, GPIO, DCC.
- "Does EXRAIL have runtime call/return?" → answered by: No — only CALL(id)/RETURN for SEQUENCE blocks. Phase 11 inlining resolves all proc calls.
- "What is the compiler pipeline position?" → answered by: Terminal stage — codegen consumes optimized MirProgram, produces EXRAIL text.

## Open Questions

None.

## Next Steps

Run /fd-plan to create an implementation plan from these 5 decisions.
