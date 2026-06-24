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
You are mapping the **directory/file structure** of the "rail" Rust project for `.codebase/STRUCTURE.md`.

## Your task

Use `cartog_cartog_map`, `cartog_cartog_stats`, and direct `ls` / `glob` to understand the full file tree. Produce a factual directory listing with file purposes.

## Codegraph + shell tools available
- `cartog_cartog_map` — full file list + top symbols
- `cartog_cartog_stats` — index health (file count, symbol count)
- `cartog_cartog_outline` — structure of a file

## What to document in STRUCTURE.md

1. **Root directory**: Cargo.toml (workspace), AGENTS.md, CLAUDE.md, opencode.json, misc config
2. **rail-core/**: Library crate — list all source files with brief purpose
3. **railc/**: CLI crate — list all source files with brief purpose
4. **.codebase/**: Project documentation files
5. **.harness-memory/**: Persistent memory store
6. **.cartog/**: Code graph index
7. **Config files** at root: .mise.toml, .obsidian-kb.toml, opencode.json, etc.

## Output

Write to `/home/pontes/rail/.codebase/STRUCTURE.md`. Use a tree-like format with markdown. For each source file, include 1-line description of its purpose.

---

ASSISTANT:
Now let me read the first few lines of each source file to extract their purpose:

---

ASSISTANT:
Now I have everything. Writing the STRUCTURE.md file.

---

ASSISTANT:
Let me verify the file was written correctly:

---

ASSISTANT:
Done. `.codebase/STRUCTURE.md` has been written with:

- **Root directory** — all 10 top-level files/dirs with purposes, including Cargo workspace config, `opencode.json`, `.mise.toml`, `.obsidian-kb.toml`, `.cartog.toml`, `AGENTS.md`, `CLAUDE.md`, `fix_pretty2.py`
- **rail-core/** — all 20 source files across `src/`, `parser/`, and `semantic/` with exact line counts and 1-line purpose descriptions derived from reading the doc comments and module headers
- **railc/** — stub status noted (just `lib.rs` with placeholder)
- **.codebase/** , **.harness-memory/** , **.cartog/** , **.codegraph/** , **.obsidian-kb/** , **.opencode/** — all documented with contents
- **Architecture relationships diagram** showing dependency flow between modules
- **Tooling/indexing table** covering cartog, codegraph, obsidian-kb, and Harness Memory
- **Migration note** about `.open-memory/` being migrated to Harness Memory
</conversation_update>
