# Rail — Tech Stack

> Generated from Cargo.toml, Cargo.lock, rust-toolchain.toml, and .github/workflows/ci.yml

## Language & Toolchain

| Setting | Value |
|---------|-------|
| **Language** | Rust (nightly) |
| **Edition** | 2024 |
| **Toolchain channel** | `nightly` (pinned in `rust-toolchain.toml`) |
| **Components** | `rustfmt`, `clippy` |
| **License** | MIT OR Apache-2.0 (dual) |
| **Resolver** | `"3"` (workspace-level, in root `Cargo.toml`) |

Toolchain file: `rust-toolchain.toml`
```toml
[toolchain]
channel = "nightly"
components = ["rustfmt", "clippy"]
```

## Build System

**Cargo workspace** with two crate members:

```
rail/
├── Cargo.toml           # Workspace root (resolver = "3", edition 2024)
├── rail-core/           # Library crate
│   └── Cargo.toml
└── railc/               # CLI binary crate
    └── Cargo.toml
```

### Workspace Root (`Cargo.toml`)

```toml
[workspace]
resolver = "3"
members = ["rail-core", "railc"]

[workspace.package]
version = "0.0.0"
edition = "2024"
license = "MIT OR Apache-2.0"
```

## Crate Architecture

### rail-core (library)

**Purpose:** Compiler library — lexer, parser, name resolution, type checker, HIR/MIR, optimizer, codegen, pretty printer.

**Location:** `rail-core/`
**Source files:** 72 files in `src/`
**Tests:** 6 files in `tests/` (e2e/, helpers/, snapshots/, regression/)

#### Direct Dependencies

| Crate | Version (pinned) | Features | Purpose |
|-------|------------------|----------|---------|
| `lasso` | 0.7.3 | `multi-threaded` | Fast string interning (Rodeo, ThreadedRodeo). Used via `interner.rs`. |
| `logos` | 0.16.1 | — | Lexer/tokenizer generator. Drives `lexer.rs`. |
| `chumsky` | 0.13.0 | `pratt`, `either` | Parser combinator library. Drives all 14 parser modules. |
| `bumpalo` | 3.20.3 | `collections` | Arena allocation for AST nodes. |
| `either` | 1.16.0 | — | `Either<L, R>` type for fallible parser branches. |
| `slotmap` | 1.1.1 | — | Slot-map data structure for stable handles (used in MIR/HIR). |
| `smolvec` | 1.0.0 | — | Small-vector optimization (inline storage for small arrays). |
| `walkdir` | 2.5.0 | — | Recursive directory walking for module discovery. |
| `ariadne` | 0.6.0 | — | Rich diagnostic/error rendering with source spans. |

#### Feature Flags

| Feature | Purpose |
|---------|---------|
| `e2e-compat` | Empty feature flag for e2e compatibility testing (no extra deps). |

### railc (CLI binary)

**Purpose:** Command-line interface for compiling `.rail` files to EXRAIL.

**Location:** `railc/`
**Source files:** 3 files (`main.rs`, `lib.rs`, `render.rs`)

#### Direct Dependencies

