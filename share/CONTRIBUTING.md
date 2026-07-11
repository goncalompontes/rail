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
