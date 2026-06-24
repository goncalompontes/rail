# Rail Project — Directory Structure

**Last updated:** 2026-06-24
**Build tool:** Cargo (Rust nightly via mise)
**Workspace:** 2 crates (`rail-core`, `railc`)

---

## Root Directory

```
rail/
├── Cargo.toml              # Workspace root: members = ["rail-core", "railc"]
├── Cargo.lock              # Dependency lockfile (auto-generated)
├── AGENTS.md               # Agent instructions for AI coding tools (Harness Memory protocol)
├── CLAUDE.md               # Startup hook: "load the open-memory skill first"
├── opencode.json           # OpenCode config — MCP servers (obsidian-kb, cartog), permissions
├── .mise.toml              # Tool version: rust = "nightly"
├── .obsidian-kb.toml       # obsidian-kb index config (.open-memory vault, hybrid search, fastembed)
├── .cartog.toml            # cartog code graph config (all defaults, commented)
├── fix_pretty2.py          # One-off script to fix pretty.rs during refactors (ast + arena changes)
│
├── .cartog/                # Code graph index (cartog)
│   ├── db.sqlite           #   Symbol + edge database
│   └── (index files)
│
├── .codegraph/             # Codegraph index (alternative code indexing)
│   ├── codegraph.db        #   SQLite database
│   └── .gitignore
│
├── .codebase/              # Project documentation (this dir)
│   ├── CODEGRAPH.md        #   Codegraph metadata (last index time, freshness)
│   ├── AUDIT.jsonl         #   Audit log entries
│   ├── VERIFICATION.jsonl  #   Verification log entries
│   └── STRUCTURE.md        # ← This file
│
├── .harness-memory/        # Harness Memory — persistent knowledge graph (SQLite)
│   └── memory.sqlite       #   All project decisions, architecture, semantics stored here
│
├── .obsidian-kb/           # obsidian-kb search index (tantivy + metadata)
│   ├── metadata.sqlite
│   └── tantivy/
│
├── .opencode/              # OpenCode plugin data
│   ├── package.json        #   OpenCode packages/local extensions
│   ├── package-lock.json
│   ├── commands/learn.md
│   └── memory/             #   Session memory notes (*.md)
│
├── rail-core/              # [Library crate] — the Rail language compiler library
├── railc/                  # [Binary crate]  — the `railc` CLI compiler driver
└── target/                 # Cargo build artifacts (gitignored)
```

---

## `rail-core/` — Library Crate

**Cargo.toml:** `name = "rail-core"`, `version = "0.0.0"`, `edition = "2024"`  
**Dependencies:** logos 0.16.1 (lexer), chumsky 0.13.0 (parser), ariadne 0.6.0 (diagnostics), bumpalo 3.20.3 (arena allocator), lasso 0.7.3 (string interning), slotmap 1.1.1, indexmap 2.14.0, either 1.16.0, itertools 0.15.0

```
rail-core/
├── Cargo.toml
├── AGENTS.md               # Points to .open-memory vault for project knowledge
└── src/
    ├── lib.rs              # Crate root — re-exports all modules (7 pub mod declarations)
    │
    ├── ast.rs              # AST type definitions: Ident, Expr, ExprKind, Literal, Stmt, Block,
    │                       #   ProcDef, Param, CompositeDef, CompositeField, ActorDef,
    │                       #   ActorState, ActorTransition, BindingDecl, InitExpr, ImportDecl,
    │                       #   Program, ProgramItem, Type, PathIdent, BinaryOp, UnaryOp
    │                       #   (658 lines — generic over span type S, arena-allocated via bumpalo)
    │
    ├── lexer.rs            # Lexer / tokenizer: Token enum with logos-derive macros.
    │                       #   Defines all Rail keywords, operators, literals, and
    │                       #   the TokenStream wrapper for chumsky input. (406 lines)
    │
    ├── interner.rs         # Global string interner: wraps lasso::ThreadedRodeo<Spur>.
    │                       #   Exposes intern() and resolve() functions. (12 lines)
    │
    ├── pretty.rs           # AST pretty-printer: DisplayWith trait + PrettyCtx.
    │                       #   Formats every AST node back to Rail source text.
    │                       #   Includes inline test helpers. (1006 lines)
    │
    ├── unit.rs             # Placeholder — empty file (2 lines, no content yet)
    │
    ├── parser/             # Chumsky-based recursive-descent parser
    │   ├── mod.rs          #   ParseState (Bump arena + NodeId generator),
    │   │                   #   Extra, Error, BoxedParser type aliases. (134 lines)
    │   ├── program.rs      #   Top-level: item_parser() + program_parser().
    │   │                   #   Dispatches to proc/composite/import/binding/startup. (312 lines)
    │   ├── expr.rs         #   Expression parser: literals, idents, binary ops (Pratt),
    │   │                   #   unary ops, blocks, if/else, field access, function calls,
    │   │                   #   method calls, struct literals. (349 lines)
    │   ├── stmt.rs         #   Statement & block parser: let-bindings, expression stmts,
    │   │                   #   nested blocks, for loops, if/else. (240 lines)
    │   ├── proc.rs         #   `proc` definition parser: param lists, body block. (77 lines)
    │   ├── actor.rs        #   `actor` definition parser: states, transitions
    │   │                   #   (unconditional + conditional). (135 lines)
    │   ├── composite.rs    #   `composite` definition parser: fields + nested items
    │   │                   #   (proc, actor sub-definitions). (88 lines)
    │   ├── binding.rs      #   `let` / `const` binding parser: field inits,
    │   │                   #   `new Type { ... }` expressions. (130 lines)
    │   ├── import.rs       #   `import` declaration parser: wildcard + selected imports. (54 lines)
    │   ├── types.rs        #   Type expression parser: path identifiers + type names. (57 lines)
    │   └── startup.rs      #   `startup` block parser: keyword + block body. (30 lines)
    │
    └── semantic/           # Semantic analysis passes
        ├── mod.rs          #   Module root — re-exports resolution + session. (3 lines)
        ├── session.rs      #   Session: orchestrator for the full pipeline
        │                   #   (parse → resolve → type-check → codegen).
        │                   #   Currently wired: parse + name resolution. (122 lines)
        └── resolution.rs   #   Name resolution: two-phase, per-namespace rib stacks.
                            #   ResolvedDef enum, ModuleData, Rib, Resolver.
                            #   Handles imports, multi-file modules. (825 lines)
```

