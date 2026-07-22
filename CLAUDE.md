# CLAUDE.md

This file provides guidance to Claude Code (claude.ai/code) when working with code in this repository.

## What this is

Rail (crate names `loco-core` / `loco-cli`) is a DSL compiler that translates a
high-level layout-automation language into DCC-EX CommandStation EXRAIL C++
headers (`myAutomation.h`) for model railroad control. It's a bachelor's thesis
project, in active development. Requires Rust **nightly** (see
`rust-toolchain.toml`).

## Commands

```bash
# Build / test everything
cargo build --workspace
cargo test --workspace

# Run a single test (by name substring), per-crate
cargo test -p loco-core -- semantic::type_check
cargo test -p loco-core --test e2e -- compatibility::some_test
cargo test -p loco-cli -- cli_tests::some_test

# Lint + format (CI enforces both, zero warnings)
cargo clippy --workspace -- -D warnings
cargo fmt --check

# Use the CLI directly
cargo run --bin loco-cli -- init my-project
cargo run --bin loco-cli -- check --manifest-path my-project
cargo run --bin loco-cli -- build --manifest-path my-project --output-dir build
cargo run --bin loco-cli -- config board add   # hardware board/instance config
```

CI (`.github/workflows/ci.yml`) runs build+test+clippy+fmt across
ubuntu/windows/macos × stable/nightly. `loco-core/src/lib.rs` enables
`#![warn(clippy::pedantic)]` — keep new code compliant or add a scoped
`#[allow]` with justification, matching the existing allow-list at the top of
that file.

## Architecture

The compiler is a straight-line pipeline, orchestrated by `Session::compile()`
in `loco-core/src/compile.rs`. Each stage's output feeds the next; there's no
incremental/query-based recompilation:

```
Source (.rail files)
  → Lexer (logos)                          parser/lexer.rs
  → Parser (chumsky combinators)           parser/combinator/* → arena-allocated AST (parser/ast.rs)
  → Env::build (name resolution)           semantic/env/* — two-phase, per-namespace, prelude injection
  → TypeChecker::check                     semantic/check/typechecker.rs → TcSnapshot (node types + resolutions)
  → HirBuilder::build                      semantic/check/builder.rs → HirProgram (semantic/ir/*)
  → HW allocation                          optimizer/passes/allocate.rs — assigns VPINs to device defs from HardwareConfig
  → Optimizer                              optimizer/driver.rs + passes/{const_fold,specialize,inline,dce}.rs
  → lower_to_exrail                        codegen/lower/* → ExrailProgram (codegen/ir.rs)
  → render                                 codegen/render/* → C++ header text
```

Key things to know when working in a given stage:

- **Arena allocation**: the AST is bump-allocated (`bumpalo::Bump`) and lives
  for the `'prog` lifetime threaded through `Session::compile`. Most AST/IR
  types borrow from this arena rather than owning data.
- **IDs**: name resolution produces typed unique IDs (not raw indices) — see
  `core/id.rs`, `core/id_vec.rs`, `core/id_map.rs` (`Id`, `IdVec`, `IdMap`).
  Different ID kinds are distinct types, so cross-kind mixups are caught at
  compile time; watch for cross-pool ID aliasing bugs when adding new ID kinds
  (see `for_children` fix in GAP_REGISTER for a past instance of this class of
  bug).
- **Errors are per-stage and distinct**: `Diagnostic` (parse/resolution),
  `CompileError` (type checking), `LowerError` (EXRAIL lowering) — all
  aggregated into `PipelineError` (`error.rs`, `compile.rs`). A stage's errors
  short-circuit the pipeline; later stages assume earlier ones succeeded
  (e.g. `TcSnapshot` is `.expect()`'d present once type checking reports zero
  errors).
- **HW allocation happens between HIR construction and optimization**, not
  during codegen — `HardwareConfig` (board types + instances, see
  `codegen/hw/config.rs`) drives VPIN assignment in
  `optimizer/passes/allocate.rs`, producing an `AllocationResult` consumed by
  both the optimizer and the EXRAIL lowering stage. Pins are hidden from
  user-facing Rail syntax; users declare devices, allocation assigns pins.
- **stdlib/prelude**: `stdlib.rs` embeds default Rail source (prelude +
  built-in device types) that gets injected during `Env::build` — new built-in
  device types/methods typically touch both this and `semantic/env/builtins.rs`.

## Documentation

- `share/docs/RAIL_SYNTAX.md` — the language grammar/reference
- `share/docs/GAP_REGISTER.md` — tracked gaps between current EXRAIL lowering
  and full EXRAIL feature coverage (prioritized P0–P3); check this before
  assuming a language/codegen feature is unsupported by design vs. just not
  yet implemented
- `share/docs/USER_GUIDE.md` — CLI usage
- `.planning/STATE.md` — phase-by-phase implementation history/status

Note: `share/CONTRIBUTING.md` refers to older crate/module names
(`rail-core`/`railc`, `src/lexer.rs`) that predate the `loco-core`/`loco-cli`
rename — defer to the actual source tree structure above over that doc.

## Tests

- `loco-cli/tests/cli_tests.rs` — CLI integration tests
- Plenty of inline `#[cfg(test)] mod tests` alongside implementation, e.g. in
  `compile.rs` — this is the pattern for new pipeline-stage and end-to-end
  compilation tests (a `loco-core/tests/e2e/` directory existed at one
  point but predated the `loco-core`/`loco-cli` rename, referenced deleted
  APIs, was never wired into Cargo's test auto-discovery, and was deleted
  2026-07-22 rather than resurrected — see `compile.rs`'s inline tests like
  `ex1_main_track_route` for the equivalent full-pipeline coverage)
