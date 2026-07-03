# Plan: Fix deep test coverage gaps

**Phase:** 19
**Status:** confirmed

## Decision Trace
D-01: All modules below 95% coverage targeted in one phase.

## Coverage Baseline: 87.90% overall, 12 modules below 95%

## Waves

### Wave 1 — Zero-percent modules: diagnostic.rs + error.rs
Unit tests for every TypeErrorKind variant Display output and every Diagnostic From impl. ~15 tests.

### Wave 2 — type_builder.rs
TypeInterner intern dedup, TyKind::Display for all variants. ~10 tests.

### Wave 3 — optimizer/types.rs MIR Display impls
Snapshot tests for Value, Op (7 variants), Instruction, Terminator (3), BasicBlock, Cfg, MirProgram Display. ~15 tests.

### Wave 4 — passes/visit.rs + pretty/stmt.rs
Proptest for walk_operands with random Ops. Unit tests for stmt pretty-printer. ~10 tests.

### Wave 5 — import_loader.rs + resolver.rs
import_loader error paths, resolver import edge cases, circular import detection. ~15 tests.

### Wave 6 — session.rs + railc CLI
Session::compile error paths, CLI arg parsing and rendering. ~10 tests.

### Wave 7 — Final verification
cargo test, clippy, cargo llvm-cov --fail-under-lines 95, build.

## Verification Gates
1. cargo test --workspace
2. cargo clippy --workspace -- -D warnings
3. cargo llvm-cov --fail-under-lines 95
4. cargo build -p railc
