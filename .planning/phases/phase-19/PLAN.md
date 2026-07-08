# Plan: E2E Compilation Tests from Real EXRAIL Examples

**Phase:** 19
**Status:** planned
**Workflow:** explore

## Overview

Create E2E compilation tests that scrape real-world EXRAIL examples (from DCC-EX website and GitHub), convert them to equivalent Rail programs, compile them via the full 6-phase pipeline, and verify the generated EXRAIL output. Includes both automated structural assertions and manual logic-equivalence review. Compatibility target tests track progress toward full language support via a structured error catalog of unimplemented features.

## Requirements

- Collect a pool of real-world myAutomation.h files from GitHub and DCC-EX documentation
- Convert a curated subset (10–20 examples) to equivalent Rail programs
- Working tests: structural assertions on generated ExrailProgram, run by `cargo test`
- Compatibility target tests: full intended composite syntax "as if everything compiles", capturing compilation errors into a structured error catalog
- Manual logic-equivalence pass on generated output
- `cargo test` + `cargo clippy` must pass

## Architecture Changes

- New: `rail-core/tests/e2e/` — E2E test directory
- New: `rail-core/tests/e2e/mod.rs` — module declarations
- New: `rail-core/tests/e2e/helpers.rs` — shared test helpers (compile_rail, assert_exrail_contains, assert_exrail_sequence)
- New: `rail-core/tests/e2e/working/` — working tests (run by default)
- New: `rail-core/tests/e2e/compatibility/` — compatibility target tests (feature-gated)
- New: `rail-core/tests/e2e/compatibility/error_catalog.md` — structured error catalog output from Wave 4
- New: `scripts/scrape_myautomation.rs` — GitHub scraper for myAutomation.h files

## Implementation Steps

### Wave 1 — Test Infrastructure
**Files**: `rail-core/tests/e2e/mod.rs` (new), `rail-core/tests/e2e/helpers.rs` (new), `rail-core/tests/e2e/working.rs` (new), `rail-core/tests/e2e/compatibility.rs` (new)
**Task**: Create the E2E test directory structure with shared helpers, a working test set (default, run by `cargo test`), and a compatibility target set (separate, feature-gated).
**Helper functions**: `compile_rail()` — compiles Rail source via Session::compile() and returns the ExrailProgram. `assert_exrail_contains()` — asserts the generated program contains expected commands/patterns. `assert_exrail_sequence()` — asserts a named sequence matches expected commands.
**Trace**: D-05 (acceptance criteria H), D-04 (verification layer 1)
**Verify**: `cargo test` passes, `cargo clippy` clean

### Wave 2 — First Example: Shuttle
**Files**: `rail-core/tests/e2e/working/shuttle.rs` (new), `rail-core/tests/e2e/compatibility/shuttle_compat.rs` (new)
**Task**: Convert myAutomation.example.h SEQUENCE(1) shuttle to Rail using current prelude (working test). Write the same shuttle using intended composite syntax with assumed-existing types (compatibility target) — this does not require Wave 4 stdlib types to be implemented, as the compatibility target captures compilation errors.
**Commands exercised**: THROW, CLOSE, FWD, REV, STOP, AT, DELAY, FON, FOFF, FOLLOW, WAIT
**Trace**: D-03 (mapping rules), D-05-C/D/E
**Verify**: Working test passes, compatibility target produces structured compilation errors (no silent failures)

### Wave 3 — GitHub Scraper
**Files**: `scripts/scrape_myautomation.rs` (new)
**Task**: Build a tool that searches GitHub for myAutomation.h file content (using gh_grep or octocrab), downloads matching files, deduplicates them, and categorizes by pattern/size/complexity. Outputs a curated list for Wave 5.
**Trace**: D-02 (source collection)
**Verify**: Tool runs, collects files, outputs categorized list

### Wave 4 — Compatibility Error Discovery
**Files**: `rail-core/tests/e2e/compatibility/shuttle_compat.rs` (existing, extended), `rail-core/tests/e2e/compatibility/error_catalog.md` (new)
**Task**: Write compatibility target tests using the *intended* Rail composite syntax (Turnout, Sensor, Signal, Loco types with their expected methods) as if the types already exist. These tests will not compile — the goal is to attempt compilation via `cargo test --features e2e-compat` and capture all compilation errors. Organize the errors into a structured **error catalog** (`error_catalog.md`) that lists which features are missing or unimplemented, categorized by type and method.
**Error catalog format**: Markdown table or nested list with columns for Type, Method, Error Message, and Root Cause (e.g., "type not found", "method not implemented", "syntax not supported").
**Approach**: "Assume Everything Is Implemented" — write tests as if stdlib composites exist, then let the compiler reveal the gaps.
**Trace**: D-03 (device-oriented mapping — captures current gap)
**Verify**: `cargo test --features e2e-compat` produces compilation errors, error catalog is populated with structured entries, no silent failures

### Wave 5 — Bulk Conversion + Manual Review
**Files**: `rail-core/tests/e2e/working/*.rs` (new 8-18 files), `rail-core/tests/e2e/compatibility/*.rs` (new 8-18 files)
**Task**: Convert 8-18 additional curated EXRAIL examples from the scraped pool to Rail programs. Write working tests for commands supported by current codegen. Write compatibility target tests for full intended composite syntax, expanding the error catalog with new findings. Manual pass: compare generated C++ output against original examples for logic equivalence. Document review notes.
**Trace**: D-01, D-05 (all criteria), D-04 (layer 2)
**Verify**: `cargo test` passes, `cargo clippy` clean, review notes committed, error catalog updated

## Success Criteria

- [ ] (A) GitHub scraper tool built and collected candidate pool
- [ ] (B) Curated set of 10–20 real-world examples selected
- [ ] (C) Each example has equivalent Rail program
- [ ] (D) Working tests compile and pass structural assertions
- [ ] (E) Compatibility target tests written "as if everything compiles"
- [ ] (E1) Error catalog compiled for unimplemented composite types
- [ ] (E2) Compatibility targets produce structured compilation errors (no silent failures)
- [ ] (F) Manual pass completed for logic equivalence
- [ ] (G) `cargo test` + `cargo clippy` passes
- [ ] (H) New `tests/e2e/` directory created

## Test Plan

| Layer | Type | What | Who |
|-------|------|------|-----|
| 1 | Automated | Structural assertions on ExrailProgram | CI / cargo test |
| 1 (compat) | Automated (gated) | Compatibility target error discovery | Feature-gated test run |
| 2 | Manual | Logic equivalence review | Developer |

Working tests run by default in `cargo test`. Compatibility tests run via feature flag (e.g., `cargo test --features e2e-compat`). Compatibility failures are expected and are captured in the error catalog.

## Rollback Plan

All changes are additive (new tests, new modules, new scripts). No existing code is modified. Rollback: delete the new files/directories: `rail-core/tests/e2e/`, `scripts/scrape_myautomation.rs`.

## Dependencies

- Wave 1 must precede all others (test infrastructure)
- Wave 3 must precede Wave 5 (example pool)
- Waves 2, 3, and 4 can run in parallel

## Dependency Graph

```
Wave 1 (infra)
 ├─► Wave 2 (shuttle) ── depends on Wave 1
 ├─► Wave 3 (scraper) ── independent of Waves 1,2,4
 ├─► Wave 4 (error discovery) ── depends on Wave 1
 └─► Wave 5 (bulk) ── depends on Wave 1, Wave 3, Wave 4
```
