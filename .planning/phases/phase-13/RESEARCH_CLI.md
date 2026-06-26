# Research: CLI Dependencies and Patterns for `railc`

**Date:** 2026-06-25
**Phase:** 13 (Session Refactor + CLI + Fixture Tests)

## 1. Recommended Crate Versions and Feature Flags

### `railc/Cargo.toml` — Proposed Dependencies

```toml
[dependencies]
rail-core = { path = "../rail-core" }

# CLI argument parsing (derive API)
clap = { version = "4", features = ["derive"] }

# Error propagation for the binary layer
anyhow = "1"

# Diagnostic rendering to stderr
ariadne = "0.4"

# Arena allocator (forwarded from rail-core API)
bumpalo = { version = "3.20", features = ["collections"] }
```

| Crate | Version | Feature Flags | Purpose |
|-------|---------|---------------|---------|
| `clap` | `4.x` | `derive` | Subcommand parsing (`build`, `check`), `--emit` flag |
| `anyhow` | `1.x` | (none) | `anyhow::Result<()>` in `main()`, `.context()` on errors |
| `ariadne` | `0.4.x` | (none) | `Report::build` → `.eprint()` for rich diagnostics on stderr |
| `bumpalo` | `3.20.x` | `collections` | Arena passed to `CompilationUnit::run()` |
| `rail-core` | `*` | (workspace) | Compilation pipeline, `CompilationUnit`, `CompileError` |

### Feature Flag Justification

- **clap `derive`**: Enables `#[derive(Parser)]`, `#[derive(Subcommand)]`, `#[derive(ValueEnum)]`. Adds ~10s to first compile (proc macro expansion). For a **binary crate**, this is perfectly acceptable — proc macro cost is paid at build time, not runtime.
- **No `bumpalo` feature needed beyond `collections`**: Already in rail-core; simply re-exporting the dependency for the binary's use.

## 2. clap: Derive vs Builder API

**Recommendation: Derive API.**

| Aspect | Derive | Builder |
|--------|--------|---------|
| Ergonomic | ✅ One-liner structs | ❌ Verbose `.arg()` chains |
| Compile time | ❌ ~10s more (proc macro) | ✅ Faster |
| Readability | ✅ Self-documenting struct fields | ✅ Good but more boilerplate |
| Runtime perf | ✅ Same generated code | ✅ Same generated code |
| Subcommands | ✅ Enum dispatch | ✅ Manual matching |

**For a binary crate, compile time is acceptable. Derive is the clear choice.**

### Example: Clap Derive CLI Struct

```rust
use clap::{Parser, Subcommand, ValueEnum};

/// Rail DSL compiler — transforms Rail source into DCC-EX EXRAIL commands.
#[derive(Debug, Parser)]
#[command(name = "railc", version, about)]
struct Cli {
    #[command(subcommand)]
    command: Commands,
}

#[derive(Debug, Subcommand)]
enum Commands {
    /// Compile Rail source into the specified artifact
    Build {
        /// Artifact(s) to emit (can be repeated: --emit=exrail --emit=mir)
        #[arg(long = "emit", value_enum, default_value = "exrail")]
        emit: Vec<Emit>,

        /// Path to the Rail source file or directory containing main.rail
        file: String,
    },

    /// Type-check only (parse + resolve + type check)
    Check {
        /// Path to the Rail source file or directory containing main.rail
        file: String,
    },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, ValueEnum)]
enum Emit {
    /// EXRAIL output for DCC-EX CommandStation
    Exrail,
    /// Mid-level IR (control-flow graph) debug dump
    Mir,
    /// High-level IR debug dump
    Hir,
}
```

### Why `Vec<Emit>` and not a single value?

The design supports multiple `--emit` flags (rustc-compatible):
```
railc build --emit=exrail --emit=mir file.rail
```
This allows comparing MIR output alongside EXRAIL output. `Vec<Emit>` collects all occurrences. Default is `vec![Emit::Exrail]`.

### Alternative Considered: `argh`

- No proc macros (faster compile), but less feature-rich
- Missing built-in `ValueEnum` support (would need manual parsing)
- Smaller ecosystem
- **Verdict:** Rejected. clap is the standard for Rust CLI tools.

## 3. ariadne: Diagnostic Rendering to Stderr

### How ariadne Works

ariadne uses a builder pattern:

1. **`Source::from(&str)`** — wraps source text, enables line/column resolution
2. **`Report::build(kind, span)`** — creates a diagnostic with severity + primary span
3. **`.with_message(...)`** — human-readable error title
4. **`.with_label(Label::new(span).with_message(...))`** — points to relevant code
5. **`.with_note(...)` / `.with_help(...)`** — additional context
6. **`.finish()`** — finalizes the report
7. **`.eprint(source)`** — renders to stderr

### Span Compatibility

The Rail project defines `Span = Range<usize>` in `rail-core/src/lexer.rs`:

```rust
/// Span type compatible with ariadne diagnostics.
pub type Span = Range<usize>;
```

ariadne implements `CharIndex` for `usize`, so `Range<usize>` spans work **directly** with ariadne's `Label::new()` and `Report::build()` — no adapter needed.

### Error Types with Span Information

The existing error types provide varying levels of span support:

| Error Type | Has Span? | Notes |
|-----------|-----------|-------|
| `ResolutionError` | ❌ No span field | `ResolutionErrorKind` only has name/file info |
| `TypeError` | ✅ `span: SimpleSpan` | Directly usable with ariadne |
| `LowerError` | ❌ No span field | Simple enum variants |

**Gap:** `ResolutionError` and `LowerError` lack span information. For full ariadne integration, these should carry spans. This is a follow-up concern — for Phase 13, the CLI can render the error `Display` message as a simple stderr message and only use ariadne for errors that carry spans (type errors).

### Wiring ariadne with CompileError

```rust
fn report_error(source_text: &str, error: &CompileError) {
    let source = Source::from(source_text);

    match error {
        CompileError::TypeCheck(type_err) => {
            // TypeError carries span: SimpleSpan (which is Range<usize>)
            let span: Range<usize> = type_err.span.into();
            Report::build(ReportKind::Error, span.clone())
                .with_message(format!("type error: {type_err}"))
                .with_label(Label::new(span).with_message("here"))
                .finish()
                .eprint(source)
                .unwrap();
        }
        CompileError::Resolution(res_err) | CompileError::MirLower(err) => {
            // Fallback: print plain message to stderr
            eprintln!("error: {err}");
        }
    }
}
```

### Multi-File Support

For multi-file compilation (modules imported from separate files), ariadne supports a `sources()` cache:

```rust
use ariadne::{sources, Report, ReportKind, Label, Source};

let cache = sources([
    ("main.rail", Source::from(main_text)),
    ("signals.rail", Source::from(signals_text)),
]);

Report::build(ReportKind::Error, ("signals.rail", 12..18))
    .with_message("Unknown type")
    .with_label(Label::new(("signals.rail", 12..18)))
    .finish()
    .eprint(cache)
    .unwrap();
```

### Alternative Considered: `codespan-reporting`

- The original diagnostic library, now in **maintenance mode**
- Similar API to ariadne, less active development
- ariadne has more features (colors, notes, help, custom styles)
- **Verdict:** Stick with ariadne (already referenced in codebase comments).

### Alternative Considered: `miette`

- Derive-based diagnostic definitions
- Tighter integration with `thiserror`/`anyhow`
- More complex setup (requires `#[derive(Diagnostic)]` on error types)
- **Verdict:** Overkill for current needs. ariadne is simpler for ad-hoc report building.

## 4. anyhow: Error Handling for the Binary

### Recommendation: anyhow in the binary, custom errors in the library

**Layer separation:**
- `rail-core` (library) → uses `CompileError` enum (structured, typed, matchable)
- `railc` (binary) → uses `anyhow::Result<()>` to propagate and wrap errors

This follows the standard Rust pattern: libraries define precise error types, binaries use anyhow for ergonomic handling.

### main() Pattern

```rust
use anyhow::{Context, Result};

fn main() -> Result<()> {
    let cli = Cli::parse();

    match cli.command {
        Commands::Build { file, emit } => run_build(&file, &emit)
            .context("build failed")?,
        Commands::Check { file } => run_check(&file)
            .context("check failed")?,
    }

    Ok(())
}

fn run_build(file: &str, emit: &[Emit]) -> Result<()> {
    let arena = Bump::new();
    let source_dir = Path::new(file);
    let mut unit = CompilationUnit::new(source_dir, &arena, stage_set_from_emit(emit));
    let output = unit.run()
        .context("compilation failed")?;

    // Write artifacts
    if emit.contains(&Emit::Exrail) {
        println!("{}", output.exrail);
    }
    if emit.contains(&Emit::Mir) {
        // display MIR
    }
    if emit.contains(&Emit::Hir) {
        // display HIR
    }

    Ok(())
}
```

### `.context()` Usage Guidelines

| Situation | What to use | Example |
|-----------|------------|---------|
| IO error during file read | `.context("reading file")` | `read_to_string(&path).context("reading main.rail")?` |
| CompileError from pipeline | `.context("compilation failed")` | `unit.run().context("compilation failed")?` |
| Invalid CLI args | clap handles these | automatic via `Cli::parse()` |
| Ad-hoc error in match arms | `bail!()` macro | `bail!("unknown emit type: {e:?}")` |

### Alternative Considered: `color-eyre`

- Extended anyhow with color, span traces, and panic hooks
- Useful for debugging, adds visual noise for normal usage
- **Verdict:** Optional enhancement, not needed for initial CLI. Can add later.

