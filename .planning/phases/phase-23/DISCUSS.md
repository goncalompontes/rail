# Discussion: Full Pipeline Integration

**Phase:** 23
**Date:** 2026-07-11T15:40:00Z
**Topic:** Full Pipeline Integration — wiring recode pipeline stages together end-to-end

## Preflight Evidence Used

- Tech stack: Rust (nightly 2024 edition), cargo workspace (rail-core + railc), chumsky parser, bumpalo arena
- Prior decisions loaded: Yes — ultrawork report (REPORT.md, FIX_DECISIONS.md) mapped all integration gaps
- Questions suppressed by evidence: 7
- codegraph status: installed, indexed (stale — re-indexed during ultrawork)

## Decisions

D-01: **RecodeOutput type** — Full bundle struct containing Env, TcSnapshot, HirProgram (post-optimization), AllocationResult, and ExrailProgram. Mirrors the old pipeline's CompileOutput philosophy of exposing intermediates for debugging. (Asked as RQ-01, answered by user)

D-02: **HardwareConfig parameter** — Required (non-optional) parameter to `compile()`. The caller must always provide a hardware configuration. The old pipeline doesn't use HW config but the recode pipeline's allocate pass requires it. (Asked as RQ-02, answered by user)

D-03: **Error handling** — New `RecodeError` enum with 3 variants: `Diagnostics(Vec<Diagnostic>)`, `CompileErrors(Vec<CompileError>)`, `LowerErrors(Vec<LowerError>)`. Matches the old pipeline's `CompileError` per-stage pattern. `From<CompileError>` and `From<LowerError>` for `Diagnostic` already exist from ultrawork fixes. (Asked as RQ-03, answered by user)

D-04: **CLI integration** — Separate `railc-recode` binary (not a `--recode` flag). Recode pipeline gets its own binary alongside `railc`, keeping the pipelines fully isolated during development and testing. (Asked as RQ-04, answered by user)

D-05: **Acceptance criteria** — Two-fold verification: (1) Write an integration test that compiles a `.rail` file through the recode pipeline and asserts expected EXRAIL output. (2) Pipe an existing e2e test through the recode path as a pass-through verification. (Asked as RQ-05, answered by user)

## Answered Recommendations

RQ-01: What should RecodeSession::compile() produce as its output type?
  Recommendation: Full RecodeOutput bundle (Env, TcSnapshot, HirProgram, AllocationResult, ExrailProgram)
  User choice: Approved (with note: "not sure what exactly this should be, just want to wire the pipeline")
  Rationale: Old pipeline's CompileOutput exposes everything for debugging — recode should match
  Asked by: discusser
  Stage: discuss
  Timestamp: 2026-07-11T15:35:00Z

RQ-02: How should HardwareConfig be provided to the compiler?
  Recommendation: Optional parameter (Option<HardwareConfig>), with None = empty/default config
  User choice: MODIFIED — Required (non-optional) HardwareConfig parameter
  Rationale: User said a hardware config is always needed to compile, like Rust always needs a config
  Asked by: discusser
  Stage: discuss
  Timestamp: 2026-07-11T15:36:00Z

RQ-03: How should the three error types be unified?
  Recommendation: New RecodeError enum with 3 variants (Diagnostics, CompileErrors, LowerErrors)
  User choice: Approved
  Rationale: Matches old pipeline pattern, preserves structural error info for ariadne rendering
  Asked by: discusser
  Stage: discuss
  Timestamp: 2026-07-11T15:37:00Z

RQ-04: How should the CLI expose the recode pipeline?
  Recommendation: --recode flag on existing railc binary
  User choice: MODIFIED — Separate railc-recode binary
  Rationale: User wants full isolation between old and new pipelines during development
  Asked by: discusser
  Stage: discuss
  Timestamp: 2026-07-11T15:38:00Z

RQ-05: How will we verify the integration is done?
  Recommendation: Integration test + existing e2e test pass-through
  User choice: Approved
  Rationale: Automated CI verification, reuses existing e2e tests for baseline confidence
  Asked by: discusser
  Stage: discuss
  Timestamp: 2026-07-11T15:39:00Z

## Suppressed Questions

- "What does the old pipeline's compile function look like?" → answered by: codebase exploration of semantic/session.rs
- "Does a RecodeSession or compile() entry point exist?" → answered by: recode/mod.rs has no compile module
- "Does the CLI use the recode pipeline?" → answered by: railc/src/main.rs uses semantic::session exclusively
- "What error types exist in recode?" → answered by: recode/error.rs — CompileError, LowerError, LowerErrorKind
- "Does HardwareConfig have a default?" → answered by: recode/hw/config.rs — no Default impl, fields use serde(default)
- "Is there a RecodeOutput type?" → answered by: no — would need to be created
- "Are From<CompileError> and From<LowerError> for Diagnostic implemented?" → answered by: diagnostic.rs lines 48-66 — yes, from ultrawork fixes

## Open Questions

None — all required topics covered.

## Next Steps

The workflow class is `standard`. Next step is `/fd-plan` to create the implementation plan from these 5 decisions.
