# Stack

## Language

- **Rust edition 2024** — both workspace crates declare `edition = "2024"`
- **Toolchain**: `nightly` (per `.mise.toml`: `[tools] rust = "nightly"`)
- No `rust-toolchain.toml` file — the nightly channel is managed via `mise`

## Build System

- **Cargo workspace** at project root (`/home/pontes/rail/Cargo.toml`), with 2 member crates:
  - `rail-core` — library crate (the compiler/interpreter core)
  - `railc` — binary crate (CLI driver)
- **Version**: `0.0.0` — pre-release for both crates
- No CI/CD configuration found (TBD)

## Workspace Crates

| Crate | Type | Path | Lines of source |
|-------|------|------|-----------------|
| `rail-core` | library (`lib.rs`) | `rail-core/` | ~20 source files |
| `railc` | binary (`lib.rs`) | `railc/` | 1 source file |

## Dependencies

### rail-core (`rail-core/Cargo.toml`)

| Crate | Version | Features | Purpose |
|-------|---------|----------|---------|
| `lasso` | 0.7.3 | `multi-threaded` | String interning (Rodeo,Reader) |
| `logos` | 0.16.1 | — | Lexer generator (derive macro) |
| `chumsky` | 0.13.0 | `pratt`, `either` | Parser combinator library |
| `ariadne` | 0.6.0 | — | Error diagnostics and pretty-printing |
| `bumpalo` | 3.20.3 | `collections` | Arena allocation |
| `either` | 1.16.0 | — | `Either<L, R>` type |
| `indexmap` | 2.14.0 | — | Ordered hash map/set with stable insertion order |
| `slotmap` | 1.1.1 | — | Slot-based map with stable, versioned keys |
| `itertools` | 0.15.0 | — | Iterator adaptors and utilities |

### railc (`railc/Cargo.toml`)

**No dependencies.** The CLI crate currently has zero declared dependencies.

### Dependency roles by compiler stage

| Stage | Primary crates |
|-------|---------------|
| Lexing | `logos` |
| Parsing | `chumsky`, `either` |
| String interning | `lasso` |
| Memory management | `bumpalo`, `slotmap` |
| Data structures | `indexmap`, `itertools` |
| Error reporting | `ariadne` |

## Testing

- **Framework**: Built-in `#[test]` attribute (no external test framework)
- **Style**: Unit tests co-located in source files under `#[cfg(test)] mod tests` blocks
- **Integration tests**: None found (no `tests/` directory in any crate)
- **Coverage**: No coverage tool configured

## Tooling

| Tool | Version | Purpose | Config file |
|------|---------|---------|-------------|
| `cargo` | (toolchain-managed) | Build, test, run | Workspace `Cargo.toml` |
| `rustfmt` | (toolchain-managed) | Code formatting | None found (no `rustfmt.toml`) |
| `clippy` | (toolchain-managed) | Linting | None found (no `clippy.toml`) |
| `cartog` | 0.29.1+ | Code graph index and search | `.cartog.toml` (defaults) |

## Development Tools

| Tool | Purpose |
|------|---------|
| **OpenCode** | IDE integration via Zed MCP; project config at `opencode.json` |
| **FlowDeck** | Multi-agent orchestration workflows (`@dv.nghiem/flowdeck`) |
| **Harness Memory** | Persistent memory layer (`.harness-memory/memory.sqlite`) |
| **obsidian-kb** | Memory vault indexing (`.obsidian-kb/`) |
| **mise** | Tool version manager (manages Rust nightly channel) |

## CI/CD

**TBD** — No CI/CD configuration found in the repository.

## Documentation

- **rustdoc**: Inline doc comments (`///`) on public items per conventions
- **mdBook**: Planned (mentioned in project memory, not yet set up)

## Project file inventory (source)

- 20 Rust source files in `rail-core/src/`
- 1 Rust source file in `railc/src/`
- 106 `#[test]` functions across the codebase
- No integration tests (`tests/` directory absent)
