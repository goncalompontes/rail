# Plan: Phase 13 - Session Refactor + CLI + Full Coverage Tests with Fixtures

## Overview

Three deliverables in two waves: (1) refactor `Session` into a proper `CompilationUnit`
with bitflag-based stage selection, (2) build the `railc` CLI with clap and artifact-oriented
--emit` output, (3) end-to-end fixture tests with `.rail`/`.exrail` flat pairs.

## Decisions (from DISCUSS.md)

- D-01: `CompilationUnit` + `bitflags` crate for stage selection
- D-02: CLI follows rustc artifact model: `build --emit=...` not separate emit subcommand
- D-03: Flat `.rail`/`.exrail` fixture pairs in `tests/fixtures/`
- D-04: Two waves: Wave 1 = session refactor, Wave 2 (parallel) = CLI + fixtures

## Steps

### Wave 1 - Session Refactor (D-01)

#### Step 1 - Add `bitflags` dependency
**Files:** `bail-Core/Cargo.toml`
**Task:** Add `bitflags` to dependencies. Define `StageSet`:

```rust
use bitflags::bitflags;
bitflags! {
    pub struct StageSet: u8 {
        const PARSE      = 0b0000_0001;
        const RESOLVE    = 0b0000_0010;
        const TYPE_CHECK = 0b0000_0100;
        const LOWER_MIR  = 0b0000_1000;
        const OPTIMIZE   = 0b0001_0000;
        const CODEGEN    = 0b0010_0000;
    }
}
impl StageSet {
    pub const ALL: StageSet = StageSet::from_bits_truncate(0b0011_1111);
    pub const CHECK: StageSet = StageSet::from_bits_truncate(0b0000_0111);
    pub const EMIT_MIR: StageSet = StageSet::from_bits_truncate(0b0000_1111);
}
```

#### Step 2 - Create `CompilationUnit` module
**Files:** New `bail-Core/src/compilation/mod.rs`, New `rail-Core/src/compilation/unit.rs`
**Task:**
 - Move compile pipeline from `Session::compile()` into `CompilationUnit`
 - `CompilationUnit { source_dir: &Path, arena: &Bump, stages: StageSet }`
 - `run()` method executes stages conditionally based on `StageSet`
 - Per-stage error accumulation (check collects all errors, doesn't stop at first)
 - Each stage: `if self.stages.contains(StageSet::CODEGEN) { ... }`
 - `CompileOutput` and `CompileError` stay in `session.rs` for backward compatibility

#### Step 3 - Wire Session as thin wrapper
**Files:** `rail-Core/src/semantic/session.rs`
**Task:** `Session::compile()` delegates to `CompilationUnit::new(source_dir, arena).run()` with  StageSet::ALL. All existing consumers unchanged.

#### Step 4 - Research CLI dependencies + structure
**Files:** Research notes
**Task:** Research clap (derive vs builder API), ariadne diagnostic output to stderr, anyhow error handling. Determine `railc/src/main.rs` structure.

### Wave 2a - CLI Binary (parallel with Wave 2b, after Wave 1)

#### Step 5 - Add CLI dependencies
**Files:** `railc/Cargo.toml`
**Task:** Add `clap`, `anyhow`, `ariadne`, `rail-core`, `bumpalo`.

#### Step 6 - Create `railc/src/main.rs`
**Files:** New `railc/src/main.rs`
**Task:** Binary entry point with clap CLI:
```text
railc build [--emit=exrail|mir|hir] <file>
railc check <file>
```
- Parse CLI args
- Create `CompilationUnit` with appropriate StageSet
- Call `run()`, handle `CompileError`
- Print diagnostics to stderr via ariadne
- Output EXRAIL (or MIR/HIR debug) to stdout

#### Step 7 - Wire `--emit` artifact output
**Files:** `railc/src/main.rs`, `rail-Core/src/compilation/unit.rs`
**Task:** Map `--emit` flags to `StageSet`:
 - `--emit=exrail` -> `StageSet::ALL`, print `CompileOutput::exrail` to stdout
 - `--emit=mir` -> `StageSet::EMIT_MIR`, print MIR debug
 - `--emit=hir` -> `StageSet` up to `TYPE_CHECK`, print HIR debug
 - Default `--emit=exrail`

#### Step 8 - Wire diagnostics to stderr
**Files:** `railc/src/main.rs`
**Task:** On `CompileError`, use ariadne to format spans and print to stderr. Exit with non-zero code. On success, exit 0.

### Wave 2b - Fixture Tests (parallel with Wave 2a, after Wave 1)

#### Step 9 - Create fixture directory and first fixture
**Files:** New `bail-Core/tests/fixtures/blink.rail`, `bail-Core/tests/fixtures/blink.exrail`
**Task:** Create `tests/fixtures/` directory. First fixture `blink`:
```
// blink.rail — blinks a signal's headlight
startup {
    pin PB7 = output
    on PB7
    delay 1000
    off PB7
}
```
Expected EXRAIL output in `blink.exrail`.

#### Step 10 - Create fixture test runner
**Files:** `bail-Core/tests/codegen_test.rs`
**Task:** Replace the 14-line smoke test with auto-discovery:
 - Walk `tests/fixtures/` directory
 - Find all `.rail` + `.exrail` pairs
 - For each pair: parse rail, compile via CompilationUnit, assert output matches expected
 - Report: N fixtures passed, 0 failed

#### Step 11 - Add more fixtures
**Files:** `rail-Core/tests/fixtures/{turnout,signal,sensor,composite,procs}.{rail,exrail}`
**Task:** Add fixtures covering all MVP constructs:
 - `turnout`: throw/close intrinsics, pin turnout declaration
 - `signal`: red/amber/green signal aspects
 - `sensor`: sensor read and conditionals
 - `composite`: `new` expressions with composite types
 - `procs`: multiple procedures with calls

#### Step 12 - Add `include_str!()` snapshot tests
**Files:** `bail-Core/tests/codegen_test.rs`
**Task:** Add individual test functions using `include_str!()` for explicit snapshot visibility:
```rust
#[test]
fn blink_snapshot() {
    let expected = include_str!("fixtures/blink.exrail");
    let output = compile("fixtures/blink.rail");
    assert_eq!(output, expected);
}
```

## Dependency Graph

```
Wave 1:   1 (bitflags dep) - > 2 (CompilationUnit) -> 3 (Session wrapper)
                                                 |
          4 (research deps) ->--- (parallel after API stabilizes)
                                          |
