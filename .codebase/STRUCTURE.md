# Rail Project Structure

## Workspace Layout

Cargo workspace at root `Cargo.toml` (`resolver = "3"`, `edition = "2024"`):

```
rail/
├── Cargo.toml                  # Workspace root
├── Cargo.lock
├── rust-toolchain.toml         # nightly channel
├── clippy.toml                 # Workspace-level Clippy config
│
├── rail-core/                  # Library crate — the compiler
├── railc/                      # Binary crate — CLI frontend
├── scripts/                    # Independent workspace (scrape_myautomation)
│
├── docs/                       # Language documentation
├── proposals/                  # Design proposals
├── research/                   # EXRAIL research materials
└── .github/                    # CI, issue templates, PR template
```

**Two workspace crates** registered in `Cargo.toml` (line 4):
- `rail-core` — the core compiler library
- `railc` — the CLI binary that depends on `rail-core`

**External workspace** in `scripts/scrape_myautomation/Cargo.toml` — a separate workspace (edition 2021) for a data-scraping utility. Not part of the main workspace.

---

## File Naming Conventions

| Scope | Convention | Examples |
|-------|-----------|---------|
| Source files | `snake_case.rs` | `mod.rs`, `ast.rs`, `lexer.rs`, `type_check.rs`, `id_vec.rs` |
| Module directories | `snake_case/` | `parser/`, `semantic/`, `optimizer/`, `codegen/`, `recode/`, `pretty/` |
| Embedded DSL files | `snake_case.rail` | `prelude.rail`, `turnout.rail`, `signal.rail` |
| Test subdirectories | `snake_case/` | `e2e/`, `helpers/`, `snapshots/` |
| Docs | `UPPER_SNAKE_CASE.md` | `RAIL_SYNTAX.md`, `AGENTS.md`, `SECURITY.md` |
| [Ed note: directory naming is snake_case throughout the Rust source tree, consistent with Rust convention.] |

---

## rail-core: The Compiler Library

### Entry Point

**File:** `rail-core/src/lib.rs` (60 lines)

Exposes 11 public modules:
```rust
pub mod ast;
pub mod codegen;
pub mod diagnostic;
pub mod interner;
pub mod lexer;
pub mod optimizer;
pub mod parser;
pub mod pretty;
pub mod semantic;
pub mod stdlib;
pub mod unit;
pub mod recode;
```

### Top-Level Source Files (7 files)

| File | Size | Purpose |
|------|------|---------|
| `lib.rs` | 2.2KB | Module root, pipeline documentation |
| `ast.rs` | 23.0KB | Arena-allocated AST type definitions |
| `lexer.rs` | 16.6KB | Logos-based tokenizer |
| `diagnostic.rs` | 2.0KB | Diagnostic types bridge compiler errors → CLI rendering |
| `interner.rs` | 972B | Global string interner (lasso-based) |
| `stdlib.rs` | 1.1KB | `include_str!` constants for embedded `.rail` stdlib source |
| `unit.rs` | 419B | Test utilities |

### Module Directories

#### `parser/` — 14 files

Chumsky combinator parser. One file per grammar production:

| File | Purpose |
|------|---------|
| `mod.rs` | ParseState, NodeIdGen, type aliases, module declarations |
| `program.rs` | Top-level program parser |
| `expr.rs` | Expression parsing (13.0KB) |
| `stmt.rs` | Statement parsing (12.3KB) |
| `proc.rs` | Procedure declarations |
| `types.rs` | Type annotations |
| `binding.rs` | Let bindings |
| `composite.rs` | Composite type declarations |
| `actor.rs` | Actor declarations |
| `route.rs` | Route declarations |
| `automation.rs` | Automation blocks |
| `startup.rs` | Startup blocks |
| `import.rs` | Import declarations |
| `util.rs` | Shared parser utilities |

Design pattern: `mod.rs` declares all submodules and defines shared types (`NodeId`, `NodeIdGen`, `ParseState`, type aliases for `BoxedParser`, `Extra`, `Error`). Individual grammar files export their parser functions. All parsers share `ParseState` (bump arena + id generator) threaded through chumsky's `Inspector` mechanism.

#### `semantic/` — 13 files

Name resolution + type checking + HIR. Two-phase resolver + type checker.

| File | Size | Purpose |
|------|------|---------|
| `mod.rs` | 218B | Module declarations only |
| `session.rs` | 8.0KB | `Session::compile()` — orchestrates the full pipeline |
| `resolver.rs` | 33.2KB | Two-phase name resolver (phase 1: load modules, phase 2: resolve names) |
| `resolution.rs` | 1.8KB | `ResolvedDef` enum and related types |
| `resolution_error.rs` | 8.8KB | `ResolutionError` types |
| `import_loader.rs` | 3.0KB | `ModuleData`, `parse_file()`, `parse_string()` |
| `scope.rs` | 1.1KB | Scope resolution utilities |
| `ir.rs` | 5.9KB | Intermediate IR types (`ProcId`, `DefKind`) |
| `hir.rs` | 4.5KB | HIR type definitions |
| `type_check.rs` | 410B | Thin module declaration for `type_check` exports |
| `type_builder.rs` | 3.9KB | Type builder utilities |
| `checker.rs` | 79.6KB | `TypeChecker` — main type-checking logic |
| `error.rs` | 6.3KB | Type error types |

