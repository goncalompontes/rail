# Loco DSL Compiler

[![CI](https://github.com/pontes/rail/actions/workflows/ci.yml/badge.svg)](https://github.com/pontes/rail/actions/workflows/ci.yml)
[![License](https://img.shields.io/badge/license-MIT%2FApache--2.0-blue.svg)](LICENSE-MIT)

A domain-specific language compiler for model railroad automation, targeting DCC-EX CommandStation EXRAIL.

Rail lets you describe layout behavior — turnouts, signals, sensors, and automation logic — in a high-level syntax that compiles directly to the EXRAIL C++ headers your CommandStation executes.

## Quick Start

```bash
# Create a new project
cargo run --bin loco-cli -- init my-project
cd my-project

# Check for errors
cargo run --bin loco-cli -- check

# Build to generate EXRAIL output
cargo run --bin loco-cli -- build
```

## Installation

Build from source:

```bash
git clone https://github.com/pontes/rail
cd rail
cargo build --release
./target/release/loco-cli --help
```

Requires Rust nightly. See [CONTRIBUTING.md](share/CONTRIBUTING.md) for build instructions.

## Project Structure

```
rail/
├── Cargo.toml              # Workspace root
├── loco-core/              # Compiler library
│   └── src/
│       ├── compile.rs      # Top-level RecodeSession API
│       ├── parser/         # Lexer, AST, combinator parser, pretty printer
│       ├── semantic/       # Environment, name resolution, type checking, HIR
│       ├── optimizer/      # Constant folding, specialization, inlining, DCE
│       ├── codegen/        # EXRAIL lowering, rendering, HW configuration
│       ├── core/           # ID types (Id, IdVec, IdMap)
│       ├── shared/         # Diagnostics, string interner
│       ├── stdlib/         # Embedded prelude and built-in device types
│       └── error.rs        # CompileError, LowerError
├── loco-cli/              # CLI binary (init, check, build, config)
│   └── src/
│       ├── main.rs
│       └── commands/      # init, check, build, config
└── share/                 # Documentation
    ├── docs/
    │   ├── RAIL_SYNTAX.md    # Language reference
    │   ├── GAP_REGISTER.md   # Planned features
    │   └── api/              # API reference
    ├── CONTRIBUTING.md
    └── SECURITY.md
```

## Compilation Pipeline

```
Source (.rail)
    │
    ▼
Lexer ────────── logos-based tokenizer
    │
    ▼
Parser ───────── chumsky combinator parser → arena-allocated AST
    │
    ▼
Name Resolution ─ two-phase, per-namespace → typed DefIds
    │
    ▼
Type Checker ─── type inference → TcSnapshot
    │
    ▼
HIR Construction ─ builds High-level IR program
    │
    ▼
HW Allocation ── assigns VPINs to device definitions
    │
    ▼
Optimizer ────── constant folding, specialization, inlining, DCE
    │
    ▼
EXRAIL Lowering ─ HIR → EXRAIL instructions
    │
    ▼
Rendering ────── EXRAIL → C++ header (myAutomation.h)
```

## Documentation

- **Language Syntax** — See [share/docs/RAIL_SYNTAX.md](share/docs/RAIL_SYNTAX.md) for the complete language grammar
- **Gap Register** — See [share/docs/GAP_REGISTER.md](share/docs/GAP_REGISTER.md) for planned and deferred features
- **API Reference** — See [share/docs/api/](share/docs/api/) for library crate documentation
- **User Guide** — See [share/docs/USER_GUIDE.md](share/docs/USER_GUIDE.md) for CLI usage

## Project Status

Rail is currently in **active development**. The full compiler pipeline (lex → parse → resolve → type-check → HIR → optimize → lower → render) is functional.

## Contributing

See [share/CONTRIBUTING.md](share/CONTRIBUTING.md) for guidelines.

## License

This project is dual-licensed under [MIT](LICENSE-MIT) and [Apache 2.0](LICENSE-APACHE).
