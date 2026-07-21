# Shared Utility Types

**Files:** `loco-core/src/shared/`, `loco-core/src/unit/`

## Interner

[[Core/StringInterner]] — global string interning via `lasso`. Converts all identifiers and string literals to `Spur` handles.

## SimpleSpan

```rust
#[derive(Clone, Copy, PartialEq, Eq)]
pub struct SimpleSpan {
    pub start: usize,  // Byte offset in source
    pub end: usize,
}
```

Used everywhere for error reporting: [[AST]], [[ErrorModel#Diagnostic|Diagnostic]], [[ErrorModel#CompileError|CompileError]], [[Semantic/HirBuilder|HirExpr]].

## Diagnostic

```rust
pub struct Diagnostic {
    pub span: Range<usize>,
    pub message: String,
    pub notes: Vec<String>,
}
```

A lightweight diagnostic that bridges library errors and CLI rendering. Each pipeline error type (`CompileError`, `LowerError`, `LexError`) implements `From<...> for Diagnostic`.

The CLI converts `Diagnostic` into `ariadne::Report` for rich terminal display with source snippets.

## Type Conversions

```rust
impl From<CompileError> for Diagnostic { ... }
impl From<LowerError> for Diagnostic { ... }
impl From<LexError> for Diagnostic { ... }
```

## Unit (Test Utilities)

**File:** `loco-core/src/unit/`

Test utility module providing shared test fixtures, compilation helpers, and assertion functions used across the test suite.
