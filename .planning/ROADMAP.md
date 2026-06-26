# Project Roadmap

## Legend

```
✅ done  |  🔜 next  |  ⏳ planned
```

---

## Completed Phases

```
Phase 1   — Bidirectional type checking                                          ✅ done
Phase 2   — Interned types + CompileError + HIR                                 ✅ done
Phase 3   — Fix HIR test issues                                                 ✅ done
Phase 4   — HIR refactoring + MIR lowering                                      ✅ done
Phase 5   — Composite instantiation lowering                                    ✅ done
Phase 6a  — MIR verifier refinement                                             ✅ done
Phase 6b  — Constant folding and optimization passes                            ✅ done
Phase 7   — Architecture audit and design improvements                          ✅ done
Phase 8   — Typed unique IDs after name resolution                              ✅ done
Phase 9   — GitHub repository setup                                             ✅ done
```

---

## Dependency Graph

```mermaid
flowchart TD
    subgraph Wave1["Wave 1 — Foundation"]
        P10["Phase 10: Session as Compilation Unit
             • compilation/ module
             • pipeline with stage enum
             • per-stage error collection
             • Session becomes thin wrapper"]

        P15["Phase 15: Tree-sitter Grammar
             • grammar.js for Rail DSL
             • generate + build parser
             • test corpus (all syntax)
             • highlights / locals / indents
             • WASM build + npm publish"]

        P13["Phase 13: Diagnostics
             • audit Span coverage on errors
             • thread spans thru all stages
             • ariadne multi-span Reports
             • error codes + suggestion hints
             • snapshot tests for messages"]
    end

    subgraph Wave2["Wave 2 — Building"]
        P11["Phase 11: State Machine Registration
             • AST nodes for state machines
             • parse state_machine / states / transitions
             • HIR types + name resolution
             • type checking + semantic tables
             • feeds into codegen"]

        P16["Phase 16: LSP Server
             • tower-lsp scaffold
             • tree-sitter incremental parsing
             • diagnostics via CompilationUnit
             • completions / goto-def / references
             • hover / document symbols
             • semantic tokens / formatting"]

        P14["Phase 14: CLI (clap, railc)
             • clap subcommands
             • railc build / check / emit
             • ariadne diagnostics to stderr
             • shell completions
             • arg parsing tests"]

        P12["Phase 12: EXRAIL Codegen Backend
             • EXRAIL IR types / builder
             • MIR→EXRAIL lowering
             • procedures, calls, expressions
             • bindings, composites, startup
             • state machine codegen
             • output formatting
             • snapshot tests"]
    end

    subgraph Wave3["Wave 3 — Integration"]
        P18["Phase 18: EX-CommandStation
             • serial/USB communication
             • railc upload (compile + send)
             • railc monitor (serial listener)
             • auto-detect CommandStation port
             • example layouts + sim tests"]

        P17a["Phase 17a: Zed Extension
             • extension.toml + src/lib.rs
             • tree-sitter grammar embed
             • LSP adapter config
             • syntax highlighting
             • publish to marketplace"]

        P17b["Phase 17b: VS Code Extension
             • yo code scaffold (TypeScript)
             • tree-sitter WASM bundle
             • LSP client (vscode-languageclient)
             • TextMate grammar + commands
             • package + publish"]

        P19["Phase 19: GitBook Documentation
             • Getting Started tutorial
             • Rail by Example series
             • Language Reference
             • Compiler Reference
             • EXRAIL Codegen Reference
             • EX-CS Integration Guide
             • Developer's Guide
             • API Reference (rustdoc)
             • Example gallery
             • CI/CD auto-publish"]
    end

    P10 --> P11
    P10 --> P14
    P10 --> P12
    P11 --> P12
    P12 --> P18
    P15 --> P16
    P15 --> P17a
    P15 --> P17b
    P16 --> P17a
    P16 --> P17b
    P13 -.-> P14
    P13 -.-> P16
    P13 -.-> P12

    linkStyle 8,9,10 stroke-dasharray: 5 5;
```

---

## Phase Details

### Wave 1 — Foundation (parallel tracks)

### Phase 10 — Session as Compilation Unit 🔜 next

**Goal:** Refactor the current ad-hoc Session into a dedicated compilation module with an explicit, configurable pipeline.

