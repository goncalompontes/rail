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
Revise the Phase 7 plan for the rail compiler at /home/pontes/rail. The current plan is too narrow — it only fixes known lint issues. The user wants a genuine ARCHITECTURE AUDIT that reviews code quality, data structures, type safety, invariants, and Rust best practices before making changes.

## New structure for Phase 7

The phase has two sub-phases:
- **Phase 7a — Audit**: Systematically review each module in the compiler pipeline, producing an audit report with findings and recommendations
- **Phase 7b — Improvements**: Implement the recommendations from the audit report

### Phase 7a: Audit modules to review

Each module in the pipeline should be audited for:

1. **Data structure choices** — Are we using the right collections? (Vec vs SmallVec vs IndexMap, Box vs arena, etc.)
2. **Type safety** — Can invalid states be represented? Should we use newtypes, enums, or state machines?
3. **Invariant enforcement** — Are invariants checked at boundaries or assumed? Should they be encoded in types?
4. **Rust best practices** — Ownership patterns, borrowing, error handling (thiserror/anyhow?), trait design
5. **Compiler architecture patterns** — Are we following established compiler patterns (visitor pattern, query system, arena patterns, interning)?
6. **Dead or redundant code** — What's unused or could be simplified?

### Modules to audit

1. **lib.rs + mod files** — Module structure, visibility, re-exports
2. **interner.rs** — Global interner pattern vs threaded. Is LazyLock<ThreadedRodeo> the right choice?
3. **lexer.rs** — Token design, error token handling, span management
4. **ast.rs** — Type definitions: is `Expr<'bump>` Copy handle correct? Are enum variant sizes reasonable? NodeId design?
5. **parser/** — Combinator patterns: is chumsky still the right choice? ParseState design? Error recovery?
6. **semantic/resolution.rs** — Rib stack design, HashMap vs IndexMap for scope ordering, Recursive module loading
7. **semantic/type_check.rs** — TypeInterner hash collision, TyKind arena pattern, error collection pattern
8. **semantic/hir.rs** — Tree-vs-arena decision (Box vs Vec), Debug derives, HirItem design
9. **optimizer/mir.rs** — MirLower Result vs panic, TempId allocation, SlotMap usage, MirVerify structure
10. **session.rs** — Error propagation, multi-error support, pipeline architecture
11. **pretty.rs** — DisplayWith trait design, formatting patterns
12. **railc/** — CLI stub, future binary architecture
13. **Cargo.toml** — Dependency choices, feature flags, resolver version

### Audit output

Each module audit should produce structured findings:
- **Severity**: HIGH / MEDIUM / LOW / INFO
- **Category**: data-structures / type-safety / invariants / best-practices / compiler-patterns / dead-code
- **Description**: What the issue is
- **Recommendation**: How to fix it
- **Effort**: small / medium / large

### Implementation steps for Phase 7

**Step 1** — Audit interner.rs, lexer.rs, ast.rs (frontend modules)
**Step 2** — Audit parser/ directory (parsing pipeline)
**Step 3** — Audit semantic/ directory (resolution, type_check, hir, session)
**Step 4** — Audit optimizer/ directory (mir, MirVerify)
**Step 5** — Audit pretty.rs, railc/, Cargo.toml (peripheral modules)
**Step 6** — Compile audit report into .planning/phases/phase-7/AUDIT.md
**Step 7** — Implement HIGH and MEDIUM findings
**Step 8** — Fix known issues (clippy, resolver, Debug derives, Literal::Unit)
**Step 9** — Tests and verification

Return the revised PLAN.md content.

Note: The audit steps (1-6) are research-only — they don't modify code. Implementation steps (7-9) make changes.

---

ASSISTANT:
Let me explore the codebase structure to inform the audit plan.

---

ASSISTANT:
Now I have complete context. Let me write the revised Phase 7 plan.

---

ASSISTANT:
Let me update the STATE.md and ROADMAP.md to reflect the revised Phase 7 definition.

---

ASSISTANT:
The revised Phase 7 plan has been written to `.planning/phases/phase-7/PLAN.md` and STATE.md updated.

**Summary of changes from the old plan:**

| Aspect | Old Phase 7 (P0-P5) | New Phase 7 (a + b) |
|---|---|---|
| **Scope** | Fix 6 known issues (clippy, resolver, Debug derives, Literal::Unit, configs, docs) | Architecture audit first, then implement findings + known issues |
| **Structure** | Single flat list of tasks | Two sub-phases: 7a (audit, research-only) + 7b (implementation) |
| **Modules audited** | None (task-based) | All 13 module groups across the pipeline |
| **Audit categories** | N/A | 6 categories: data-structures, type-safety, invariants, best-practices, compiler-patterns, dead-code |
| **Output** | Fix the bugs | AUDIT.md with structured findings (severity/category/description/recommendation/effort) |
| **Implementation order** | P0→P6 priority | HIGH findings first, then MEDIUM, then known issues |
| **Wave structure** | Serial steps | 5 waves — parallel research waves, then sequential compilation and implementation |

**Key design decisions in the new plan:**
- Steps 1-5 (audit) are parallel — each module group can be researched independently
- Step 6 (compile report) is sequential after all audits — ensures consistency
- Step 7 (HIGH/MEDIUM fixes) is separate from Step 8 (known issues) — audit findings take priority
- P0 (clippy) and P5 (configs) remain as explicit implementation steps since they're independent of audit findings
</conversation_update>