| Crate | Version | Purpose |
|-------|---------|---------|
| `rail-core` | `path = "../rail-core"` | Compiler library (path dependency, shared workspace version). |
| `ariadne` | 0.4 | Diagnostic rendering in CLI output. **Note:** intentionally pinned to 0.4 (older than rail-core's 0.6.0). Both versions coexist in the lockfile. |
| `bumpalo` | 3 | Arena allocation for CLI-side processing. Uses workspace `3.20.3` via semver compatibility (`3`). |

### Transitive Dependencies (from Cargo.lock)

Key transitive crates pulled in by the direct dependencies:

| Crate | Version | Origin |
|-------|---------|--------|
| `ahash` | 0.8.12 | lasso (internal hashing) |
| `dashmap` | 6.2.1 | lasso `multi-threaded` feature |
| `hashbrown` | 0.14.5, 0.15.5 | lasso, slotmap |
| `serde` | 1.0.228 | bumpalo (optional, pulled transitively) |
| `smallvec` | 1.15.2 | chumsky, smolvec |
| `stacker` | 0.1.24 | bumpalo (stack growth) |
| `unicode-segmentation` | 1.13.3 | ariadne 0.4 |
| `unicode-width` | 0.1.14, 0.2.2 | ariadne 0.4 and 0.6 |
| `yansi` | 1.0.1 | ariadne (terminal coloring) |
| `logos-codegen` + `logos-derive` | 0.16.1 | logos (proc macro) |

## CI/CD Pipeline

**Platform:** GitHub Actions
**File:** `.github/workflows/ci.yml`

### Triggers

- Push to `main`
- Pull requests targeting `main`
- Weekly schedule: Monday 06:00 UTC

### Matrix

| Dimension | Values |
|-----------|--------|
| OS | `ubuntu-latest`, `windows-latest`, `macos-latest` |
| Toolchain | `stable`, `nightly` |

`fail-fast: false` — all combinations run independently.

### Steps

1. **Checkout** — `actions/checkout@v4`
2. **Toolchain install** — `actions-rust-lang/setup-rust-toolchain@v1` with `rustfmt` and `clippy`
3. **Build** — `cargo build --workspace`
4. **Test** — `cargo test --workspace`
5. **Clippy** — `cargo clippy --workspace -- -D warnings` (deny mode)
6. **Format check** — `cargo fmt --check`

### Dependabot

- **File:** `.github/dependabot.yml`
- **Ecosystem:** Cargo
- **Schedule:** Monthly
- **Group updates:** All cargo dependencies batched into one PR
- **Limit:** 5 open PRs max

## Code Quality

- **Lint level:** `#![warn(clippy::pedantic)]` enforced at the crate root (`rail-core/src/lib.rs`)
- **Selective suppressions:** Individual `#[allow(clippy::...)]` annotations for specific functions (e.g., `clippy::too_many_arguments`, `clippy::type_complexity`, `clippy::float_cmp`, `clippy::missing_errors_doc`, `clippy::cast_possible_wrap`, `clippy::missing_panics_doc`)
- **Crate-level allows** in `lib.rs`: `clippy::too_many_lines`, `clippy::module_name_repetitions`, and others suppressed as too noisy for compiler code
- **Test count:** 252+ tests (per README)
- **Formatting:** `cargo fmt` enforced in CI

## Source Module Summary

| Module | Path | Files | Description |
|--------|------|-------|-------------|
| `ast` | `rail-core/src/ast.rs` | 1 (23KB) | Arena-allocated AST type definitions |
| `lexer` | `rail-core/src/lexer.rs` | 1 (16.6KB) | logos-based tokenizer |
| `parser` | `rail-core/src/parser/` | 14 | chumsky combinator parsers (actor, automation, binding, composite, expr, import, proc, program, route, startup, stmt, types, util) |
| `semantic` | `rail-core/src/semantic/` | 13 | Name resolution, type checking, HIR construction |
| `optimizer` | `rail-core/src/optimizer/` | 10 (+6 passes) | MIR types, lowering from HIR, optimization passes (CFG, DCE, folding, intrinsic propagation) |
| `codegen` | `rail-core/src/codegen/` | 7 | EXRAIL IR, lowering, rendering, verification |
| `pretty` | `rail-core/src/pretty/` | 4 | AST pretty printer (decl, expr, stmt) |
| `recode` | `rail-core/src/recode/` | 12 | In-progress rewrite of semantic analysis |
| `stdlib` | `rail-core/src/stdlib/` | 5 | Embedded `.rail` files (prelude, loco, sensor, signal, turnout) |
| `interner` | `rail-core/src/interner.rs` | 1 | Global string interner (backed by lasso) |
| `diagnostic` | `rail-core/src/diagnostic.rs` | 1 | Diagnostic types |
| CLI | `railc/src/` | 3 | `main.rs`, `lib.rs`, `render.rs` |
