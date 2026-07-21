# Testing Strategy

## CI Matrix

`.github/workflows/ci.yml` runs `build + test + clippy + fmt` against:
- OS: ubuntu, windows, macos
- Rust: stable, nightly
- `-D warnings` enforcement

## Test Tiers

```mermaid
flowchart TB
    subgraph tiers["Test Tiers"]
        unit["Unit — inline #[cfg(test)] mod"]
        e2e["E2E — tests/e2e/"]
        compat["Compat — tests/e2e/compatibility.rs<br/>gated behind e2e-compat"]
        regression["Regression — tests/regression/"]
        snapshot["Snapshot — tests/snapshots/"]
        cli["CLI — cli_tests.rs"]
    end

    subgraph pipeline["CI Pipeline"]
        build["cargo build --workspace"]
        test["cargo test --workspace"]
        clippy["cargo clippy -D warnings"]
        fmt["cargo fmt --check"]
    end

    unit --> build & test
    e2e --> test
    compat --> test
    regression --> test
    snapshot --> test
    cli --> test

    style pipeline fill:#4a6fa5,color:#fff
```

### Unit Tests
Inline `#[cfg(test)] mod tests` alongside implementation in most files. Key locations:

| Module | What's tested |
|---|---|
| `semantic/check/typechecker.rs` | Binary op, unary op, if-cond, if-branch, init arg count/type, duplicate fields, field access, method not found, return type mismatch, call errors |
| `semantic/check/store.rs` | DefStore allocation, insertion, retrieval |
| `semantic/env/builtins.rs` | DEVICE_TYPES table integrity |
| `optimizer/passes/allocate.rs` | HW allocation happy path, insufficient pins |
| `optimizer/passes/const_fold.rs` | BindRef in IntrinsicCall, device preservation |
| `codegen/lower/mod.rs` | Turnout definition, loco roster, intrinsic calls, if-expressions, error cases |
| `codegen/render/mod.rs` | All definition kinds, sequences, if/else, events, opcode naming |
| `compile.rs` | Session construction, empty dir, end-to-end device methods |

### End-to-End Tests
**File:** `loco-core/tests/e2e/working.rs`

14+ real-world EXRAIL examples compiled from Rail source and verified against expected EXRAIL output:

| Test | Scenario |
|---|---|
| `shuttle` | Shuttle train between two sensors |
| `yard_shunting` | Yard shunting with turnout control |
| `sensor_route` | Route activated by sensor |
| `crossover` | Dual-turnout crossover |
| `speed_profile` | Speed profile with multiple locos |
| `block_automation` | Block automation with sensors |
| `turntable` | Turntable control |
| `display` | Display/OLED control |
| `startup` | Startup sequence |
| `button_polling` | Button polling via loop |
| `cti_integration` | CTI bus integration |
| `signal_gantry` | Signal gantry with multiple heads |
| `multi_sequence_automation` | Automations spanning multiple sequences |

### Compatibility Tests
**File:** `loco-core/tests/e2e/compatibility.rs`

Feature-gated behind `e2e-compat` feature (see [[BuildSystem#Feature Flags]]). Activated via `cargo test --features e2e-compat`. Matches compiled output against a known EXRAIL error catalog in `error_catalog.md`.

### CLI Tests
**File:** `loco-cli/tests/cli_tests.rs`

Integration tests for CLI commands: `init`, `check`, `build`, `config`. Use `tempfile` for isolated test directories.

### Regression Tests
**File:** `loco-core/tests/regression/`

Captures previously-fixed bugs. Each test has a corresponding `.rail` fixture and expected output or error.

### Snapshot Tests
**File:** `loco-core/tests/snapshots/`

Compiled output snapshots for visual comparison. Not automated — used during manual review.

## Test Helpers

**File:** `loco-core/tests/e2e/helpers.rs`

```rust
pub fn compile_rail(rail_source: &str) -> Result<String, PipelineError>
pub fn assert_exrail_contains(actual: &str, expected: &str)
pub fn compile_project(project_dir: &Path) -> Result<(), PipelineError>
```