| Step | Description |
|------|-------------|
| 10.1 | Create `rail-core/src/compilation/` module with `mod.rs` |
| 10.2 | Define `CompilationUnit` struct and pipeline stage enum (Parse, Resolve, TypeCheck, Lower, Optimize, Codegen) |
| 10.3 | Extract compile pipeline logic from `Session` into `CompilationUnit::run()` |
| 10.4 | Make pipeline configurable — which stages to run, emit intermediate output |
| 10.5 | Add per-stage error collection (accumulate errors, don't stop at first) |
| 10.6 | Wire `CompilationUnit` back into `Session` as a thin delegation layer |
| 10.7 | Update all tests and consumers to use the new API |
| 10.8 | Audit that `Session` is now a thin wrapper around `CompilationUnit` |

**Depends on:** Phases 1–8 (done)
**Blocks:** Phases 11, 12, 14, 16

---

### Phase 15 — Tree-sitter Grammar ⏳

**Goal:** A complete tree-sitter grammar for the Rail DSL with highlighting, indentation, and folding queries.

| Step | Description |
|------|-------------|
| 15.1 | Scaffold `tree-sitter-rail/` project (`tree-sitter init`) |
| 15.2 | Write `grammar.js` — tokens (comments, strings, numbers, identifiers, keywords) |
| 15.3 | Write `grammar.js` — expressions (binary, unary, literals, calls, member access) |
| 15.4 | Write `grammar.js` — declarations (proc, composite, state_machine, binding, global) |
| 15.5 | Write `grammar.js` — statements (if, while, for, return, assign, expression) |
| 15.6 | Generate parser, build, verify no conflicts |
| 15.7 | Write test corpus files covering all syntax constructs |
| 15.8 | Write `highlights.scm` (syntax highlighting queries) |
| 15.9 | Write `locals.scm` (variable scoping queries) |
| 15.10 | Write `indents.scm` + `folds.scm` |
| 15.11 | Build WASM parser for editor integration |
| 15.12 | Publish to npm |

**Depends on:** nothing (pure grammar work)
**Blocks:** Phases 16, 17a, 17b

---

### Phase 13 — Session Refactor + CLI + Fixture Tests ✅ done

**Goal:** Thread source spans through every compiler stage error, improve error messages with multi-span ariadne Reports, error codes, and suggestion hints.

| Step | Description |
|------|-------------|
| 13.1 | Audit all error enums (`ResolutionError`, `TypeError`, `MirLowerError`, `OptimizerError`, etc.) for missing `Span` fields |
| 13.2 | Add `Span` to all error variants that lack it |
| 13.3 | Thread spans through resolution stage errors |
| 13.4 | Thread spans through type checking errors |
| 13.5 | Thread spans through MIR lowering errors |
| 13.6 | Thread spans through optimizer / codegen errors |
| 13.7 | Improve ariadne `Report` building — multi-span support, primary/secondary labels |
| 13.8 | Add suggestion/hint annotations (`# help` messages) to common errors |
| 13.9 | Assign error codes to all compiler errors |
| 13.10 | Snapshot tests asserting error message quality |

**Depends on:** nothing (self-contained improvements across compiler)
**Informs:** Phases 14, 16 (better errors in CLI and LSP), Phase 12 (better codegen errors)

---

### Wave 2 — Building (depends on Wave 1)

### Phase 11 — State Machine Registration ⏳

**Goal:** Parse and semantically analyze Rail `state_machine` declarations so the codegen backend can emit correct EXRAIL state machine constructs.

| Step | Description |
|------|-------------|
| 11.1 | Define AST nodes for `state_machine` declarations |
| 11.2 | Parse `state_machine { ... }` blocks, `state <name> { ... }`, transition / `on` clauses |
| 11.3 | Add HIR types — `StateMachineDef`, `StateDef`, `TransitionDef` |
| 11.4 | Register state machine names in name resolution (namespace handling) |
| 11.5 | Type check state machine constructs (valid states, valid transitions, entry/exit actions) |
| 11.6 | Build semantic state machine tables for codegen consumption |
| 11.7 | Tests — parsing + semantic analysis for various state machine configurations |

**Depends on:** Phase 10 (session architecture)
**Blocks:** Phase 12 (complete EXRAIL codegen with state machines)

---

### Phase 12 — EXRAIL Codegen Backend ✅ done

**Goal:** Lower compiled MIR to valid EXRAIL for DCC-EX CommandStation. The core output phase of the compiler.

| Step | Description |
|------|-------------|
| 12.1 | Define EXRAIL IR types / builder API (`ExrailProgram`, `ExrailBlock`, `ExrailStmt`) |
| 12.2 | Implement MIR → EXRAIL lowering for basic control flow (procedures, calls, returns) |
| 12.3 | Implement expression lowering (arithmetic, comparisons, literals) |
| 12.4 | Implement binding / pin assignment EXRAIL output |
| 12.5 | Implement composite initialization EXRAIL output |
| 12.6 | Implement state machine codegen (states → EXRAIL labels, transitions → jumps) |
| 12.7 | Implement startup block codegen |
| 12.8 | Add EXRAIL output formatting (valid EXRAIL syntax, indentation, line breaks) |
| 12.9 | Add codegen options to `CompilationUnit` |
| 12.10 | Snapshot / integration tests: compile Rail files → verify EXRAIL output |

**Depends on:** Phase 10 (session architecture), Phase 11 (state machine support), Phase 13 (diagnostics for codegen errors)
**Blocks:** Phase 18

---

### Phase 16 — LSP Server ⏳

**Goal:** A Language Server Protocol implementation for Rail, providing IDE features through tree-sitter parsing and compiler diagnostics.

| Step | Description |
|------|-------------|
| 16.1 | Scaffold LSP binary crate with `tower-lsp` |
| 16.2 | Initialize tree-sitter Rail parser for incremental document parsing |
| 16.3 | Implement document sync — `textDocument/didOpen`, `didChange`, `didClose` |
| 16.4 | Wire `CompilationUnit` diagnostics → `textDocument/publishDiagnostics` |
| 16.5 | Implement `textDocument/completion` (keywords, symbols) |
| 16.6 | Implement `textDocument/definition` (go-to-definition via name resolution) |
| 16.7 | Implement `textDocument/references` (find references) |
| 16.8 | Implement `textDocument/hover` (type info, doc comments) |
| 16.9 | Implement `textDocument/documentSymbol` (outline view) |
| 16.10 | Implement `textDocument/semanticTokens` (semantic highlighting) |
| 16.11 | Implement `textDocument/formatting` (format Rail source) |
| 16.12 | Handle `workspace/didChangeWatchedFiles` for config |
| 16.13 | Integration tests — LSP client-to-server round trips |

**Depends on:** Phase 10 (compilation API for diagnostics), Phase 15 (tree-sitter for parsing)
**Blocks:** Phases 17a, 17b

---

### Phase 14 — CLI Interface (clap, railc) ⏳

**Goal:** A proper `railc` CLI with subcommands, colored diagnostics, and shell completions.

| Step | Description |
|------|-------------|
| 14.1 | Add `clap` + `anyhow` to `railc/Cargo.toml` |
| 14.2 | Design CLI — subcommands (build, check, emit, upload), flags (--output, --format) |
| 14.3 | Implement `railc build <file>` — compile Rail → EXRAIL, write to file/stdout |
| 14.4 | Implement `railc check <file>` — type-check only, report diagnostics |
| 14.5 | Implement `railc emit <stage> <file>` — dump intermediate representation (HIR, MIR) |
| 14.6 | Wire ariadne diagnostics to stderr with colored output |
| 14.7 | Add `--help` with subcommand documentation |
| 14.8 | Add shell completion generation (bash, zsh, fish) |
| 14.9 | Add `--version` with crate version |
| 14.10 | Tests — CLI argument parsing edge cases |

**Depends on:** Phase 10 (compilation API), Phase 13 (diagnostic output quality)
**Blocks:** nothing (consumed by end users)

---

### Wave 3 — Integration (depends on Wave 2)

### Phase 17a — Zed Extension ⏳

**Goal:** A Zed editor extension for Rail with tree-sitter syntax highlighting and LSP integration.

| Step | Description |
|------|-------------|
| 17a.1 | Create `zed-rail/` extension directory |
| 17a.2 | Write `extension.toml` — language config, grammar path, LSP adapter |
| 17a.3 | Write `src/lib.rs` — LSP adapter pointing to `railc lsp` |
| 17a.4 | Embed tree-sitter grammar for syntax highlighting |
| 17a.5 | Add language-specific settings (tab size, formatter) |
| 17a.6 | Test locally with Zed dev mode |
| 17a.7 | Publish to Zed extension marketplace |

**Depends on:** Phase 15 (tree-sitter grammar WASM), Phase 16 (LSP server)
**Blocks:** nothing

---

### Phase 17b — VS Code Extension ⏳

**Goal:** A VS Code extension for Rail with tree-sitter syntax highlighting, LSP integration, and compiler commands.

| Step | Description |
|------|-------------|
| 17b.1 | Scaffold with `yo code` (TypeScript) |
| 17b.2 | Configure `package.json` — language contributions, activation events |
| 17b.3 | Bundle tree-sitter WASM parser for Rail |
| 17b.4 | Implement LSP client using `vscode-languageclient` |
| 17b.5 | Add TextMate grammar (generated from tree-sitter) |
| 17b.6 | Add commands — `Rail: compile`, `Rail: check` |
| 17b.7 | Add status bar item for compiler diagnostics |
| 17b.8 | Add configuration options (compiler path, etc.) |
| 17b.9 | Package with `vsce` |
| 17b.10 | Publish to VS Code marketplace |

**Depends on:** Phase 15 (tree-sitter grammar WASM), Phase 16 (LSP server)
**Blocks:** nothing

---

### Phase 18 — EX-CommandStation Integration ⏳

**Goal:** Connect the compiler to real DCC-EX hardware — compile Rail, upload to CommandStation, monitor output.

| Step | Description |
|------|-------------|
| 18.1 | Research EXRAIL runtime expectations (entry point naming, constraints, DCC-EX version compat) |
| 18.2 | Define Rail → EXRAIL compilation contract (what each Rail construct maps to) |
| 18.3 | Implement serial / USB communication with CommandStation |
| 18.4 | Add `railc upload` — compile + send to CommandStation via serial |
| 18.5 | Add `railc monitor` — listen to CommandStation serial output |
| 18.6 | Implement CommandStation auto-detection (port scanning) |
| 18.7 | Create real-world example Rail files for standard layouts |
| 18.8 | Document end-to-end workflow: edit → compile → upload → run |
| 18.9 | Integration tests with CommandStation simulator |

**Depends on:** Phase 12 (EXRAIL codegen)
**Blocks:** nothing

---

### Phase 19 — GitBook Documentation ⏳

**Goal:** Comprehensive documentation hub covering tutorials, language reference, compiler reference, integration guides, and examples.

| Step | Description |
|------|-------------|
| 19.1 | Scaffold GitBook project (layout, navigation structure) |
| 19.2 | Write "Getting Started" tutorial (install, hello world, run on a layout) |
| 19.3 | Write "Rail by Example" tutorial series (procedures, composites, state machines, layouts) |
| 19.4 | Write Language Reference (grammar, types, expressions, builtins, state machines) |
| 19.5 | Write Compiler Reference (CLI commands, options, configuration file) |
| 19.6 | Write EXRAIL Codegen Reference (how Rail constructs map to EXRAIL) |
| 19.7 | Write EX-CommandStation Integration Guide (hardware setup, upload, monitoring) |
| 19.8 | Write Developer's Guide (architecture overview, contributing, building from source) |
| 19.9 | Generate API Reference from rustdoc |
| 19.10 | Add example gallery with real layout programs |
| 19.11 | Set up CI/CD to publish docs on changes |

**Depends on:** nothing (can start early, content improves as other phases complete)
**Blocks:** nothing

---

## Execution Waves

### Wave 1 — Foundation (parallel)

```
Track 1 ── Phase 10 (Session refactor)
Track 2 ── Phase 15 (Tree-sitter grammar)
Track 3 ── Phase 13 (Diagnostics)
```

All three are independent and can run in parallel.

### Wave 2 — Building (starts after Wave 1 foundation)

```
Track 1 ── Phase 11 → Phase 12  (sequential: state machines feed codegen)
Track 2 ── Phase 16             (needs tree-sitter + compilation API)
Track 3 ── Phase 14             (needs compilation API + diagnostics)
```

Phase 11 must complete before Phase 12 can finish. Phase 16 depends on Phase 15 + Phase 10.

### Wave 3 — Integration (starts after Wave 2 deliverables)

```
Track 1 ── Phase 18             (needs working EXRAIL codegen)
Track 2 ── Phase 17a + Phase 17b (parallel; both need LSP + tree-sitter)
Track 3 ── Phase 19             (ongoing throughout)
```

Phases 17a and 17b are independent of each other and can be done in parallel.

### Ongoing

```
Phase 19 (GitBook) — can start in Wave 1 and grow as features stabilize.
```
