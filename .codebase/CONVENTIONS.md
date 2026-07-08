# Coding Conventions

## Rust Version & Toolchain

- **Edition**: 2024 (defined in workspace `Cargo.toml`)
- **Channel**: `nightly` (pinned in `rust-toolchain.toml`)
- **Components**: `rustfmt`, `clippy` required
- **Resolver**: v3 (workspace `Cargo.toml`)

## Lint Configuration

### Crate-level (`rail-core/src/lib.rs`)

```rust
// Enable pedantic clippy lints for high code quality
#![warn(clippy::pedantic)]
// Suppress lints that are too noisy for compiler code
#![allow(
    clippy::too_many_lines,          // compiler functions are inherently long
    clippy::module_name_repetitions, // rail-core naming is fine
    clippy::similar_names,           // overly strict for short variables
    clippy::cast_possible_truncation, // necessary for usize→u32 conversions
    clippy::cast_sign_loss,          // necessary for some conversions
    clippy::cast_precision_loss,     // necessary for int→float conversions
)]
```
Source: `rail-core/src/lib.rs:25-35`

### File-level suppressions

Used sparingly for domain-specific lints:

```rust
// codegen/exrail/lower.rs
#![allow(
    clippy::collapsible_if,
    clippy::collapsible_match,
    clippy::single_match
)]
```

```rust
// recode/env.rs
#[allow(clippy::missing_errors_doc)]
```
Source: `rail-core/src/codegen/exrail/lower.rs:7-11`, `rail-core/src/recode/env.rs:36`

## Naming Patterns

| Category | Convention | Example | Source |
|----------|-----------|---------|--------|
| Crates | kebab-case | `rail-core`, `railc` | `Cargo.toml` |
| Modules | snake_case | `pub mod lexer;` | `lib.rs:46` |
| Sub-module dirs | snake_case | `pub mod passes;` | `optimizer/mod.rs:8` |
| Structs | PascalCase | `NodeIdGen`, `ParseState` | `parser/mod.rs` |
| Enums | PascalCase | `Token`, `ExprKind`, `Op` | `lexer.rs:16`, `ast.rs:85`, `optimizer/mir.rs` |
| Enum variants | PascalCase | `Token::Let`, `Op::Binary` | `lexer.rs`, `optimizer/mir.rs` |
| Functions | snake_case | `lex()`, `intern()`, `resolve()` | `lexer.rs:175`, `interner.rs:17,26` |
| Methods | snake_case | `compile()`, `resolve()`, `check_program()` | `session.rs`, `resolver.rs`, `checker.rs` |
| Constants | UPPER_SNAKE_CASE | `MAX_ITERATIONS`, `VPIN_MAX` | `passes/mod.rs:178`, `verify.rs:27` |
| Type aliases | PascalCase | `Ty<'tcx>`, `Span`, `Diagnostics` | `type_builder.rs`, `lexer.rs:11`, `env.rs:26` |
| Error types | PascalCase + Error suffix | `LexError`, `TypeError`, `LowerError` | Various |
| Test helpers | snake_case | `parse_ok()`, `parse_err()` | `parser/program.rs:83,97` |
| Lifetime params | `'bump`, `'tcx`, `'src`, `'tok`, `'prog` | distinct per phase | Various |
| Error kind inner enums | PascalCase + Kind suffix | `LexErrorKind`, `TypeErrorKind`, `ResolutionErrorKind` | Various |

### Consistent enum pattern for errors

Errors are split into a `Kind` inner enum and a wrapper struct:

```rust
// ResolutionError wraps ResolutionErrorKind
pub struct ResolutionError {
    pub kind: ResolutionErrorKind,
    pub span: SimpleSpan,
}

pub enum ResolutionErrorKind {
    UnresolvedName(Spur),
    CircularImport(PathBuf),
    // ...
}

impl fmt::Display for ResolutionError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match &self.kind { /* ... */ }
    }
}
```
Source: `rail-core/src/semantic/resolution_error.rs:40-97`

## Module Organization

### Crate root (`lib.rs`)

- Module-level doc comment (`//!`) describing the pipeline (7 stages)
- Clippy attributes at the top
- `pub mod` declarations with one-line doc comments
- No `pub use` re-exports — modules accessed by path
- Source: `rail-core/src/lib.rs:1-58`

### Sub-module pattern

Each sub-module follows the pattern:
- `mod.rs` declares sub-modules with `pub mod`
- Individual concerns in separate files under the same directory
- Files import each other via `super::`