Pipeline orchestration is in `session.rs` — it drives phases in order: parse → register virtual modules (stdlib) → resolve → type check → MIR lower → EXRAIL codegen. Each phase error type wraps a `Vec` of errors so all diagnostics in a phase are reported at once.

#### `optimizer/` — 10 files (4 src + 6 passes)

| File | Purpose |
|------|---------|
| `mod.rs` | Module declarations |
| `types.rs` | MIR type definitions (9.1KB) |
| `mir.rs` | HIR→MIR lowering (`MirLower`), MIR verification (`MirVerify`) — 54.5KB |
| `intrinsic.rs` | EXRAIL intrinsic definitions (18.5KB) |

**`passes/` subdirectory** — 6 files:

| File | Purpose |
|------|---------|
| `mod.rs` | `CallGraph` analysis, topological sort, optimization driver — 25.4KB |
| `cfg.rs` | CFG simplification passes — 14.4KB |
| `dce.rs` | Dead code elimination — 16.2KB |
| `fold.rs` | Constant folding — 40.2KB |
| `ip.rs` | Inter-procedural optimization — 10.2KB |
| `visit.rs` | MIR visitor trait — 3.4KB |

#### `codegen/` — 7 files (1 src + 6 exrail)

| File | Purpose |
|------|---------|
| `mod.rs` | Module declaration; declares `pub mod exrail` |

**`exrail/` subdirectory** — 6 files:

| File | Size | Purpose |
|------|------|---------|
| `mod.rs` | 10.3KB | EXRAIL program types, lowering entry point, module declarations |
| `ir.rs` | 8.7KB | Structural EXRAIL IR types (`ExrailProgram`, `Sequence`, `EventHandler`, `Inst`) |
| `lower.rs` | 27.4KB | MIR→EXRAIL lowering |
| `render.rs` | 13.3KB | EXRAIL text output rendering |
| `verify.rs` | 16.9KB | EXRAIL output verification |
| `tests.rs` | 41.2KB | EXRAIL-specific tests |

#### `recode/` — 12 files

In-progress semantic analysis rewrite (replaces `semantic/`):

| File | Purpose |
|------|---------|
| `mod.rs` | Module declarations |
| `env.rs` | `Env` — compiler environment/context (18.5KB) |
| `ctx.rs` | `ModuleCtx` — per-module type-checking context |
| `module_tree.rs` | `ModuleKind`, `FileModule`, `FolderModule` |
| `namespace.rs` | Namespace resolution (7.2KB) |
| `resolve.rs` | Name resolver (9.0KB) |
| `rib.rs` | Rib stack implementation |
| `store.rs` | Definition store |
| `ty.rs` | Type definitions (BindDef) |
| `typechecker.rs` | Type checker (3.3KB) |
| `id_vec.rs` | `Id` and `IdVec` types for arena-backed indexed storage |
| `hir.rs` | HIR stub (58B — placeholder) |

#### `pretty/` — 4 files

AST pretty printer:

| File | Purpose |
|------|---------|
| `mod.rs` | `DisplayWith` trait, `PrettyCtx`, `Ast` wrapper — 24.7KB |
| `decl.rs` | Declaration formatting — 9.2KB |
| `expr.rs` | Expression formatting — 5.2KB |
| `stmt.rs` | Statement formatting — 2.1KB |

#### `stdlib/` — 5 embedded `.rail` files

Embedded at compile time via `include_str!` in `stdlib.rs`:

| File | Size | Purpose |
|------|------|---------|
| `prelude.rail` | 733B | 12 EXRAIL intrinsic procedure declarations (`#[intrinsic(Name)]`) |
| `turnout.rail` | 142B | Turnout device type |
| `signal.rail` | 188B | Signal device type |
| `sensor.rail` | 84B | Sensor device type |
| `loco.rail` | 447B | Loco device type |

---

## railc: The CLI Binary

**Entry Point:** `railc/src/main.rs` (79 lines, 2.5KB)

Small binary that:
1. Parses CLI args for source file path
2. Creates a `Session`, calls `session.compile()`
3. On success: prints pipeline statistics (procedures, resolutions, MIR blocks, EXRAIL sequences)
4. On error: reads source, converts `CompileError` to diagnostics, renders via ariadne

