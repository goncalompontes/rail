# Feature: Improve diagnostic quality

**Phase:** 14
**Created:** 2026-06-26T20:10:00Z
**Status:** defined

## Description

Improve quality of diagnostics in every compiler stage — lexer, parser, name resolution, type checking, and MIR — by threading spans and all available contextual information into error messages. Take notes from rustc's own diagnostics approach and what is possible.

## Acceptance Criteria

1. All existing tests pass (`cargo test --workspace`)
2. clippy passes clean (`cargo clippy --workspace -- -D warnings`)
3. Every error type carries a meaningful span (zero `0..0` sites in error constructors)
4. `NodeId → Span` map exists and is integrated (resolver/type checker can reference source positions)
5. Parser errors preserve structured span info at pipeline boundary (no Rich → String conversion)
6. HIR nodes carry `span: SimpleSpan` field (HirExpr, HirStmt, HirBlock, etc.)
7. CLI renders source snippets with underline, labels, and human-readable message
8. Pipeline collects multiple errors (`.into_iter().next().unwrap()` replaced with accumulation, at minimum same-stage)

## Out of Scope

- No error codes (E0001-style)
- No warnings infrastructure / lint levels / `#[allow()]`
- No LSP/IDE output format (JSON diagnostics, textDocument/publishDiagnostics)
- No multi-file error navigation (secondary locations in other files)

## In Scope (retained from discussion)

- Error recovery / continuation parsing
- Autofix / suggestions
