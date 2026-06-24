<!-- stm:v1 -->
## Session Memory

### User Instructions
- …

### Long Horizon Context
- …

### Decisions
- …

### Conclusions
- …

### Active References
- …

<existing_memory>
## Session Memory

### User Instructions
- None captured yet.

### Long Horizon Context
- None captured yet.

### Decisions
- None captured yet.

### Conclusions
- None captured yet.

### Active References
- None captured yet.

</existing_memory>

<conversation_update>
USER:
Write three documentation files for the rail compiler project at /home/pontes/rail.

## 1. README.md

```markdown
# Rail

[![CI](https://github.com/pontes/rail/actions/workflows/ci.yml/badge.svg)](https://github.com/pontes/rail/actions/workflows/ci.yml)
[![License](https://img.shields.io/badge/license-MIT%2FApache--2.0-blue.svg)](LICENSE-MIT)
[![Rust](https://img.shields.io/badge/rust-nightly-purple.svg)](https://www.rust-lang.org)

**Rail** is a domain-specific language for model railroad automation.
It compiles to EXRAIL, the scripting language for
[DCC-EX CommandStation](https://dcc-ex.com/) controllers.

Rail lets you describe layout behavior — turnouts, signals, sensors,
and automation logic — in a high-level syntax that compiles directly
to the EXRAIL commands your CommandStation executes.

---

## For Model Railroaders

### Quick Start

```rust
// hello.rail — blink a signal's headlight
startup {
    pin PB7 = output
    loop {
        on PB7
        delay 1000
        off PB7
        delay 1000
    }
}
```

Compile with:

```bash
railc hello.rail -o hello.exrail
```

Upload `hello.exrail` to your DCC-EX CommandStation.

### Features

- **Declarative syntax** — describe what you want, not how
- **Safe by default** — compile-time checks catch wiring errors before they reach your layout
- **DCC-EX native** — compiles directly to EXRAIL, no runtime needed
- **Procedural automation** — define reusable behaviors with parameters
- **Composite types** — model turnouts, signals, and sensors as structured objects

### Installation

```bash
cargo install railc
```

Requires Rust nightly. See [CONTRIBUTING.md](CONTRIBUTING.md) for build instructions.

---

## For Compiler Enthusiasts

### Architecture

The Rail compiler transforms source text through several intermediate representations:

```
Source (.rail)
    │
    ▼
┌──────────────┐
│   Lexer      │  logos-based tokenizer
├──────────────┤
│   Parser     │  chumsky combinator parser → AST
├──────────────┤
│   Resolver   │  two-phase name resolution → typed DefIds
├──────────────┤
│ Type Checker │  type inference → HIR (High-level IR)
├──────────────┤
│     MIR      │  CFG-based Mid-level IR
├──────────────┤
│  Optimizer   │  constant folding, DCE, propagation
├──────────────┤
│   Codegen    │  (planned) → EXRAIL output
└──────────────┘
```

### Repository Structure

```
rail/
├── Cargo.toml          # Workspace root
├── rail-core/          # Compiler library
│   ├── src/
│   │   ├── lexer.rs    # Tokenizer
│   │   ├── parser/     # Parser combinators (11 files)
│   │   ├── semantic/   # Resolution, type checking, HIR
│   │   └── optimizer/  # MIR types, lowering, passes
│   └── Cargo.toml
├── railc/              # CLI binary (placeholder)
│   └── src/
└── docs/               # Language documentation
```

### Build from Source

```bash
git clone https://github.com/pontes/rail
cd rail
cargo build --release
```

### Run Tests

```bash
cargo test --workspace
```

All tests must pass. The project maintains 252+ tests with strict clippy linting.

### Project Status

Rail is currently in **active development** as a CS bachelor's thesis project.
The compiler pipeline (lex → parse → resolve → type-check → HIR → MIR → optimize)
is complete. EXRAIL codegen is the next major phase.

### Contributing

See [CONTRIBUTING.md](CONTRIBUTING.md) for guidelines.

---

## License

This project is dual-licensed under [MIT](LICENSE-MIT) and [Apache 2.0](LICENSE-APACHE).
```

## 2. CONTRIBUTING.md

```markdown
# Contributing to Rail

Thank you for your interest in contributing to Rail! This is a
[bachelor's thesis project](https://github.com/pontes/rail), and
all contributions are welcome.

## How to Contribute

### Reporting Bugs

Open a [bug report](https://github.com/pontes/rail/issues/new?template=bug_report.md).
Include the Rail source code, expected EXRAIL output, actual output,
and your environment details.

### Suggesting Features

Open a [feature request](https://github.com/pontes/rail/issues/new?template=feature_request.md).
Describe the model railroad scenario you want to enable and what
the Rail syntax should look like.

### Pull Requests

1. Fork the repository
2. Create a branch: `git checkout -b feature/my-feature`
3. Make your changes
4. Ensure all checks pass:
   ```bash
   cargo build
   cargo test
   cargo clippy -- --deny warnings
   cargo fmt --check
   ```
5. Open a pull request

## Development Setup

### Prerequisites

- Rust nightly (see `rust-toolchain.toml`)
- Git

### Building

```bash
cargo build
```

### Testing

```bash
cargo test
```

Run specific tests:
```bash
cargo test -p rail-core -- semantic::type_check
```

### Code Style

- This project follows the [Rust API Guidelines](https://rust-lang.github.io/api-guidelines/)
- All public items must have doc comments
- `cargo clippy -- --deny warnings` must pass
- `cargo fmt --check` must pass

### Project Structure

- `rail-core/` — the compiler library
  - `src/lexer.rs` — tokenizer
  - `src/parser/` — parser combinators
  - `src/semantic/` — name resolution, type checking, HIR
  - `src/optimizer/` — MIR types, lowering, optimization passes
- `railc/` — CLI binary (under development)

## Code of Conduct

This project adheres to the
[Rust Code of Conduct](https://www.rust-lang.org/policies/code-of-conduct).
By participating, you are expected to uphold this code.
```

## 3. SECURITY.md

```markdown
# Security Policy

## Supported Versions

Rail is currently in pre-release development (v0.0.0).
Only the latest commit on the `main` branch is supported.

## Reporting a Vulnerability

To report a security vulnerability, please use GitHub's
[private vulnerability reporting](https://github.com/pontes/rail/security/advisories/new)
feature.

You can expect:
- **Acknowledgment** within 48 hours
- **Initial assessment** within 5 business days
- **Fix timeline** communicated after assessment

Critical vulnerabilities will be prioritized and fixed within 14 days.

## Scope

Security issues include:
- Compiler crashes on valid input (denial of service)
- Memory safety issues in generated EXRAIL output
- Unsoundness in the type system or name resolution
- Malicious input that causes arbitrary code execution during compilation

## Bug Bounty

This is a student project and does not offer a bug bounty program.
```

Write each file to the root of /home/pontes/rail/. Verify they were created.

---

ASSISTANT:
All three files written and verified:

| File | Size |
|------|------|
| `README.md` | 3,757 bytes |
| `CONTRIBUTING.md` | 1,878 bytes |
| `SECURITY.md` | 913 bytes |
</conversation_update>
