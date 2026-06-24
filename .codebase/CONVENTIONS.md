# Coding Conventions

> Derived from source files, Cargo.toml, and `.mise.toml`.

## Rust Edition & Toolchain

| Property | Value | Source |
|----------|-------|--------|
| Edition | `2024` | `rail-core/Cargo.toml:4`, `railc/Cargo.toml:4` |
| Toolchain | `nightly` (via mise) | `.mise.toml:2` |
| No rust-toolchain.toml | Not present | Glob found none |

## Build System

- **Workspace root**: `Cargo.toml` with members `["rail-core", "railc"]`
- **No rustfmt config**: No `.rustfmt.toml` at any level in the project
- **No clippy config**: No `clippy.toml` at any level in the project
- **No `.editorconfig`**: Not present

## Dependency Style

Dependencies use exact semver versions with optional features enabled inline:

```toml
# rail-core/Cargo.toml:7-15
lasso = { version = "0.7.3", features = ["multi-threaded"] }
logos = "0.16.1"
chumsky = { version = "0.13.0", features = ["pratt", "either"] }
bumpalo = { version = "3.20.3", features = ["collections"] }
```

Dev-dependencies are co-located (no `[dev-dependencies]` section found yet).

## Naming Conventions

| Category | Convention | Example | Source |
|----------|-----------|---------|--------|
| Types / structs / enums | `PascalCase` | `Ident`, `ExprKind`, `ParseState`, `NodeId` | `ast.rs:29`, `parser/mod.rs:58` |
| Enum variants | `PascalCase` | `ExprKind::Lit`, `Token::LeftBrace`, `Stmt::Binding` | `ast.rs:82`, `lexer.rs:16` |
| Functions | `snake_case` | `intern()`, `resolve()`, `lex()`, `lex_to_vec()` | `interner.rs:6`, `lexer.rs:128` |
| Public functions | `snake_case` | `lex_to_vec()`, `token_stream()`, `program_parser()` | `lexer.rs:135`, `program.rs:51` |
| Module-level functions | `snake_case` with `_parser` suffix for sub-parsers | `literal_parser()`, `ident_parser()`, `block_parser()` | `expr.rs:25`, `stmt.rs:19` |
| Fields | `snake_case` | `pub name: Spur`, `pub span: S`, `id_gen: NodeIdGen` | `ast.rs:30-32`, `parser/mod.rs:91` |
| Constants / statics | `SCREAMING_SNAKE_CASE` | `static INTERNER: LazyLock<ThreadedRodeo<Spur>>` | `interner.rs:4` |
| Type aliases | `PascalCase` | `pub type Span`, `pub type Error`, `pub type Extra`, `pub type BoxedParser` | `lexer.rs:11`, `parser/mod.rs:27` |
| Lifetimes | single lowercase letter | `'bump`, `'src`, `'tok` | `ast.rs:49`, `lexer.rs:128` |
| Generic type params | single uppercase letter | `S` (span), `I` (input), `P` (parser) | `ast.rs:29`, `expr.rs:25` |

### File and Directory Naming

- Source files use `snake_case.rs`: `ast.rs`, `lexer.rs`, `interner.rs`, `pretty.rs`
- Directory modules use `mod.rs` inside `snake_case/` directories: `parser/mod.rs`, `semantic/mod.rs`
- Sub-directories: `parser/`, `semantic/`

## Module Organization

### Crate Structure

```
rail-core/           # Library crate
  src/
    lib.rs           # Top-level: declares public modules
    ast.rs           # AST type definitions
    interner.rs      # Global string interner
    lexer.rs         # Token definitions + lexing functions
    parser/          # Parser combinator sub-modules
      mod.rs         # ParseState, NodeId, type aliases
      actor.rs       # Actor definition parser
      binding.rs     # Binding declaration parser
      composite.rs   # Composite definition parser
      expr.rs        # Expression and identifier parsers
      import.rs      # Import declaration parser
      proc.rs        # Procedure definition parser
      program.rs     # Top-level program parser
      startup.rs     # Startup block parser
      stmt.rs        # Block and statement parsers
      types.rs       # Type and path identifier parsers
    pretty.rs        # AST pretty-printer (DisplayWith trait)
    semantic/
      mod.rs         # Public module declarations
      resolution.rs  # Name resolution (Resolver, Rib)
      session.rs     # Compilation session orchestrator
    unit.rs          # Empty placeholder

railc/               # Binary crate
  src/
    lib.rs           # Single function + tests (placeholder)
```

### Module Declaration Pattern

Modules are declared in `lib.rs` (or the parent `mod.rs`) and defined in separate files — no inline module bodies:

```rust
// lib.rs:1-7
pub mod ast;
pub mod interner;
pub mod lexer;
pub mod parser;
pub mod pretty;
pub mod semantic;
pub mod unit;
```

