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
You are mapping the **architecture** of the "rail" Rust project for `.codebase/ARCHITECTURE.md`.

## Your task

Read from the codebase using codegraph MCP tools first, then fall back to direct file reads when needed. Produce a factual analysis of the system architecture.

## Codegraph tools available
- `cartog_cartog_context` — understand a feature area with symbol bodies
- `cartog_cartog_search` — find symbols by name
- `cartog_cartog_rag_search` — search code by concept
- `cartog_cartog_outline` — structure of a file
- `cartog_cartog_deps` — what a file imports
- `cartog_cartog_map` — full file list + top symbols
- `cartog_cartog_stats` — index health summary
- `cartog_cartog_hierarchy` — class/type inheritance tree
- `cartog_cartog_refs` — find references to a symbol

## What to document in ARCHITECTURE.md

Use cartog_context and cartog_rag_search to understand the codebase. Read the key source files. Document:

1. **Workspace structure**: rail-core (library) and railc (CLI binary)
2. **rail-core architecture**: Walk through all the source files in rail-core/src/. For each module, describe:
   - What it does
   - Key types/functions
   - How it connects to other modules
3. **railc architecture**: Walk through railc/src/. For each file describe:
   - What it does (CLI entry point, etc.)
   - Key types/functions
4. **Data flow**: How data flows through the system (source text → tokens → AST → ...)
5. **Key design decisions** visible in the code

## Output

Write to `/home/pontes/rail/.codebase/ARCHITECTURE.md`. Use markdown headings. Be factual and thorough. Include diagrams as ASCII text where helpful.

---

ASSISTANT:
Let me read all the source files now.

---

ASSISTANT:
Now I have a complete understanding of the codebase. Let me write the architecture document.

---

ASSISTANT:
The architecture document is written. Let me verify it doesn't contradict existing `.codebase/` files.

---

ASSISTANT:
The architecture document is written to `/home/pontes/rail/.codebase/ARCHITECTURE.md`. It is consistent with all existing `.codebase/` files (CONVENTIONS.md, STRUCTURE.md, STACK.md).

**What's covered:**

1. **Workspace structure** — `rail-core` (library) + `railc` (CLI stub)
2. **Compilation pipeline diagram** — source → lexer → token stream → parser → AST → name resolution (phase 1+2) → CompileOutput
3. **All 19 source files** documented module-by-module with responsibilities, key types, and connection points
4. **AST type hierarchy** shown as indented tree (Program → items → ... → Expr kinds)
5. **Operator precedence table** (3 levels + Pratt parsing)
6. **Name resolution architecture** — two-phase, per-namespace rib stacks, ResolvedDef enum, ModuleData
7. **Data flow through the system** — arrow diagram + EBNF grammar
8. **Key design decisions** table with 10 entries, each with rationale and code location
9. **Dependency relationships** as ASCII graph
10. **Future architecture** — planned pipeline stages beyond current implementation
</conversation_update>
