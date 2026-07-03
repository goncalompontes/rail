# Plan: Improve diagnostic quality

**Phase:** 14
**Created:** 2026-06-26T20:10:00Z
**Status:** confirmed

## Decision Trace

| D-ID | Topic | Plan Coverage |
|------|-------|---------------|
| D-01 | Scope | All 9 waves thread spans through every compiler stage directly in IR types |
| D-02 | Rendering | ariadne in railc only; to_report() on error types |
| D-03 | Acceptance | 8 gates verified after each wave |
| D-04 | Exclusions | Error codes, warnings, LSP, multi-file nav excluded |

## Execution Strategy

- Stage-by-stage, in dependency order: Lexer → Parser → Resolution → Type Checker → HIR → MIR → CLI rendering
- Spans carried directly in IR types (no side table)
- Each wave independently verifiable with cargo check

## Waves

### Wave 1: Lexer Error Type

**Files:** rail-core/src/lexer.rs
**Trace:** D-01 (lexer stage), D-03 (gate 3: meaningful spans)

Add a `LexError` type with span:
- Create `LexError { span: SimpleSpan, kind: LexErrorKind }` where LexErrorKind has variants for invalid characters, unexpected tokens
- `Token::Error` currently exists on the token enum — a dedicated error type is richer
- Add `lex_with_errors()` fallible entry point alongside existing `lex()`
- Keep backward compatibility: existing `lex()` can panic on errors or return `Vec<(Token, Span)>`

**Verify:** cargo check && cargo test -p rail-core

### Wave 2: Parser Error Boundary

**Files:** rail-core/src/semantic/import_loader.rs, rail-core/src/semantic/resolution_error.rs
**Trace:** D-01 (parser boundary), D-03 (gate 5)

Currently `parse_file()` converts chumsky's `Rich<Token>` error to `ResolutionError::ParseError(String)` losing all structured info.

- Update `ResolutionErrorKind::ParseError` to carry `(String, Option<SimpleSpan>)` instead of just `String`
- Update `import_loader.rs` to extract the span from chumsky's `Rich` and pass it through
- Update `Display` impl for ParseError to include span info

**Verify:** cargo check && cargo test -p rail-core

### Wave 3: Resolution Spans

**Files:** rail-core/src/semantic/resolution_error.rs, rail-core/src/semantic/resolver.rs
**Trace:** D-01 (resolution stage), D-03 (gate 3: meaningful spans)

Currently `ResolutionError` has NO span field. AST nodes carry spans on their Ident/Expr/Stmt etc.

- Add `span: SimpleSpan` field to `ResolutionError` struct
- In `resolver.rs`, every error construction site has access to AST nodes that carry `.span` — capture it
- Error sites to update: UnresolvedName (ident has span), CircularImport (path), ModuleNotFound, PrivateImport, etc.
- Update `Display` impl to include span location

**Verify:** cargo check && cargo test -p rail-core

### Wave 4: Type Checker Spans

**Files:** rail-core/src/semantic/checker.rs
**Trace:** D-01 (type checker stage), D-03 (gate 3: no 0..0)

Currently `TypeError` has `span: SimpleSpan` but nearly all sites pass `SimpleSpan::new((), 0..0)`.

- Search for ALL `SimpleSpan::new((), 0..0)` in checker.rs — these should be replaced with `expr.span`, `proc.name.span`, `ident.span`, etc.
- At each of the 17+ error construction sites, the relevant AST node is in scope with a real span
- After the fix, grep for `0..0` in semantic/ should return zero results

**Verify:** cargo check && cargo test -p rail-core && grep "0\.\.0" rail-core/src/semantic/checker.rs (should return 0)

### Wave 5: HIR Span Fields

**Files:** rail-core/src/semantic/hir.rs, rail-core/src/semantic/checker.rs
**Trace:** D-01 (HIR stage), D-03 (gate 6)

HIR types currently have NO span fields:
```rust
pub struct HirExpr<'tcx> { pub kind: HirExprKind<'tcx>, pub ty: Ty<'tcx> }
pub struct HirBlock<'tcx> { pub stmts: Vec<HirStmt<'tcx>> }
pub enum HirStmt<'tcx> { Expr(HirExpr<'tcx>), Block(HirBlock<'tcx>), Binding { name: Spur, value: HirExpr<'tcx> } }
```