### Sub-module Pattern

Parser sub-modules are `pub(super)` — only accessible within the `parser` module:

```rust
// parser/mod.rs:40-50
pub mod expr;
pub mod stmt;
pub mod actor;
pub mod binding;
pub mod composite;
pub mod import;
pub mod proc;
pub mod program;
pub mod startup;
pub mod types;
```

## Import Style

Imports are grouped with blank lines between: (1) standard library, (2) external crates, (3) crate-internal.

```rust
// resolution.rs:23-29
use std::{
    collections::{HashMap, HashSet},
    fs::File,
    io::Read,
    path::{Path, PathBuf},
};

use bumpalo::Bump;
use chumsky::{Parser, span::SimpleSpan};
use lasso::Spur;

use crate::{
    ast::*,
    interner,
    lexer,
    parser::{self, NodeId, ParseState},
};
```

- Asterisk (`*`) imports are used for `crate::ast::*` in parser and resolution code
- Otherwise, explicit imports are preferred
- `super::` used for intra-module imports (`use super::{BoxedParser, Extra, MapExtra}`)

## Error Handling Pattern

The project does **not** use `thiserror` or `anyhow` (not listed in dependencies). Instead, custom error enums with a `kind` field are used:

```rust
// resolution.rs:76-92
pub struct ResolutionError {
    pub kind: ResolutionErrorKind,
}

#[derive(Debug)]
pub enum ResolutionErrorKind {
    UnresolvedName(Spur),
    CircularImport(PathBuf),
    ModuleNotFound(PathBuf),
    ParseError(String),
    PrivateImport(Spur),
}
```

- Function results propagate with `Result<T, E>`, never `unwrap()` in production code
- `?` operator is used for propagation (see `resolution.rs:677`, `session.rs:76`)
- Errors are collected in `Vec` during passes, then checked at the end (resolution.rs pattern):
  ```rust
  // session.rs:92-114
  if !errors.is_empty() {
      let msg = errors.into_iter().map(|e| /* format */).join("\n");
      return Err(CompileError { message: msg });
  }
  ```
- `std::mem::take()` is used to move results out of `&mut self`:
  ```rust
  // resolution.rs:174-178
  (std::mem::take(&mut self.resolutions), std::mem::take(&mut self.modules), std::mem::take(&mut self.errors))
  ```
- No `panic!` in library code — only `expect()` in test code

## Code Patterns

### Arena Allocation (bumpalo)

All AST nodes are arena-allocated via `bumpalo::Bump`. Types use `&'bump` references:

```rust
// ast.rs:49-53
pub struct Expr<'bump, S = SimpleSpan> {
    pub kind: &'bump ExprKind<'bump, S>,
    pub span: S,
    pub id: NodeId,
}
```

### Parser Combinator Pattern (chumsky)

Parsers follow a consistent pattern with type parameters and `BoxedParser` return type:

```rust
// parser/expr.rs:25-31
pub(super) fn literal_parser<'tok, 'src, 'bump, I>()
-> BoxedParser<'tok, 'src, 'bump, I, Expr<'bump>>
where
    I: ValueInput<'tok, Token = Token<'src>, Span = SimpleSpan>,
    'src: 'tok,
    'bump: 'tok,
```

The `MapExtra` alias is used consistently in closures passed to `.map_with()`:

```rust
select! { Token::Int(n) => n as i64 }.map_with(
    |n, e: &mut MapExtra<'_, '_, I, Extra<'tok, 'src, 'bump>>| {
        let id = e.state().next_id();
        ExprKind::literal(e.state().arena, e.span(), Literal::Int(n), id)
    },
);
```

### Type Aliases for Common Types

Frequently repeated type combinations have aliases:

```rust
// parser/mod.rs:27-37
pub type Error<'tok, 'src> = Rich<'tok, Token<'src>>;
pub type Extra<'tok, 'src, 'bump> = extra::Full<Error<'tok, 'src>, ParseState<'bump>, ()>;
pub type MapExtra<'a, 'b, I, E> = chumsky::input::MapExtra<'a, 'b, I, E>;
pub type BoxedParser<'tok, 'src, 'bump, I, O> =
    chumsky::Boxed<'tok, 'tok, I, O, Extra<'tok, 'src, 'bump>>;
```

### Single-Threaded Cell-based ID Generation

```rust
// parser/mod.rs:66-68
pub struct NodeIdGen {
    next: Cell<u32>,
}
```

### Global Interner with LazyLock

```rust
// interner.rs:4-11
static INTERNER: LazyLock<ThreadedRodeo<Spur>> = LazyLock::new(ThreadedRodeo::new);

pub fn intern(s: &str) -> Spur { INTERNER.get_or_intern(s) }
pub fn resolve(spur: Spur) -> &'static str { INTERNER.resolve(&spur) }
```

