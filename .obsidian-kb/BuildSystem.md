# Build System

## Workspace Structure

The project is a Cargo workspace (`edition 2024`, `resolver = "3"`) with two crates:

```mermaid
flowchart TB
    subgraph workspace["Cargo Workspace — rail/"]
        loco_core["loco-core<br/>(compiler library)"]
        loco_cli["loco-cli<br/>(CLI binary)"]
    end

    subgraph core_deps["loco-core key dependencies"]
        logos["logos 0.16 — lexer"]
        chumsky["chumsky 1.0 — parser combinators"]
        bumpalo["bumpalo 3.16 — arena allocator"]
        lasso["lasso 0.8 — string interning"]
        ariadne["ariadne 0.6 — error diagnostics"]
        serde["serde 1.0 + toml 0.8 — hardware config"]
        walkdir["walkdir 2.5 — file discovery"]
    end

    subgraph cli_deps["loco-cli key dependencies"]
        clap["clap 4.5 — CLI args"]
        dialoguer["dialoguer 0.11 — interactive prompts"]
        toml_edit["toml_edit 0.22 — TOML editing"]
        miette["miette 7.2 — error display"]
    end

    loco_cli --> loco_core
    loco_core --> logos
    loco_core --> chumsky
    loco_core --> bumpalo
    loco_core --> lasso
    loco_core --> ariadne
    loco_core --> serde
    loco_core --> walkdir
    loco_cli --> clap
    loco_cli --> dialoguer
    loco_cli --> toml_edit
    loco_cli --> miette
```

```
rail/
├── Cargo.toml            # Workspace root
├── rust-toolchain.toml   # Nightly channel + components
├── clippy.toml           # Shared clippy configuration
├── loco-core/            # Compiler library crate
│   ├── Cargo.toml
│   ├── clippy.toml       # Per-crate clippy overrides
│   └── src/
│       └── lib.rs         # #![warn(clippy::pedantic)]
└── loco-cli/             # CLI binary crate
    ├── Cargo.toml
    └── src/
        └── main.rs
```

## Build Commands

| Command | Purpose |
|---|---|
| `cargo build --workspace` | Build all crates |
| `cargo build -p loco-core` | Build compiler library only |
| `cargo build -p loco-cli` | Build CLI tool only |
| `cargo test --workspace` | Run all tests (unit, E2E, CLI) |
| `cargo test -p loco-core` | Run compiler library tests |
| `cargo clippy --workspace -- -D warnings` | Lint check (CI enforces zero warnings) |
| `cargo fmt --check` | Format check (CI enforces) |
| `cargo run --bin loco-cli -- <args>` | Run the CLI directly |

## CI Pipeline

`.github/workflows/ci.yml` runs on push/PR:

```
Matrix: ubuntu × windows × macos
         × stable × nightly

Steps:
  1. Build (all workspaces)
  2. Test (all workspaces)
  3. Clippy (deny warnings)
  4. Format check
```

## rust-toolchain.toml

```toml
[toolchain]
channel = "nightly"
components = ["rustfmt", "clippy"]
```

Requires Rust **nightly** — uses unstable features from dependencies (no explicit `#![feature(...)]` in the crate itself).

## Feature Flags

`loco-core` defines one feature:

| Feature | Purpose |
|---|---|
| `e2e-compat` | Enables [[Testing#Compatibility Tests|EXRAIL error catalog]] compatibility tests |

Activated via `cargo test --features e2e-compat`.

## Crate Dependencies

### loco-core (compiler library)

| Dependency | Version | Purpose |
|---|---|---|
| `logos` | 0.16.1 | Lexer token generation |
| `chumsky` | 0.13.0 | Parser combinators (pratt, either features) |
| `bumpalo` | 3.20.3 | Arena allocation (collections feature) |
| `lasso` | 0.7.3 | String interning (multi-threaded feature) |
| `ariadne` | 0.6.0 | Error diagnostic rendering |
| `walkdir` | 2.5.0 | Filesystem walking for module discovery |
| `toml` | 0.8 | Hardware config parsing (serde) |
| `serde` | 1.0 | Serialization (derive feature) |
| `either` | 1.16.0 | Either type utility |
| `slotmap` | 1.1.1 | Legacy slot maps (partially replaced by [[IdSystem\|IdVec]]) |
| `smolvec` | 1.0.0 | Small vector optimization |

### loco-cli (CLI binary)

| Dependency | Version | Purpose |
|---|---|---|
| `loco-core` | (path) | Compiler library |
| `clap` | 4 | CLI argument parsing (derive feature) |
| `dialoguer` | 0.11 | Interactive prompts for `config` commands |
| `toml_edit` | 0.22 | TOML file manipulation |
| `colored` | 2 | Terminal color output |
| `bumpalo` | 3 | Arena allocation for compilation session |
| `tempfile` | 3 | (dev-dependency) Temporary test directories |
