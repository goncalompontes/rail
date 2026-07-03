# Plan: Testing infrastructure — snapshot, property, fixture, pipeline tests

**Phase:** 18
**Status:** confirmed

## Research Sources
Prior research on insta, proptest, test-case, cargo-llvm-cov, rustc compiletest.

## Waves

### Wave 1 — Dev-dependencies + directory structure
File: rail-core/Cargo.toml
Add dev-deps: insta, proptest, proptest-derive, test-case
Create dirs: tests/fixtures/, tests/regression/, tests/crashes/
Add *.snap.new to .gitignore

### Wave 2 — Snapshot tests with insta
MIR Display output, AST pretty-print, error diagnostics
CI: INSTA_UPDATE=no

### Wave 3 — Property-based tests with proptest
IntrinsicKind fuzz, parser invariants, roundtrip
CI: PROPTEST_CASES=1000

### Wave 4 — Fixture-based multi-mode test runner
TestMode enum: Check, Mir, Codegen, Opt
Discover .rail files, insta snapshots per mode

### Wave 5 — Regression + crash catalogs
Bug reproducers with commit refs, known ICE inputs

### Wave 6 — CI upgrade with coverage
cargo-llvm-cov --fail-under-lines 80
INSTA_UPDATE=no, PROPTEST_CASES=1000

## Files changed
rail-core/Cargo.toml, .gitignore, .github/workflows/ci.yml
rail-core/tests/ (new files), .codebase/TESTING.md

## Verification Gates
1. cargo test --workspace
2. cargo clippy --workspace -- -D warnings
3. cargo llvm-cov
4. cargo build -p railc