```
semantic/
├── mod.rs          # re-exports from sub-modules
├── checker.rs      # TypeChecker struct
├── error.rs        # TypeError, TypeErrorKind
├── hir.rs          # HIR types
├── ir.rs           # ProcTable, BindingTable
├── resolution.rs   # name resolution
├── resolution_error.rs # ResolutionError
├── session.rs      # Session orchestrator
├── type_builder.rs # Ty, TyKind, TypeInterner
└── type_check.rs   # re-export shim
```
Source: `rail-core/src/semantic/mod.rs` (re-exports from `checker`, `type_builder`, `error`)

### re-export shim pattern

Modules that split concerns across files use a thin `mod.rs` that just re-exports:

```rust
// semantic/type_check.rs — re-exports from submodules
pub use super::checker::*;
pub use super::error::*;
pub use super::type_builder::*;
```
Source: `rail-core/src/semantic/type_check.rs:1-10`

### Separator comments

Sections within files are visually separated with `// ── Section Name ──`:

```rust
// ── Type checker ────────────────────────────────────────────
// ── Error types ─────────────────────────────────────────────
// ── Tests ───────────────────────────────────────────────────
```
Source: `rail-core/src/semantic/checker.rs:35`, `rail-core/src/semantic/resolution_error.rs:25`, `rail-core/src/parser/program.rs:71`

## Import Style

```rust
// Standard library first
use std::collections::HashMap;
use std::path::Path;

// External crates grouped (alphabetical)
use bumpalo::Bump;
use chumsky::span::{SimpleSpan, Span};
use lasso::Spur;

// Internal crate imports with `crate::` prefix
use crate::ast::{Expr, Program, ProgramItem};
use crate::lexer::Token;
use crate::parser::NodeId;

// Super-module imports for sub-modules
use super::ir::DefKind;
use super::resolution::{ModuleData, ResolutionError, ResolvedDef};
```
Source: `rail-core/src/semantic/checker.rs:10-33`, `rail-core/src/semantic/session.rs:11-30`

- Groups separated by blank lines
- Within groups, items sorted alphabetically
- Star imports (`use super::*`) used only in re-export shims and test modules

## Error Handling Patterns

### Custom error enums (no thiserror/anyhow)

All error types are hand-written with manual `Display` impls. No `thiserror` or `anyhow` in dependencies.

```rust
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum VerifyError {
    UndefinedSequence(SequenceId),
    UndefinedTurnout(TurnoutId),
    DuplicateSequence(SequenceId),
    VpinOutOfRange(VPin, u16, u16),
    DeadCodeAfterReturn,
    // ...
}
```
Source: `rail-core/src/codegen/exrail/verify.rs:50-79`

### Error collection (not early abort)

All errors from a phase are collected into a `Vec`:

```rust
pub enum CompileError<'bump> {
    Resolution(Vec<ResolutionError>),
    TypeCheck(Vec<TypeError<'bump>>),
    Lower(Vec<LowerError>),
}
```
Source: `rail-core/src/semantic/session.rs:60-64`

### Error → Diagnostic conversion

Each error type implements `From<ErrorType> for Diagnostic`:

```rust
impl From<ResolutionError> for Diagnostic { /* ... */ }
impl From<TypeError<'_>> for Diagnostic { /* ... */ }
impl From<LowerError> for Diagnostic { /* ... */ }
impl From<LexError> for Diagnostic { /* ... */ }
```
Source: `rail-core/src/diagnostic.rs:27-64`

### std::error::Error impl

Errors that need it implement `std::error::Error` with an empty body:

```rust
impl std::error::Error for ResolutionError {}
impl std::error::Error for OptimizeError {}
```
Source: `rail-core/src/semantic/resolution_error.rs:99`, `rail-core/src/optimizer/passes/mod.rs:154`

### No unwrap() in library code

- `unwrap()` is only used in test code
- Library code returns `Result` or uses `expect()` with descriptive messages
- Interner functions document panic invariants in doc comments:
  ```rust
  /// # Panics
  /// Panics if `spur` was not produced by [`intern`] (should never happen in
  /// correct usage of the compiler pipeline).
  ```
  Source: `rail-core/src/interner.rs:26-28`

### `#[must_use]` on pure functions

Functions that return a value without side effects are annotated `#[must_use]`:

```rust
#[must_use]
pub fn new() -> Self { /* ... */ }

#[must_use]
pub const fn as_u32(self) -> u32 { self.0 }
```
Source: `rail-core/src/parser/mod.rs:66-76`, `rail-core/src/semantic/ir.rs:95-96`

## Arena Allocation Pattern

All AST nodes are allocated in a `bumpalo::Bump` arena:

```rust
// ParseState bundles arena + NodeIdGen
pub struct ParseState<'bump> {
    pub arena: &'bump Bump,
    id_gen: NodeIdGen,
}
```
Source: `rail-core/src/parser/mod.rs:115-118`

### rustc-style arena pattern

The expression handle is `Copy`-sized, pointing into the arena:

```rust
pub struct Expr<'bump, S = SimpleSpan> {
    pub kind: &'bump ExprKind<'bump, S>,
    pub span: S,
    pub id: NodeId,
}
```
Source: `rail-core/src/ast.rs:59-63`

Doc comment explicitly notes this: "this is the standard rustc pattern: the enum data is behind a `&` into the arena, and the handle is what you thread through visitors and transformers."

## NodeId Pattern

Every AST node carries a `NodeId` (newtype over `u32`) assigned during parsing:

```rust
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct NodeId(u32);

// Generated by NodeIdGen (Cell<u32> — cheaper than AtomicU32)
pub struct NodeIdGen {
    next: Cell<u32>,
}
```
Source: `rail-core/src/parser/mod.rs:58-106`

## Type System Patterns

### Hash-consed types

Types are interned via a `TypeInterner` that uses a `Bump` arena + dedup HashMap:

```rust
pub type Ty<'tcx> = &'tcx TyKind<'tcx>;

pub struct TypeInterner<'tcx> {
    arena: &'tcx Bump,
    types: HashMap<u64, Ty<'tcx>>, // hash → type ref
}
```
Source: `rail-core/src/semantic/type_builder.rs`

### SlotMap key pattern

Procedure and binding IDs are `slotmap` newtype keys:

```rust
new_key_type! {
    pub struct ProcId;
    pub struct BindingId;
    pub struct DefId;
}
```
Source: `rail-core/src/semantic/ir.rs`

### Newtype ID macro

The EXRAIL codegen defines IDs with a local macro:

```rust
macro_rules! id_newtype_u32 {
    ($name:ident) => {
        #[derive(Debug, Clone, Copy, PartialEq, Eq)]
        pub struct $name(pub u32);
        impl From<u32> for $name { /* ... */ }
    };
}
```
Source: `rail-core/src/codegen/exrail/mod.rs:15-26`

## Optimization Pass Pattern

### Visitor / fold pattern

MIR optimization uses visitor functions on enums and fold passes that iterate to fixpoint:

```rust
impl<'tcx> Op<'tcx> {
    // Walk all value operands mutably, calling f for each
    pub fn walk_operands_mut(&mut self, f: &mut impl FnMut(&mut Value<'tcx>) -> bool) -> bool {
        let mut changed = false;
        match self { /* ... */ }
        changed
    }
}
```
Source: `rail-core/src/optimizer/passes/visit.rs:15-48`

### Fixpoint iteration with limit

```rust
const MAX_ITERATIONS: usize = 10;

// loops: changed = f(); if !changed { break; } iterations += 1; if iterations > MAX_ITERATIONS { break; }
```
Source: `rail-core/src/optimizer/passes/mod.rs:178`

### Call graph analysis

Kahn's algorithm for topological sort, BFS for reachability analysis:
Source: `rail-core/src/optimizer/passes/mod.rs:25-131`

## Doc Comment Conventions

### Module-level (`//!`)

Describe purpose, sub-modules, and usage:

```rust
//! # Rail Core
//!
//! A compiler for the Rail DSL, targeting DCC-EX `CommandStation` EXRAIL.
//!
//! The compilation pipeline:
//! 1. **Lexer** — tokenizes Rail source into tokens
//! 2. **Parser** — parses tokens into an arena-allocated AST
//! ...
```
Source: `rail-core/src/lib.rs:1-13`

### Item-level (`///`)

- All public items have doc comments
- Struct fields documented inline with `///` on the field
- `# Errors` section for functions returning `Result`
- `# Panics` section for functions that can panic (e.g., `interner::resolve`)
- `#[must_use]` for pure functions

```rust
/// Compile a rail program from a source directory.
///
/// # Errors
/// Returns `CompileError` if parsing or resolution fails.
```
Source: `rail-core/src/semantic/session.rs`

### No boilerplate file headers

No copyright headers or license blocks. Files start directly with doc comments or code. The first line of a source file is either `//!` (module doc) or a `use` statement (for non-module files).

## Test Patterns

### Co-located tests

Unit tests live in `#[cfg(test)] mod tests { use super::*; }` at the bottom of the source file they test:

```rust
// parser/program.rs
#[cfg(test)]
mod tests {
    use bumpalo::Bump;
    use chumsky::Parser;
    use crate::lexer::lex;
    use crate::parser::ParseState;
    use super::program_parser;

    fn parse_ok(source: &str) { /* ... */ }
    fn parse_err(source: &str) { /* ... */ }

    #[test]
    fn proc_empty() { parse_ok("proc foo() { }"); }

    #[test]
    fn proc_missing_body() { parse_err("proc foo()"); }
}
```
Source: `rail-core/src/parser/program.rs:73-158`

### Test helper functions

Dedicated helpers build up the common arrange step:

- `parse_ok(source)` — asserts successful parsing
- `parse_err(source)` — asserts parse failure
- Helpers use `Bump::new()` and `ParseState::new(&arena)` in each call

### Test naming

Tests are named `snake_case` describing behavior:

```
import_wildcard, import_selected, import_empty_path
proc_empty, proc_with_params, proc_with_ret, proc_pub, proc_with_body
composite_empty, composite_with_field, composite_with_proc
actor_empty, actor_start_state
```
Source: `rail-core/src/parser/program.rs:113-218`

### Ignored tests

Tests for unimplemented features use `#[ignore = "reason"]`:

```rust
#[ignore = "if-expression parser not implemented yet"]
fn test_mir_if_diamond() { /* ... */ }
```
Source: `rail-core/src/optimizer/mir.rs` (reference from existing ARCHITECTURE docs)

### AAA pattern consistently

Arrange-Act-Assert is used in all tests, with some multi-test files using arrange within helpers.

## String Interning

Global interner via `lasso::ThreadedRodeo<Spur>`:

```rust
static INTERNER: LazyLock<ThreadedRodeo<Spur>> = LazyLock::new(ThreadedRodeo::new);

pub fn intern(s: &str) -> Spur { /* ... */ }
pub fn resolve(spur: Spur) -> &'static str { /* ... */ }
```
Source: `rail-core/src/interner.rs:11-28`

## Code Formatting

No `rustfmt.toml` exists — uses `rustfmt` defaults. This means:
- 100-character line width (default)
- 4-space indentation
- Standard rustfmt style

## Dependencies

### rail-core (library)
| Dep | Version | Purpose |
|-----|---------|---------|
| `lasso` | 0.7.3 | String interning (`ThreadedRodeo<Spur>`) |
| `logos` | 0.16.1 | Lexer generation |
| `chumsky` | 0.13.0 | Parser combinators (features: `pratt`, `either`) |
| `bumpalo` | 3.20.3 | Arena allocation (features: `collections`) |
| `either` | 1.16.0 | Either type |
| `slotmap` | 1.1.1 | Handle-map data structure for IR |
| `smolvec` | 1.0.0 | Small-vector optimization |
| `walkdir` | 2.5.0 | Directory traversal for module discovery |
| `ariadne` | 0.6.0 | Rich diagnostic rendering |

### railc (CLI)
| Dep | Purpose |
|-----|---------|
| `rail-core` | (path dep) |
| `ariadne` | 0.4 — Diagnostic rendering |
| `bumpalo` | 3 — Arena allocation |

**Notably absent:** No `thiserror`, `anyhow`, `serde`, `log`, `tracing`, `rayon`, or `tokio` dependencies. The project uses hand-written error types, no serialization, no logging framework, and is single-threaded.

## Miscellaneous Patterns

### Single-threaded design

- `NodeIdGen` uses `Cell<u32>` (not `AtomicU32`) because parsing is single-threaded
- The interner uses `ThreadedRodeo` (thread-safe) but is a global singleton
- No `rayon`, `tokio`, or threading primitives

### No logging

No `log`, `tracing`, or `env_logger` crates. Debugging relies on `println!`, `eprintln!`, and debug assertions.

### String interning IDs

Interned strings (`Spur`) are used for identifiers, while string literals use `&str` borrowing from source:
- `Ident.name: Spur` — interned identifier
- `Token::String(&'src str)` — borrowed from source (lexer)
- `Token::Ident(&'src str)` — borrowed from source (lexer), interned later by parser

### `pub(super)` visibility

Sub-modules use `pub(super)` for items shared within the parent module but not exposed outside:

```rust
pub(super) fn item_parser<'tok, 'src, 'bump, I, P>(/* ... */) -> BoxedParser<'tok, 'src, 'bump, I, ProgramItem<'bump>>
```
Source: `rail-core/src/parser/program.rs:19`

### Feature flags

A single feature in `Cargo.toml`:
```toml
[features]
e2e-compat = []
```
Used for end-to-end compatibility testing.
