# Testing

## Framework

**Rust built-in `#[test]`** — no external test frameworks, no test harness replacements. No dev-dependencies declared in any `Cargo.toml` in the workspace.

## Test Count

**476 total tests: 470 pass, 6 deliberately ignored.**

| Test Suite | Run | Pass | Ignore | Source |
|-----------|-----|------|--------|--------|
| `rail-core` lib tests | 451 | 445 | 6 | `src/*.rs` (co-located `#[cfg(test)] mod tests`) |
| `e2e` (integration) | 21 | 21 | 0 | `tests/e2e/working.rs` |
| `intrinsic_smoke` (integration) | 3 | 3 | 0 | `tests/intrinsic_smoke.rs` |
| `railc` lib tests | 1 | 1 | 0 | `railc/src/lib.rs` |
| `e2e-compat` (integration, feature-gated) | 1 | 0 | 1 | `tests/e2e/compatibility.rs` (behind `cfg(feature = "e2e-compat")`) |
| `railc` main tests | 0 | 0 | 0 | `railc/src/main.rs` |

### 6 Ignored Tests — Feature Gaps

All 6 ignored tests are for parser features not yet implemented:

| Test | Reason |
|------|--------|
| `optimizer::mir::tests::test_mir_if_diamond` | if-expression parser not implemented yet |
| `semantic::checker::tests::test_if_bool_then_int_else_int` | If-expressions not yet supported by the parser |
| `semantic::checker::tests::test_if_branches_mismatch` | If-expressions not yet supported by the parser |
| `semantic::checker::tests::test_if_cond_not_bool` | If-expressions not yet supported by the parser |
| `semantic::checker::tests::test_if_no_else` | If-expressions not yet supported by the parser |
| `semantic::checker::tests::test_literal_float` | Float literals not yet supported by the parser |

## Test Organization

Tests are organized in two tiers:

### 1. Co-located Unit Tests (`#[cfg(test)] mod tests`)

Tests live in the same file as the code they test, inside a `#[cfg(test)] mod tests { ... }` block. This is used throughout every compiler module.

**Files with co-located tests (by test count):**

| File | `#[test]` count | What's tested |
|------|----------------|---------------|
| `src/codegen/exrail/tests.rs` | 106 | EXRAIL IR types, rendering, verification |
| `src/semantic/checker.rs` | 48 | Type checking, HIR generation, error detection |
| `src/parser/program.rs` | 41 | Top-level program parsing |
| `src/optimizer/passes/fold.rs` | 34 | Constant folding and propagation |
| `src/optimizer/intrinsic.rs` | 34 | Intrinsic lowering to EXRAIL instructions |
| `src/pretty/mod.rs` | 31 | Pretty-printer output |
| `src/optimizer/mir.rs` | 27 | MIR CFG construction and lowering |
| `src/parser/stmt.rs` | 24 | Statement and block parsing |
| `src/lexer.rs` | 24 | Tokenization |
| `src/optimizer/passes/mod.rs` | 17 | Optimizer pass orchestration |
| `src/optimizer/passes/dce.rs` | 11 | Dead code elimination |
| `src/codegen/exrail/lower.rs` | 10 | MIR→EXRAIL lowering |
| `src/semantic/resolver.rs` | 9 | Name resolution |
| `src/optimizer/passes/ip.rs` | 9 | Interprocedural analysis |
| `src/optimizer/passes/cfg.rs` | 9 | CFG graph transformations |
| `src/semantic/resolution_error.rs` | 6 | Error formatting |
| `src/parser/route.rs` | 6 | Route declaration parsing |
| `src/parser/automation.rs` | 5 | Automation declaration parsing |

### 2. Integration Tests (`tests/` directory)

```
rail-core/tests/
├── e2e.rs                     # Entry point — declares submodules
├── intrinsic_smoke.rs         # Standalone smoke tests (3 tests)
├── e2e/
│   ├── helpers.rs             # Shared compile_rail() + assertion helpers
│   ├── working.rs             # Active E2E tests (21 tests)
│   └── compatibility.rs       # Composite-syntax compat tests (27 tests, feature-gated)
├── fixtures/                  # (empty — planned)
├── exrail_fixtures/           # (empty — planned)
├── regression/                # (empty — planned)
├── snapshots/                 # (empty — planned)
└── crashes/                   # (empty — planned)
```

The `e2e.rs` entry point uses `#[path]` to inline submodules:

```rust
// tests/e2e.rs
#[path = "e2e/helpers.rs"]
mod helpers;
#[path = "e2e/working.rs"]
pub mod working;
#[cfg(feature = "e2e-compat")]
#[path = "e2e/compatibility.rs"]
pub mod compatibility;
```

## Test Patterns

### Unit Test Pattern

Co-located `#[cfg(test)] mod tests` block in every compiler module. Each module imports the types it needs and exercises them directly:

```rust
// src/optimizer/intrinsic.rs
#[cfg(test)]
mod tests {
    use crate::codegen::exrail::ir::Inst;
    use crate::codegen::exrail::{LocoId, SpeedValue, TurnoutId, VPin};
    // ...

    #[test]
    fn test_intrinsic_throw_lowers() {
        let result = super::ExrailIntrinsic::Throw
            .lower(&[Value::Const(Literal::Int(1))])
            .unwrap();
        assert_eq!(result, vec![Inst::Throw(TurnoutId::from(1u32))]);
    }
}
```

Source file: `rail-core/src/optimizer/intrinsic.rs` lines 275-293

### E2E Integration Test Pattern (compile_rail helper)

E2E tests use a shared `compile_rail()` helper that:
1. Creates a temp directory
2. Writes Rail source to `main.rail`
3. Runs the full compiler pipeline via `Session::compile()`
4. Cleans up temp directory
5. Returns the `ExrailProgram`

Source file: `rail-core/tests/e2e/helpers.rs`

```rust
pub fn compile_rail(source: &str, test_name: &str) -> ExrailProgram { ... }
pub fn assert_exrail_contains(program: &ExrailProgram, expected: &Inst) -> bool { ... }
```

E2E test example:

```rust
// tests/e2e/working.rs
#[test]
fn test_shuttle_throw_close() {
    let program = compile_rail(
        r#"
            proc main() {
                throw(1);
                close(1);
            }
        "#,
        "shuttle_throw_close",
    );
    assert!(assert_exrail_contains(&program, &Inst::Throw(TurnoutId::from(1))));
    assert!(assert_exrail_contains(&program, &Inst::Close(TurnoutId::from(1))));
}
```

Source file: `rail-core/tests/e2e/working.rs` lines 13-29

### RED Tests (Pre-implementation)

Some tests are written before the code they test exists. These are described as "RED" tests and will fail with compile errors until the types/functions they reference are implemented:

```rust
// src/codegen/exrail/tests.rs
// (head comment)
//! These tests validate that the EXRAIL code generation IR types are complete
//! and behave correctly. They are written in RED phase — they will fail until
//! the types are implemented in `mod.rs`.
```

Source file: `rail-core/src/codegen/exrail/tests.rs` lines 1-5

### Smoke Test Pattern

Standalone smoke tests (`tests/intrinsic_smoke.rs`) use a `with_compiled_rail()` callback pattern that passes the `CompileOutput` while the arena is still alive:

```rust
fn with_compiled_rail(
    source: &str,
    test_name: &str,
    f: impl FnOnce(&CompileOutput<'_, '_>),
) { ... }
```

Source file: `rail-core/tests/intrinsic_smoke.rs` lines 20-41

### Feature-Gated Tests

The `e2e-compat` feature flag controls compilation of compatibility tests:

```toml
# rail-core/Cargo.toml
[features]
e2e-compat = []
```

Run them with: `cargo test --features e2e-compat`

The compatibility tests exercise higher-level composite syntax (`new Turnout(1)`, `t.throw()`, etc.) and are organized as parallel counterparts to the working tests.

### Compatibility Test Pattern

```rust
// tests/e2e/compatibility.rs
fn run_compat_test(source: &str, test_name: &str) {
    // Write source → attempt compilation → print COMPAT OK or COMPAT ERROR
    // Never panics — always reports structured output
}
```

These tests are designed to never panic; they print a structured `COMPAT OK` / `COMPAT ERROR` line for parsing in CI output.

Source file: `rail-core/tests/e2e/compatibility.rs` lines 20-53

## What Is Tested (Coverage by Pipeline Stage)

| Stage | Tested | Details |
|-------|--------|---------|
| **Lexer** | Yes | 24 tests in `src/lexer.rs` — token recognition, error handling |
| **Parser** | Yes | ~80 tests across `program.rs`, `stmt.rs`, `route.rs`, `automation.rs` — parse success/failure, AST construction |
| **Resolver** | Yes | 9 tests in `src/semantic/resolver.rs` + 6 in `resolution_error.rs` — name resolution, error messages |
| **Type Checker** | Yes | 48 tests in `src/semantic/checker.rs` — type inference, error detection, HIR generation |
| **MIR Lowering** | Yes | 27 tests in `src/optimizer/mir.rs` — CFG construction from HIR |
| **Optimizer** | Yes | ~100 tests across `fold.rs`, `dce.rs`, `ip.rs`, `cfg.rs`, `mod.rs` — constant folding, DCE, inlining, propagation |
| **Intrinsic Lowering** | Yes | 34 tests in `src/optimizer/intrinsic.rs` + 10 in `codegen/exrail/lower.rs` — intrinsic→EXRAIL instruction mapping |
| **EXRAIL IR** | Yes | 106 tests in `codegen/exrail/tests.rs` — type construction, rendering, program verification |
| **E2E Pipeline** | Yes | 21 tests in `tests/e2e/working.rs` — full pipeline source→EXRAIL (real-world patterns) |
| **Compatibility** | Partial | 27 tests behind `e2e-compat` feature flag — composite syntax compilation |
| **CLI (`railc`)** | Minimal | 1 dummy test (`assert_eq!(add(2,2), 4)`) in `railc/src/lib.rs` |

