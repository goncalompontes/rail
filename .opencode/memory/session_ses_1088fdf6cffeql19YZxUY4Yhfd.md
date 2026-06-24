<!-- stm:v1 -->
## Session Memory

### User Instructions
- …

### Long Horizon Context
- …

### Decisions
- …

### Conclusions
- …

### Active References
- …

<existing_memory>
## Session Memory

### User Instructions
- None captured yet.

### Long Horizon Context
- None captured yet.

### Decisions
- None captured yet.

### Conclusions
- None captured yet.

### Active References
- None captured yet.

</existing_memory>

<conversation_update>
USER:
You are mapping the **tech stack** of the "rail" Rust project for `.codebase/STACK.md`.

## Your task

Read from the codebase using codegraph MCP tools first, then fall back to direct file reads only when needed. Produce a factual analysis of the tech stack.

## Codegraph tools available
- `cartog_cartog_context` — understand a feature area (preferred over chains of search/refs/callees)
- `cartog_cartog_search` — find symbols by name
- `cartog_cartog_rag_search` — search code by concept/natural language
- `cartog_cartog_outline` — structure of a file
- `cartog_cartog_deps` — what a file imports
- `cartog_cartog_map` — full file list + top symbols
- `cartog_cartog_stats` — index health summary

## What to document in STACK.md

1. **Language**: Rust edition 2024
2. **Build system**: Cargo workspace with 2 crates (`rail-core`, `railc`)
3. **Key dependencies**: List each dependency from both Cargo.toml files with what it's used for (read rail-core/Cargo.toml, railc/Cargo.toml, root Cargo.toml)
4. **Tooling**: rustfmt, clippy, codegraph
5. **Development tools**: OpenCode, FlowDeck, Harness Memory
6. **CI/CD**: (to be determined — note as "TBD")
7. **Documentation**: rustdoc + mdBook (planned)
8. **Version**: 0.0.0 (pre-release)

## Output

Write to `/home/pontes/rail/.codebase/STACK.md`. Structure with markdown headings. Be factual — no speculation. Include a dependencies table with crate name, version, and purpose.

---

ASSISTANT:
I'll start by reading the project structure and Cargo.toml files in parallel to gather the factual data needed.

---

ASSISTANT:
Now let me check for additional config files and the Cargo.lock for exact versions.

---

ASSISTANT:
Let me check for tooling config files and look at the source file count for a complete picture.

---

ASSISTANT:
I have all the factual data needed. Writing the STACK.md file now.

---

ASSISTANT:
`.codebase/STACK.md` written with factual data sourced from `Cargo.toml` files, `Cargo.lock`, `.mise.toml`, `.cartog.toml`, `AGENTS.md`, and source file inventory. Every version and purpose is directly verifiable from the source.
</conversation_update>
