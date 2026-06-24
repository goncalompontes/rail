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
You are mapping **technical concerns, risks, and known issues** of the "rail" Rust project for `.codebase/CONCERNS.md`.

## Your task

Read source files, configuration, and git history to identify technical debt, risks, and concerns.

## Tools available
- `cartog_cartog_context` — understand feature areas
- `cartog_cartog_rag_search` — search for potential issues
- `cartog_cartog_search` — find specific symbols
- `cartog_cartog_impact` — check blast radius
- Direct file reads
- `git log` (read-only) for history

## What to document in CONCERNS.md

1. **Technical debt**: Any TODO/FIXME/HACK comments found in the codebase (search for these patterns)
2. **Unsafe code**: Any `unsafe` blocks found (search for `unsafe`)
3. **Error handling gaps**: Areas where error handling might be incomplete
4. **Unused code**: Any dead code or commented-out code
5. **Dependency risks**: Old/unmaintained dependencies, risky dependency choices
6. **Test gaps**: Areas of the code that lack tests
7. **Configuration issues**: Missing configuration (no rustfmt.toml, no .gitignore, etc.)
8. **Architecture risks**: Potential design issues visible in the code

## Output

Write to `/home/pontes/rail/.codebase/CONCERNS.md`. Be factual — report what you find without exaggeration. For each concern, note the file and line number. Rate severity as Low / Medium / High.

---

ASSISTANT:
I'll systematically search the codebase for concerns, technical debt, risks, and known issues. Let me start with broad searches in parallel.

---

ASSISTANT:
Now let me search for all the key concern patterns in parallel.

---

ASSISTANT:
Let me dig deeper into the source files for more concerns, and search for specific patterns.

---

ASSISTANT:
Let me read the source files with panics/expect/unwrap to assess severity, and check for other concerns.

---

ASSISTANT:
Let me check for more concerns - commented-out code, deprecated items, #[derive] patterns, module structure, and the remaining source files.

---

ASSISTANT:
Let me now read the remaining key source files to assess completeness and design concerns.

---

ASSISTANT:
Let me check remaining parser files and look for more specific concerns.

---

ASSISTANT:
Let me check the rest of ast.rs, the expr parser, resolution, and the pretty printer completeness.

---

ASSISTANT:
Let me read the remaining ast.rs and check for pretty printer gaps.

---

ASSISTANT:
Let me check a few more specific items for the concerns document.

---

ASSISTANT:
Let me do a few final verification checks.

---

ASSISTANT:
Now I have enough data to write the CONCERNS.md. Let me compile all findings.

---

ASSISTANT:
Let me verify the output was written correctly.

---

ASSISTANT:
`.codebase/CONCERNS.md` written successfully (208 lines). Here's a summary of what I found:

### Most critical findings

| Concern | Severity | Location |
|---------|----------|----------|
| `railc` is a placeholder with no binary entrypoint | **High** | `railc/src/lib.rs` |
| No `.gitignore` — risk of committing build artifacts | **Medium** | root |
| No CI configuration — no automated checks | **Medium** | root |
| No tests for `Session::compile()` (main public API) | **High** | `session.rs` |
| `ariadne` unused dep despite being intended for diagnostics | **Medium** | `Cargo.toml` |
| Global static interner (`ThreadedRodeo`) never freed | **Medium** | `interner.rs` |
| `.expect()` panic in resolution rib stack access | **Medium** | `resolution.rs:364-365` |
| No `DuplicateDefinition` error variant | **Medium** | `resolution.rs` |
| `unit.rs` is completely empty | **Medium** | `unit.rs` |
| Actor defs have no name field | **Medium** | `ast.rs` |
| No `Mul`/`Div`/`Mod` binary operators | **Medium** | `ast.rs`, `expr.rs` |
| `edition = "2024"` requires very new Rust toolchain | **Low** | Both `Cargo.toml` |
| 0 `unsafe` blocks (positive) | — | Whole codebase |
| Clean module boundaries (positive) | — | Whole codebase |
</conversation_update>