### DisplayWith Trait (Alternative to Display)

Rather than implementing `std::fmt::Display` on AST types, a custom `DisplayWith` trait with context is used:

```rust
// pretty.rs:12-15
pub trait DisplayWith {
    type Ctx;
    fn fmt_with(&self, f: &mut fmt::Formatter<'_>, ctx: &mut Self::Ctx) -> fmt::Result;
}
```

### Section Marker Comments

Section dividers use `// ── name ─────────────────────────────` pattern:

```rust
// resolution.rs:41
// ── data types ─────────────────────────────────────────────

// parser/mod.rs:39
// sub-modules, one per grammar production:
```

Constructor grouping comments use `// -- comment --`:

```rust
// ast.rs:131
// ── Expr constructors (on ExprKind, return the Copy handle) ─────────

// ast.rs:143
// -- one constructor per variant, all accepting a NodeId -------------
```

## Documentation Conventions

### Module-level (`//!`)

Every module file has a doc comment explaining its purpose:

```rust
// ast.rs:1-12
//! ast types for rail programs.
//!
//! every ast node is generic over a span type `S` (defaults to [`SimpleSpan`]).
//! ...
```

### Item-level (`///`)

Public types, functions, and fields have doc comments:

```rust
// ast.rs:23-28
/// a named identifier: the interned name + source location + node id.
///
/// `Ident` is the smallest unit of name resolution. every use of an
/// identifier in the source (variable, type, function, state, field)
/// produces an `Ident` with a unique `NodeId`.
#[derive(Debug, Clone, PartialEq)]
pub struct Ident<S = SimpleSpan> { ... }
```

### Private Functions — Minimal or No Docs

Private functions and module-internal helpers may omit doc comments or use only an inline comment.

### Comments

- Lowercase sentences with period at end
- Multi-line comments start with lowercase
- Implementation notes and rationale are included (e.g., why `Cell<u32>` over `Arc<AtomicU32>`)
- No boilerplate file headers (copyright, license)
- No `// SAFETY:` comments found (no `unsafe` blocks were observed in production code)

## Testing Conventions

### Location

Unit tests are co-located inside the source file in a `#[cfg(test)] mod tests { }` block:

```rust
// lexer.rs:200-406
#[cfg(test)]
mod tests {
    use super::*;
    // ...
}
```

No separate `tests/` integration test directory found yet.

### Test Helpers

Each module defines module-level test helpers. Common patterns:

```rust
// lexer.rs:204-206
fn collect(source: &str) -> Vec<Token<'_>> {
    lex(source).map(|(tok, _)| tok).collect()
}

// parser/program.rs:87-99
fn parse_ok(source: &str) { ... }
fn parse_err(source: &str) { ... }

// semantic/resolution.rs:719-731
fn resolve_source(source: &str) -> (HashMap<NodeId, ResolvedDef>, Vec<ResolutionError>) { ... }

// pretty.rs:542-585
fn s() -> SimpleSpan { (0..0).into() }
fn nid() -> crate::parser::NodeId { crate::parser::NodeId(0) }
fn ident(name: &str) -> Ident<SimpleSpan> { ... }
fn es(arena, kind) -> Expr { ... }
```

### Test Naming

Test functions use the `test_` prefix with `snake_case`:

```rust
#[test]
fn test_keywords() { ... }
#[test]
fn test_punctuation() { ... }
#[test]
fn test_spans() { ... }
```

Some tests omit the `test_` prefix when they are in a nested test module:

```rust
#[test]
fn empty_program() { ... }
#[test]
fn import_wildcard() { ... }
#[test]
fn proc_with_params() { ... }
```

### Assertion Style

- `assert!(condition)` for boolean checks
- `assert_eq!(actual, expected)` for equality comparisons
- `match` + `assert!(matches!(...))` for enum variant matching
- `panic!("message")` for explicit test failure with context
- Error message patterns: `"parse failed for {source:?}: {e:?}"`, `"expected {thing}, got {actual:?}"`

## Crate Dependencies (rail-core)

| Crate | Version | Purpose |
|-------|---------|---------|
| `lasso` | 0.7.3 | String interning (multi-threaded) |
| `logos` | 0.16.1 | Lexer generation |
| `chumsky` | 0.13.0 | Parser combinators (pratt, either) |
| `ariadne` | 0.6.0 | Error diagnostics |
| `bumpalo` | 3.20.3 | Arena allocation (collections) |
| `either` | 1.16.0 | Either type |
| `indexmap` | 2.14.0 | Insertion-ordered map |
| `slotmap` | 1.1.1 | Slot-based storage (not yet used in observed code) |
| `itertools` | 0.15.0 | Iterator extensions |

**railc**: No dependencies yet.