- Add `pub span: SimpleSpan` to `HirExpr`
- Add `pub span: SimpleSpan` to `HirBlock` (or `Option<SimpleSpan>` since blocks may be synthetic)
- Add `span: SimpleSpan` to `HirStmt::Binding` variant
- In `checker.rs`, populate these spans when constructing HIR (the checker already has the AST nodes with spans)
- Update MIR lowering code in `mir.rs` that destructures HIR to handle the new span field

**Verify:** cargo check && cargo test -p rail-core

### Wave 6: MIR Lowering Spans

**Files:** rail-core/src/optimizer/types.rs, rail-core/src/optimizer/mir.rs
**Trace:** D-01 (MIR stage), D-03 (gate 3: meaningful spans)

Currently `LowerError` has NO span:
```rust
pub enum LowerError { UnresolvedName(Spur), IndirectCall }
```

- Add span info: either `span: Option<SimpleSpan>` on each variant, or a wrapper struct `LowerError { kind: LowerErrorKind, span: Option<SimpleSpan> }`
- Thread HIR span through MirLower — when encountering an error during lowering, capture the span from the HIR node being lowered
- Similarly update `OptimizeError::RecursionLimit` to carry span info

**Verify:** cargo check && cargo test -p rail-core

### Wave 7: Multi-Error Pipeline

**Files:** rail-core/src/semantic/session.rs
**Trace:** D-01 (multi-error), D-03 (gate 8)

Currently `Session::compile` drops all but the first error:
```rust
if !errors.is_empty() {
    return Err(CompileError::Resolution(errors.into_iter().next().unwrap()));
}
```

- Change `compile()` return type from `Result<CompileOutput, CompileError>` to return `Result<CompileOutput, Vec<CompileError>>` or similar
- Collect ALL resolution errors, ALL type errors
- Add any parser or lexer errors that aren't already in the pipeline
- Update any callers (currently only tests)

**Verify:** cargo check && cargo test -p rail-core

### Wave 8: to_report() Methods

**Files:** rail-core/src/semantic/error.rs, rail-core/src/semantic/resolution_error.rs, rail-core/src/optimizer/types.rs, rail-core/src/optimizer/passes/mod.rs, rail-core/src/lexer.rs
**Trace:** D-02 (ariadne rendering), D-03 (gate 7)

Add a `to_report()` method to each error type that converts it to an `ariadne::Report`. BUT: since rail-core should stay clean of rendering deps, define a trait or make to_report() return a generic diagnostic struct.

Options:
- Define a `Diagnostic` struct in rail-core that ariadne can render (keeps rail-core clean)
- Or: put ariadne in rail-core as a dep (adds weight)
- Or: each error produces a `(SimpleSpan, String, Severity)` tuple, and railc assembles the ariadne report

Recommended approach: define a lightweight `Diagnostic { span: SimpleSpan, message: String, notes: Vec<String> }` struct in rail-core, and have each error type implement `Into<Diagnostic>`. Then railc converts `Diagnostic` to `ariadne::Report`.

**Verify:** cargo check && cargo test -p rail-core

### Wave 9: CLI + ariadne

**Files:** railc/Cargo.toml, railc/src/main.rs (NEW), railc/src/render.rs (NEW)
**Trace:** D-02 (rendering), D-03 (gate 7)

- Add ariadne to railc/Cargo.toml
- Create `railc/src/main.rs` — CLI entry point:
  - Parse args (source file path)
  - Read file contents
  - Call `Session::compile()`
  - Collect errors
  - Render each error with ariadne
- Create `railc/src/render.rs` — convert `Diagnostic` (from Wave 8) to ariadne Report:
  - Create ariadne `Source` from file contents
  - Build `Report` with `.with_label()`, `.with_message()`, `.with_code()`
  - Print with `Report::write()` or `eprintln!`
- Remove the existing `railc/src/lib.rs` stub (or keep for backward compat)

**Verify:** cargo check -p railc && cargo build -p railc

## Constraints (from D-04)

- No error codes
- No warning infrastructure
- No LSP/IDE output
- No multi-file error navigation
- Error recovery and autofix ARE in scope

## Verification (8 gates from D-03)

1. cargo test — all 252+ tests pass
2. cargo clippy — all targets, -D warnings
3. grep '0\.\.0' in error constructors returns zero
4. (NodeId→Span map — REMOVED, spans in IR directly)
5. Parser errors carry structured span info
6. HIR nodes carry span fields
7. CLI renders source snippets with ariadne
8. Pipeline collects multiple errors
