# Feature: session refactor + CLI + full coverage tests with fixtures

**Phase:** 13
**Created:** 2026-06-25
**Status:** defined

## Description

Three interconnected deliverables:

1. **Session refactor** — Abstract the current ad-hoc `Session` into a dedicated
   `CompilationUnit` module with an explicit, configurable pipeline. Extract
   the compile flow from `semantic/session.rs` into `compilation/`.

2. **CLI binary** — Build the `railc` CLI using `clap`. Subcommands: `build`
   (compile Rail → EXRAIL), `check` (type-check only), `emit` (dump IR stages).
   Wire ariadne diagnostics to stderr.

3. **Full coverage tests with fixtures** — Create a test fixture directory with
   `.rail` source files and expected `.exrail` output files. End-to-end tests
   that compile fixtures and verify output matches expectations.

## Acceptance Criteria

(to be defined — start with /fd-discuss)

## Out of Scope

- LSP server, tree-sitter, editor extensions (separate phases)
- EX-CommandStation serial upload (Phase 18)