### File-by-file purpose summary

| File | Lines | Purpose |
|------|-------|---------|
| `lib.rs` | 7 | Crate root — declares public modules |
| `ast.rs` | 658 | All AST node types (arena-allocated, span-generic) |
| `lexer.rs` | 406 | Token definitions and stream wrapper |
| `interner.rs` | 12 | Global string interning via lasso |
| `pretty.rs` | 1006 | AST pretty-printer (DisplayWith trait) |
| `unit.rs` | 2 | Placeholder — empty |
| `parser/mod.rs` | 134 | ParseState, NodeId, type aliases |
| `parser/program.rs` | 312 | Top-level program parser |
| `parser/expr.rs` | 349 | Expression parser with Pratt infix |
| `parser/stmt.rs` | 240 | Statement + block parser |
| `parser/proc.rs` | 77 | Proc definition parser |
| `parser/actor.rs` | 135 | Actor definition + transitions parser |
| `parser/composite.rs` | 88 | Composite definition parser |
| `parser/binding.rs` | 130 | Binding declaration parser |
| `parser/import.rs` | 54 | Import declaration parser |
| `parser/types.rs` | 57 | Type expression parser |
| `parser/startup.rs` | 30 | Startup block parser |
| `semantic/mod.rs` | 3 | Semantic module root |
| `semantic/session.rs` | 122 | Compilation pipeline orchestrator |
| `semantic/resolution.rs` | 825 | Name resolution (rib stacks, two-phase) |
| **Total** | **~4300** | |

---

## `railc/` — CLI Crate

**Cargo.toml:** `name = "railc"`, `version = "0.0.0"`, `edition = "2024"`  
**Dependencies:** (none declared yet)

```
railc/
├── Cargo.toml              # Binary crate — depends on rail-core (not yet declared)
├── AGENTS.md               # Points to .open-memory vault for project knowledge
└── src/
    └── lib.rs              # Stub — placeholder add() function + unit test (14 lines)
```

**Status:** Early scaffolding — only a stub `lib.rs` with a dummy `add()` function and a trivial test. No `main.rs`, no CLI argument parsing, no actual compiler driver yet.

---

## Key Architectural Relationships

```
railc (CLI binary)
  └── rail-core (library)
        ├── ast.rs          ←── parser/*.rs   (produces AST)
        ├── lexer.rs        ──→ parser/*.rs   (token stream input)
        ├── interner.rs     ←── ast/parser    (string interning)
        ├── pretty.rs       ──→ ast           (consumes AST for display)
        └── semantic/
              ├── session.rs     ←── parser + resolution  (orchestrates pipeline)
              └── resolution.rs  ←── ast + parser         (name resolution)
```

## Tooling & Indexing

| Tool | Index Location | Purpose |
|------|---------------|---------|
| **cartog** | `.cartog/` | Code graph index (symbols, edges, callers/callees) |
| **codegraph** | `.codegraph/` | Alternative code index |
| **obsidian-kb** | `.obsidian-kb/` + `.open-memory/` (migrated) | Semantic search over project documentation |
| **Harness Memory** | `.harness-memory/` | Persistent knowledge graph (architecture decisions, semantics) |

> **Note:** The `.open-memory/` vault has been fully migrated to Harness Memory (`.harness-memory/memory.sqlite`). The `.obsidian-kb/` index still references the old vault path but the vault directory no longer exists.
