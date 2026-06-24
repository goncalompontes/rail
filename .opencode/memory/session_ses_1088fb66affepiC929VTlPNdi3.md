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
You are mapping the **coding conventions** of the "rail" Rust project for `.codebase/CONVENTIONS.md`.

## Your task

Read existing configuration and source files to infer the project's coding conventions. Read AGENTS.md, CLAUDE.md, opencode.json, and sample source files.

## Tools available
- Read files directly
- `cartog_cartog_search` — find patterns
- `cartog_cartog_rag_search` — search by concept

## What to document in CONVENTIONS.md

1. **Rust edition**: 2024 (from Cargo.toml)
2. **Naming conventions**: Infer from reading source files (snake_case for functions/vars, PascalCase for types, etc.)
3. **Error handling patterns**: How errors are handled (thiserror, Result types, etc.)
4. **Code organization**: How modules are structured
5. **Imports/style**: Grouping, sorting conventions
6. **Testing conventions**: Test organization pattern (unit tests in-module, integration tests?)
7. **Documentation conventions**: rustdoc style, comments
8. **Tool config**: rustfmt settings, clippy config, editor config

## Output

Write to `/home/pontes/rail/.codebase/CONVENTIONS.md`. Be factual — derive conventions from actual code patterns, not assumptions. If no convention can be determined, say "Not yet established."

---

ASSISTANT:
Now let me check some remaining parser source files and the existing `.codebase/` files:

---

ASSISTANT:
Let me check the last few parser files and the remaining crate source files:

---

ASSISTANT:
Now I have all the data I need. Let me write the conventions document.

---

ASSISTANT:
Done. The file has been written to `/home/pontes/rail/.codebase/CONVENTIONS.md`. 

Here's what I documented based on thorough source file analysis:

- **Rust edition 2024** + nightly toolchain via mise
- **Naming conventions** — PascalCase for types/enums/variants, snake_case for functions/fields/vars, `_parser` suffix for sub-parsers
- **Module organization** — one file per module, sub-modules in directories with `mod.rs`, `pub(super)` visibility for parser internals
- **Import style** — grouped: std → external crates → `crate::`, with blank-line separators
- **Error handling** — custom error enums (no thiserror/anyhow), `Result<T, E>` return types, no `unwrap()` in production code
- **Testing** — in-module `#[cfg(test)] mod tests`, co-located with source, `test_` prefix naming, custom helper functions
- **Code patterns** — bumpalo arena allocation, chumsky combinators, `Cell<u32>` ID generation, `LazyLock<ThreadedRodeo>` interner, `DisplayWith` trait, section marker comments
- **Tool config** — no rustfmt.toml, no clippy.toml, no .editorconfig found
- **Dependency table** with versions from `Cargo.toml`
</conversation_update>