**Other files:**
- `lib.rs` (210B) — placeholder library root with a stub `add()` function and a unit test
- `render.rs` (1.0KB) — Diagnostic rendering using ariadne

**Dependencies:** `rail-core`, `ariadne`, `bumpalo`

---

## Test Organization

### Integration Tests (`rail-core/tests/`)

```
tests/
├── e2e.rs                    # Top-level mod: includes e2e/ submodules via #[path]
├── intrinsic_smoke.rs        # Intrinsic EXRAIL smoke tests
├── e2e/
│   ├── working.rs            # Main working E2E tests (48.4KB)
│   ├── compatibility.rs      # Feature-gated compatibility tests (cfg = e2e-compat)
│   ├── helpers.rs            # E2E test helpers
│   └── error_catalog.md      # Error catalog documentation
├── helpers/                  # (empty — reserved)
├── crashes/                  # (empty — reserved)
├── fixtures/                 # (empty — reserved)
├── exrail_fixtures/          # (empty — reserved)
├── regression/               # (empty — reserved)
└── snapshots/                # (empty — reserved)
```

**Test module inclusion pattern** (`tests/e2e.rs`):
```rust
#[path = "e2e/helpers.rs"] mod helpers;
#[path = "e2e/working.rs"]  pub mod working;
#[cfg(feature = "e2e-compat")]
#[path = "e2e/compatibility.rs"] pub mod compatibility;
```

Test subdirectories use `#[path]` attributes rather than the conventional `tests/` directory-as-crate pattern. This keeps all test code within the `rail-core` test binary while organizing it into subdirectories.

The empty directories (`crashes/`, `fixtures/`, `exrail_fixtures/`, `regression/`, `snapshots/`) appear to be scaffolding for future test infrastructure.

---

## Supporting Directories

### `docs/`
- `RAIL_SYNTAX.md` (23.3KB) — Full language syntax reference

### `proposals/`
- `loco-context-design.md` (23.5KB) — Design proposal for loco context feature

### `research/`
- `cs-structure-map.md` — CommandStation structure map
- `exrail-spec.md` — EXRAIL specification
- `exrail-runtime.md` — EXRAIL runtime behavior
- `exrail-quirks.md` — EXRAIL edge cases and quirks
- `exrail-syntax-notes.md` — EXRAIL syntax notes
- `ex-controller-integration.md` — EX-Controller integration notes
- `examples/myAutomation.example.h` — Example automation header

### `scripts/`
- `scrape_myautomation/` — Independent Rust workspace (edition 2021) with a data scraping tool using reqwest + tokio. Has its own `Cargo.toml`, `Cargo.lock`, and a pool of scraped header files.

### `.github/`
- `workflows/ci.yml` — CI pipeline
- `ISSUE_TEMPLATE/` — Bug report and feature request templates
- `PULL_REQUEST_TEMPLATE.md` — PR template
- `CODEOWNERS` — Code ownership assignments
- `dependabot.yml` — Dependabot configuration
- `FUNDING.yml` — GitHub funding configuration

---

## Module Organization Principles

1. **Single responsibility per directory.** Each compiler phase has its own directory: `parser/`, `semantic/`, `optimizer/`, `codegen/`.

2. **Deeper submodules for non-trivial phases.** `optimizer/` has a `passes/` subdirectory because it has 6 distinct optimization passes. `codegen/` has `exrail/` because EXRAIL is the only codegen target (and may gain more targets later).

3. **A separate rewrite module (`recode/`)** lives alongside the existing `semantic/` module. This is a semantic analysis rewrite that has not yet replaced `semantic/`. Both are public modules in `lib.rs`.

4. **`mod.rs` as thin declaration file.** In every directory, `mod.rs` declares submodules and shared infrastructure types. Individual files contain focused implementations. Example: `parser/mod.rs` defines `NodeId`, `NodeIdGen`, `ParseState`; each other file in `parser/` is one grammar production.

5. **One file per compiler phase concept.** `semantic/` has separate files for resolver, resolution types, resolution errors, import loading, scope, HIR, IR, type builder, type checker, type check errors, and session orchestration.

6. **Embedded stdlib as `.rail` source.** Standard library is not Rust code — it's Rail source files embedded via `include_str!`, parsed as virtual modules during compilation.

---

## Code Size Summary

| Module | Files | Lines (approx) |
|--------|-------|----------------|
| `semantic/` | 13 | ~152,000 |
| `parser/` | 14 | ~74,000 |
| `optimizer/` (incl. passes) | 10 | ~196,000 |
| `codegen/` (incl. exrail) | 7 | ~118,000 |
| `recode/` | 12 | ~54,000 |
| `pretty/` | 4 | ~41,000 |
| Top-level src files | 7 | ~46,000 |
| `stdlib/` (.rail files) | 5 | ~1,600 |
| `railc/src/` | 3 | ~3,700 |
| **Total** | **~75** | **~686,000** |