Wave 2a:                                       5 (clap deps) -> 6 (main.rs) -> 7 (--emit) -> 8 (diag)
Wave 2b:                                       9 (fixtures) -> 10 (test runner) -> 11 (more) -> 12 (snap)
```

## New Files

| File | Purpose |
|-------|--------|
 `bail-Core/src/compilation/mod.rs` | CompilationUnit module root, re-exports |
 `rail-Core/src/compilation/unit.rs` | StageSet + CompilationUnit impl |
 `bailc/src/main.rs` | CLI binary entry point |
 `bail-Core/tests/fixtures/blink.rail` | First test fixture source |
 `bail-Core/tests/fixtures/blink.exrail` | Expected EXRAIL output |

## Modified Files

| File | Change |
|------|-------|
 `bail-Core/Cargo.toml` | Add `bitflags` |
 `railc/Cargo.toml` | Add `clap`, `anyhow`, `ariadne`, `bumpalo` |
 `rail-Core/src/semantic/session.rs` | Delegate to CompilationUnit |
 `rail-Core/src/lib.rs` | Add `pub mod compilation` |
 `rail-Core/tests/codegen_test.rs` | Fixture-based auto-discovery runner |

## Verification (after each step)
```bash
cargo build -p rail-core && cargo test -p rail-core && cargo clippy -p rail-core -- -D warnings
```
For CLI steps:
```bash
cargo build -p railc && cargo clippy -p railc -- -D warnings
```

## Rollback
- `git checkout -- rail-Core/src/compilation/` to remove the entire new module
- `git checkout -- railc/src/main.rs` to revert CLI changes