### Alternative Considered: `thiserror` directly in main

- Would require defining a custom error enum in `railc` just to wrap `CompileError`
- No benefit over `anyhow::Error` for a binary
- **Verdict:** Use anyhow. Reserve thiserror for library crates.

## 5. CLI Structure: `main.rs` Architecture

### Recommended Layout

```
railc/src/
├── lib.rs          # Public API: compile(), stage_set_from_emit(), etc. — TESTABLE
├── main.rs         # CLI entry point: parse args → call lib → output/error
```

### `main.rs` — Thin Handler Pattern

```rust
// railc/src/main.rs
use std::path::Path;
use anyhow::{Context, Result};
use bumpalo::Bump;
use clap::Parser;
use rail_core::compilation::{CompilationUnit, StageSet};

mod cli;  // optional: move Cli struct + Emit enum here

fn main() -> Result<()> {
    let cli = Cli::parse();

    match cli.command {
        Commands::Build { file, emit } => {
            let arena = Bump::new();
            let source_dir = Path::new(&file);
            let stages = stage_set_from_emit(&emit);
            let mut unit = CompilationUnit::new(source_dir, &arena, stages);
            let output = unit.run().context("build failed")?;

            for e in &emit {
                match e {
                    Emit::Exrail => println!("{}", output.exrail),
                    Emit::Mir => println!("{:#?}", output.mir),    // placeholder
                    Emit::Hir => println!("{:#?}", output.hir),    // placeholder
                }
            }
        }
        Commands::Check { file } => {
            let arena = Bump::new();
            let source_dir = Path::new(&file);
            let mut unit = CompilationUnit::new(source_dir, &arena, StageSet::CHECK);
            let _output = unit.run().context("check failed")?;
            // Success = no output, exit 0
        }
    }

    Ok(())
}
```

### `lib.rs` — Testable API Surface

The `lib.rs` should expose:
- `pub fn compile(source: &str, stages: StageSet) -> Result<CompileOutput, CompileError>` — for testing from strings
- `pub fn compile_file(path: &Path, stages: StageSet) -> Result<CompileOutput, CompileError>` — for file-based compilation
- `pub fn stage_set_from_emit(emit: &[Emit]) -> StageSet` — maps CLI emit flags to pipeline stages

This keeps `main.rs` as a thin CLI layer and makes the compiler testable without spawning a process.

### Why Not Put Everything in main.rs?

- **Testability:** Functions in `main.rs` cannot easily be imported by integration tests
- **Reusability:** The `railc` library crate could be used by an LSP server or other tooling later
- **Separation of concerns:** CLI parsing (clap) should not be coupled to compilation logic

### Compilation Exit Codes

| Scenario | Exit Code | Stdout | Stderr |
|----------|-----------|--------|--------|
| Build success | 0 | Requested artifacts | (nothing) |
| Build with errors | 1 | (nothing) | ariadne diagnostics |
| Check success | 0 | (nothing) | (nothing) |
| Check with errors | 1 | (nothing) | ariadne diagnostics |
| CLI parse error | 2 | (nothing) | clap's error message |
| IO error (file not found) | 1 | (nothing) | `error: reading main.rail: No such file` |

This matches rustc's convention: exit 0 on success, non-zero on failure, diagnostics on stderr.

### Alternative Structure Considered: Single `main.rs`

- Simple, fewer files
- Harder to test compilation logic without integration tests
- Works for small CLIs but this will grow
- **Verdict:** Split into `main.rs` + `lib.rs`. The `lib.rs` already exists.

## Summary Table

| Question | Recommendation |
|----------|---------------|
| clap derive or builder? | **Derive** — `#[derive(Parser)]`, compile time acceptable for binary |
| ariadne API? | `Report::build(ReportKind::Error, span).with_message(...).finish().eprint(Source::from(text))` |
| anyhow or custom errors? | **Both** — `anyhow::Result` in `railc`, `CompileError` enum in `rail-core` |
| CLI structure? | Thin `main.rs` → calls testable `lib.rs` functions |
| `--emit` type? | `Vec<Emit>` via `#[derive(ValueEnum)]` for multiple values |
| Error reporting? | ariadne for span-bearing errors (TypeError), plain eprintln for others initially |
| Exit codes? | 0 = success, 1 = compile/IO error, 2 = CLI parse error (clap default) |

## Sources

- **clap derive API**: https://github.com/clap-rs/clap (examples: `git-derive.rs`, `04_01_enum.md`)
- **ariadne**: https://github.com/zesterer/ariadne (README + examples)
- **anyhow**: https://github.com/dtolnay/anyhow (README + API reference)
- **Rail project**: `rail-core` uses `lasso`, `logos`, `chumsky`, `bumpalo`, `slotmap`, `bitflags`
- **Existing span type**: `rail-core/src/lexer.rs` — `pub type Span = Range<usize>`
