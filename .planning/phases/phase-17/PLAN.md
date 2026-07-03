# Plan: Fill test coverage gaps

**Phase:** 17
**Status:** confirmed

## Decision Trace

| Gap | Wave |
|-----|------|
| Parser: no @intrinsic annotation tests | 1 |
| MIR: no intrinsic end-to-end test | 2 |
| DCE: no pure intrinsic elimination test | 3 |
| No full-pipeline end-to-end tests | 4 |
| No sub-pipeline tests | 5 |
| Startup optimization untested | 6a |
| Pretty printer: no @intrinsic roundtrip | 6b |

## Overview

Fill test coverage gaps across 7 waves. ~28 new tests across 5 files. All additive.

## Waves

### Wave 1 — Parser @intrinsic annotation tests
File: rail-core/src/parser/program.rs
6 tests: annotated proc, no-params, no-pub, query type, empty name, without annotation.

### Wave 2 — MIR intrinsic end-to-end
File: rail-core/src/optimizer/mir.rs
4 tests: pin_on via Op::Intrinsic, wait via Op::Intrinsic, skip-body, verify passes.

### Wave 3 — DCE pure intrinsic elimination
File: rail-core/src/optimizer/passes/dce.rs
3 tests: side-effecting preserved, pure eliminated, used result preserved.

### Wave 4 — Full-pipeline end-to-end (Session::compile)
File: rail-core/src/semantic/session.rs
7 tests: empty, proc, binding+calls, composite init, unresolved name, type mismatch, parse error.

### Wave 5 — Sub-pipeline end-to-end (source to MIR)
File: rail-core/src/optimizer/mir.rs
5 tests: source to MIR, with proc, optimized MIR, with intrinsic, optimized intrinsic.

### Wave 6a — Startup optimization test
File: rail-core/src/optimizer/mir.rs
1 test.

### Wave 6b — Pretty printer @intrinsic roundtrip
File: rail-core/src/pretty/mod.rs
2 tests.

### Wave 7 — Final verification
cargo test --workspace && cargo clippy --workspace -- -D warnings && cargo build -p railc

## Files changed
rail-core/src/parser/program.rs (1)
rail-core/src/optimizer/mir.rs (2, 5, 6a)
rail-core/src/optimizer/passes/dce.rs (3)
rail-core/src/semantic/session.rs (4)
rail-core/src/pretty/mod.rs (6b)

## Verification Gates
1. cargo test -p rail-core — all tests pass
2. cargo clippy -p rail-core -- -D warnings — clean
3. cargo build -p railc — builds
