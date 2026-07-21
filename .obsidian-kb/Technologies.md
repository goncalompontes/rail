# Technologies

This document catalogs every technology, crate, and tool used by the Rail project, with justification for each choice.

## Rust Programming Language

| Property | Value |
|---|---|
| Channel | **Nightly** (required by dependency features, not by explicit `#![feature]` gates) |
| Edition | 2024 |
| Key paradigm | Ownership, borrowing, zero-cost abstractions, algebraic types |

**Why Rust:** Safety (no null pointers, no dangling references), performance (zero-cost abstractions, no GC), and algebraic types (`enum` + pattern matching) that naturally model AST nodes, IR variants, and error types.

## Core Compiler Dependencies

### logos 0.16 (Lexer)

A zero-copy, compile-time-generated lexer. Token types are defined as a Rust enum with derive macros:

```rust
#[derive(Logos)]
pub enum Token {
    #[token("if")]
    If,
    #[regex("[0-9]+", |lex| lex.slice().parse())]
    Int(i64),
    // ...
}
```

Produces efficient tokenization with O(n) time and minimal allocation. Supports error recovery via `Token::Error`.

### chumsky 0.13 (Parser)

A combinatory parser library for Rust. Features used:
- **Pratt parser** for expression precedence (operator levels 0-4)
- **`either`** feature for error recovery (continue parsing after errors)
- `SimpleSpan` for source location tracking
- Rich error type that feeds into [[ErrorModel#Diagnostic|Diagnostic]]

Parser combinators mirror grammar productions 1:1 (e.g., `parse_expr()`, `parse_block()`, `parse_proc_def()`), making the grammar visible in code.

### bumpalo 3 (Arena Allocation)

A bump allocator for Rust. All [[AST]] nodes live in a `Bump` arena:

```rust
let arena = Bump::new();
let expr = arena.alloc(Expr { kind, span, id });
```

**Advantages:**
- Single-pointer allocation (O(1) per node)
- No individual deallocation — entire arena freed at once
- Cache-friendly contiguous allocation order
- All AST nodes share lifetime `'prog`, simplifying borrows

### lasso 0.7 (String Interning)

A fast, multi-threaded string interner. Every identifier, type name, and string literal is reduced to a `Spur` (a lightweight `u32` handle):

```rust
let spur: Spur = interner::intern("turnout");
let resolved: &str = interner::resolve(spur);
```

`Spur` comparison is O(1) (integer comparison), and memory is deduplicated.

### ariadne 0.6 (Error Rendering)

Produces rich terminal diagnostics with source snippets and underlines:

```
error: unresolved name `bar`
  ┌─ main.rail:1:15
  │
1 │ proc foo() { bar(); }
  │              ^^^
```

Consumes [[ErrorModel#Diagnostic|Diagnostic]] types from the library and renders them via `ariadne::Report`.

### serde + toml 0.8 (Configuration)

Used for [[HardwareConfig]] serialization/deserialization:
- `serde` (derive feature) drives the impl
- `toml` (0.8) parses `hardware.toml`

### walkdir 2 (Filesystem)

Discovers `.rail` source files recursively in a project directory during [[NameResolution|Env::build()]].

## CLI Dependencies

### clap 4 (Argument Parsing)

Derive-based CLI: `#[derive(Parser)]` on command structs. Generates help text, subcommand dispatch, and flag parsing.

### dialoguer 0.11 (Interactive Prompts)

Used by `config board add` and `config instance add` for interactive wizards: text input, selection menus, confirmations.

### toml_edit 0.22 (TOML Editing)

Round-trip-safe TOML editing for `hardware.toml`. Unlike `toml` (read-only), `toml_edit` preserves comments and formatting.

## Infrastructure

### GitHub Actions (CI)

`.github/workflows/ci.yml` — matrix build across 3 OS × 2 Rust channels. Runs build, test, clippy, fmt.

### Rust Analyzer (IDE)

No configuration file present, but standard Rust project structure means rust-analyzer works out of the box. Used for development.

## Deferred / Considered But Not Used

| Technology | Status | Reason |
|---|---|---|
| `lalrpop` | Rejected | LR parser generator; combinators preferred for flexibility |
| `pest` | Rejected | PEG parser; chumsky chosen for error recovery support |
| `logos` 0.15 | Upgraded | Project uses 0.16 |
| `ariadne` 0.5 | Upgraded | Project uses 0.6 |
| `lsp-server` | Deferred | LSP support planned but not implemented |
| `wasm-pack` | Deferred | WebAssembly build planned but not implemented |
| `slotmap` | Partially replaced | Legacy slot maps partially replaced by [[Core/IdSystem\|IdVec]] |

## Clarification: `logos` Channel Requirement

The `logos` crate uses `syn` with nightly features, which is why the project requires Rust **nightly**. There are no explicit `#![feature(...)]` gates in the crate itself — the nightly requirement is purely from dependency feature usage.