## What Is NOT Tested (Gaps)

- **CLI binary** (`railc/src/main.rs`) — no tests for argument parsing, file I/O, error reporting
- **EXRAIL renderer** — render tests exist in `codegen/exrail/tests.rs` but are marked RED (pre-implementation)
- **EXRAIL verifier** — verification tests exist but reference types not yet implemented (`ExrailVerify`, `VerifyError`)
- **`if`-expressions** — 5 tests ignored because parser doesn't support `if` yet
- **Float literals** — 1 test ignored because parser doesn't support floats yet
- **Code coverage** — no coverage tool configured in CI or Cargo.toml
- **Property-based testing** — no proptest or quickcheck usage
- **Snapshot testing** — `tests/snapshots/` directory exists but is empty; no insta or similar framework
- **Regression tests** — `tests/regression/` directory exists but is empty
- **Crash tests** — `tests/crashes/` directory exists but is empty
- **Fixture data** — `tests/fixtures/` and `tests/exrail_fixtures/` exist but are empty
- **Documentation tests (doc-tests)** — 1 doctest ignored (in `src/recode/typechecker.rs`, appears to be from a different/legacy module)

## Test Naming Convention

- **Unit tests**: `test_*` — descriptive snake_case names (`test_intrinsic_throw_lowers`, `opcode_has_at_least_eighty_variants`)
- **E2E tests**: `test_*` — describing the real-world pattern (`test_shuttle_throw_close`, `test_yard_shunting`, `test_exrail_block_automation`)
- **Compatibility tests**: `test_compat_*` — parallel to working tests (`test_compat_turnout`, `test_compat_shuttle_full`)
- **Smoke tests**: `test_intrinsic_*_end_to_end` — focused on single intrinsic paths
- **Pre-implementation (RED) tests**: `test_*` — will fail to compile until implementation exists (`test_verify_valid_program`)
- **Ignored tests**: Only `#[ignore]` used (no conditional compilation), with reason string explaining the gap

## CI Test Execution

GitHub Actions workflow (`.github/workflows/ci.yml`):

- **Trigger**: Push/PR to `main`, weekly Monday 06:00 UTC
- **Matrix**: 6 configurations — ubuntu/windows/macos × stable/nightly
- **Steps**: Checkout → Install Rust with rustfmt+clippy → `cargo build --workspace` → `cargo test --workspace` → `cargo clippy --workspace -- -D warnings` → `cargo fmt --check`
- **No coverage step**: No tarpaulin, codecov, or similar
- **No feature-flagged test run**: The `e2e-compat` feature is NOT enabled in CI, so those 27 compatibility tests are not executed

## Running Tests

```bash
cargo test --workspace          # All tests (excluding e2e-compat)
cargo test -p rail-core         # Core library tests only
cargo test -p railc             # CLI tests only
cargo test --features e2e-compat  # Include compatibility tests
cargo test test_shuttle         # Run tests matching a pattern
cargo clippy --workspace -- -D warnings  # Clippy must pass
cargo fmt --check               # Formatting must pass
```

## Test Tools and Utilities

### `compile_rail()` (E2E test helper)
- File: `rail-core/tests/e2e/helpers.rs`
- Full pipeline compiler invocation from source string → `ExrailProgram`
- Manages temp directory lifecycle
- Panics on compilation failure

### `assert_exrail_contains()`
- File: `rail-core/tests/e2e/helpers.rs`
- Checks if any sequence body contains an expected `Inst`

### `with_compiled_rail()` (Smoke test helper)
- File: `rail-core/tests/intrinsic_smoke.rs`
- Callback-based: provides `&CompileOutput` while arena is alive
- Used by the 3 intrinsic smoke tests

### Parser Test Helpers
- `parse_block_ok()` — in `src/parser/stmt.rs` tests (line 130+)
- `parse_route_ok()` / `parse_route_err()` — in `src/parser/route.rs` tests (line 40+)
- `parse_automation_ok()` / `parse_automation_err()` — in `src/parser/automation.rs` tests (line 40+)

### Resolver Test Helper
- `resolve_source()` — in `src/semantic/resolver.rs` tests (line 770+)

### MIR Test Helpers
- `single_block_cfg()` / `two_block_cfg()` / `three_block_cfg()` — in `src/optimizer/passses/fold.rs` tests
- `make_valid_program()` — in `src/codegen/exrail/tests.rs` (line 1159-1172)
