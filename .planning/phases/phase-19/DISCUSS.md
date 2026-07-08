# Discussion: E2E Compilation Tests from Real EXRAIL Examples

**Phase:** 19
**Date:** 2026-07-04
**Topic:** E2E Compilation Tests from Real EXRAIL Examples

## Preflight Evidence Used

- Tech stack: Rust nightly 2024, Cargo workspace (rail-core + railc)
- Full 6-phase pipeline works: parse → prelude → resolve → type-check → lower → codegen
- 3 existing integration tests in tests/intrinsic_smoke.rs
- 4 empty test suite directories (suite_snapshot, suite_regression, suite_crashes, suite_property)
- Research directory contains: myAutomation.example.h (80 lines), EXRAIL spec docs, full DCC-EX C++ source
- Zero .rail files exist in the repo
- Workflow class: explore

## Decisions

### D-01: Scope Boundaries
In scope: 
- Scrape 6 known DCC-EX EXRAIL web pages + search GitHub for real-world myAutomation.h files
- Convert a curated representative subset to equivalent Rail programs
- Compile via Session::compile() and verify EXRAIL output
- Manual pass reviewing output for logic equivalence
- Known-failure/compatibility tests for unimplemented language features
Out of scope: hardware testing, full-site scraping, every EXRAIL command variant

### D-02: Source Collection Strategy
- Build a GitHub search-based discovery tool to find and download real-world myAutomation.h files
- Collect a large pool (dozens of candidates)
- Manually curate 10–20 files covering varied layout patterns
- 6 known DCC-EX web pages from research are sufficient

### D-03: EXRAIL-to-Rail Mapping Rules
- Devices are composite types with methods: not `throw(5)` but `servo.throw()`
- AUTOSTART → `pub proc main()` entry point
- Named sequences: unnamed EXRAIL sequences get generated names
- Sensor conditions → Sensor methods (sensor.wait_active())
- Global intrinsics: DELAY, POWERON, POWEROFF, SENDLOCO, FOLLOW
- Layout declarations (ALIAS) → composite type declarations (deferred)
- Conditions → composite methods (signal.is_red()), integrate with if-expressions when implemented
- State machine syntax where sequences have clear state transitions

### D-04: Verification Strategy
- Layer 1 (automated, CI): Structural assertions on generated ExrailProgram. Known-failure tests assert compilation errors.
- Layer 2 (manual): Logic equivalence review — does the generated program DO the same thing as the original? State machines compile differently than flat sequences, so focus on behavior not structure.
- Verifier not needed as separate step (already in pipeline).

### D-05: Acceptance Criteria
- (A) GitHub scraper/discovery tool built and collected candidate pool
- (B) Curated set of 10–20 real-world examples selected
- (C) Each example has equivalent Rail program
- (D) Working tests compile and pass structural assertions
- (E) Compatibility target set: full tests written "as if everything compiles", forming a progress tracker for feature development
- (F) Manual pass completed for logic equivalence
- (G) cargo test + cargo clippy passes
- (H) New tests/e2e/ directory created

### D-06: Implementation Phasing
- Wave 1: Test infrastructure (tests/e2e/, helpers, working test set + compatibility target set)
- Wave 2: First example (myAutomation.example.h shuttle) using current prelude + compatibility target with composite syntax
- Wave 3: GitHub scraper to gather more examples
- Wave 4: Stdlib composites (Turnout, Servo, Sensor, Signal, Loco with methods)
- Wave 5: Bulk conversion of curated examples + manual review

## Next Steps

Run /fd-plan to create execution plan from these decisions.
