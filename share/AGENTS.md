## Memory System

This project uses **Harness Memory** as its sole persistent memory layer. The old obsidian vault (`.open-memory/`) has been fully migrated and is no longer active.

All project knowledge — architecture decisions, grammar, semantics, EXRAIL mapping, MVP scope, codegen details, name resolution design — is stored in Harness Memory.

### Access via MCP tools (preferred)

The knowledge graph MCP tools are available for structured queries:

| Tool | Use |
|------|-----|
| `memory_search_nodes` | Search entities by keyword/query |
| `memory_read_graph` | View all entities and relations |
| `memory_open_nodes` | Read full details of specific entities |
| `memory_create_entities` | Add new design decisions, architecture notes |
| `memory_add_observations` | Add details to existing entities |
| `memory_create_relations` | Link entities (depends_on, implements, etc.) |

### Access via CLI (for bulk ops)

```
npx harness-memory memory:list     — list all memories
npx harness-memory memory:stats    — usage statistics
npx harness-memory memory:why      — explain memory activation for current context
npx harness-memory memory:add      — add new memory entry (candidate → promote)
npx harness-memory memory:review   — review and promote/reject candidates
npx harness-memory memory:promote  — promote candidates to active
npx harness-memory dream:run       — run dream consolidation
```

### Design decisions captured (current)

- Name resolution architecture (rib stacks, two-phase, per-namespace)
- NodeId generation (Cell<u32> over Arc<AtomicU32>)
- ParseState design (arena + id_gen, replaces SimpleState)
- ResolvedDef enum (Proc, Composite, Binding, Param, CompositeField, State, Builtin)
- Session/Resolver decoupling
- Compiler architecture and crate choices
- MVP scope and deferred features
- Rail semantics and EXRAIL mapping
- Grammar (EBNF)
- Language design rules

## Build Commands (Quick Reference)

- `cargo build` — Build all crates
- `cargo test` — Run all tests
- `cargo build -p rail-core` — Build core only
- `cargo build -p railc` — Build CLI only
- `cargo test -p rail-core` — Test core only

## Rust Codebase Tools

The `rust-codebase` skill provides Rust writing and codebase exploration guidance. Load it when writing new Rust code.

**cartog** (v0.29.1) is installed and indexed. MCP tools are available. Use before editing symbols:
- `cartog search <query>` — find symbols by name
- `cartog outline <file>` — structure overview
- `cartog impact <symbol>` — blast radius (transitive)
- `cartog callees <symbol>` — outgoing calls
- `cartog refs <symbol>` — all references
- `cartog stats` — index summary

## Harness Memory (MCP / CLI Tools)

The project memory is managed by Harness Memory:
- `npx harness-memory memory:list` — list all memories
- `npx harness-memory memory:stats` — usage statistics
- `npx harness-memory memory:why` — explain memory activation
- `npx harness-memory memory:add --type <type> --summary "..." --details "..."` — add memory manually
- `npx harness-memory dream:run` — run dream consolidation
- `/harness-memory-review` — interactive review (slash command in OpenCode)
