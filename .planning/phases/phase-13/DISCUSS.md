# Discussion: session refactor + CLI + full coverage tests with fixtures

**Phase:** 13
**Date:** 2026-06-25
**Topic:** CompilationUnit refactor, CLI architecture, test fixture design

## Preflight Evidence Used

- Tech stack: Rust edition 2024, bumpalo, lasso, slotmap, chumsky, ariadne, logos
- Prior decisions loaded: D-01 through D-12 from phases 1-12
- Questions suppressed by evidence: 8

## Decisions

D-01: **Pipeline API** — `CompilationUnit` with `bitflags` crate for stage selection. Named profiles: `ALL` (build), `CHECK` (parse+resolve+type_check), `EMIT_MIR` (up to MIR lowering). StageSet is a u8 bitflag. `CompilationUnit { source_dir, arena, stages }` with `run()` method. Session becomes a thin wrapper for backward compat.

D-02: **CLI subcommands** — Rustc artifact model: `railc build --emit=mir --emit=exrail file.rail`. Single `build` subcommand with `--emit` flags controlling output artifacts. `check` subcommand for type-check only (runs Stage::CHECK). No separate `emit` subcommand.

D-03: **Test fixtures** — Flat `.rail`/`.exrail` pairs in `rail-core/tests/fixtures/`. Auto-discovered by walking the directory. Adding a fixture = dropping two files. `include_str!()` for individual test functions where snapshot visibility is needed.

D-04: **Wave ordering** — Two waves: Wave 1 = session refactor (stabilize CompilationUnit API). Wave 2 (parallel) = CLI binary + fixture tests.

## Answered Recommendations

RQ-01: Compile pipeline API design — builder, bitflag, enum list, or closures?
  Recommendation: Option B (bitflag). Zero new deps (can hand-roll, but user chose to use the `bitflags` crate). Named profiles: ALL, CHECK, EMIT_MIR.
  User choice: "Use bitflags crate + stage set approach (Option B)"
  Rationale: Pragmatic for 6-stage pipeline, maps directly to CLI subcommands.
  Asked by: discusser, Stage: discuss, Timestamp: 2026-06-25

RQ-02: CLI emit subcommand — separate `emit`, separate binaries, or `--emit` on build?
  Recommendation: Option A (single `emit` with `--stage` flag).
  User choice: "Build process should produce artifacts naturally, like rustc — `build --emit=...`"
  Rationale: Rustc-style artifact production. `--emit` controls output artifacts on build. Not a separate subcommand.
  Asked by: discusser, Stage: discuss, Timestamp: 2026-06-25

RQ-03: Test fixtures — directory-per-fixture, flat pairs, or inline?
  Recommendation: Option B (flat `.rail`/`.exrail` pairs with auto-discovery).
  User choice: "Flat pairs"
  Rationale: Minimal boilerplate — adding a fixture is dropping two files. Matches Rust compiler's tests/ui/ convention.
  Asked by: discusser, Stage: discuss, Timestamp: 2026-06-25

RQ-04: Wave ordering — sequential, two-wave, or all parallel?
  Recommendation: Option B (two-wave: session refactor first, CLI + fixtures parallel after).
  User choice: "Two-wave"
  Rationale: Session API must stabilize first. CLI and fixtures have zero cross-dependency.
  Asked by: discusser, Stage: discuss, Timestamp: 2026-06-25

## Suppressed Questions

- "What is the current Session structure?" → answered by: unit struct, 165-line `compile()` with 6 hardcoded stages
- "Does railc have a main.rs?" → answered by: no, only `lib.rs` with placeholder `add()` function
- "Does railc have dependencies?" → answered by: `Cargo.toml` has zero dependencies
- "Are there existing fixture tests?" → answered by: no, only one integration test (14-line smoke test)
- "What tests exist?" → answered by: 320 unit tests in `#[cfg(test)] mod tests` blocks
- "What does CompileOutput hold?" → answered by: program, modules, resolutions, typed_defs, hir, exrail
- "Does CompilationUnit module exist?" → answered by: no
- "What's the ordering constraint?" → answered by: session API must stabilize before CLI and tests

## Open Questions

None.

## Next Steps

Run /fd-plan to create an implementation plan from these 4 decisions.
