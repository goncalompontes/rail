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
Write the completion artifact at `/home/pontes/rail/.planning/phases/phase-8/DONE.md`:

```markdown
# Phase 8 — Typed Unique IDs After Name Resolution

**Completed:** 2026-06-24T23:00:00Z
**Completed by:** fd-done
**Prior status:** verified
**Steps complete:** [ir.rs types, resolver IDs, HIR DefKind, type checker tables, MIR ProcId, optimizer ProcId]

## Verification

✅ /fd-verify ran — all checks passed before closing

## Codebase Mapping

✅ Codebase mapping refreshed (status: fresh)

## Changed Files

- `rail-core/src/semantic/ir.rs` — new: DefId, ProcId, BindingId, LocalId, DefKind, ProcTable, BindingTable
- `rail-core/src/semantic/mod.rs` — pub mod ir
- `rail-core/src/semantic/hir.rs` — Path(Spur) → Path(DefKind, Spur), HirProgram uses tables
- `rail-core/src/semantic/resolution.rs` — produces typed_defs, alloc_proc_id/alloc_binding_id
- `rail-core/src/semantic/type_check.rs` — produces ProcTable/BindingTable, uses DefKind
- `rail-core/src/semantic/session.rs` — wires typed_defs
- `rail-core/src/optimizer/mir.rs` — MirProgram.procs: HashMap<ProcId, Cfg>, Op::Call { callee: ProcId }
- `rail-core/src/optimizer/passes/mod.rs` — CallGraph keyed by ProcId
- `rail-core/src/optimizer/passes/dce.rs` — dce_program uses ProcId
- `rail-core/src/optimizer/passes/ip.rs` — IP passes use ProcId

## Next Steps

- Run `/fd-status` to see the full project state
- Run `/fd-new-feature` to start Phase 9 (EXRAIL codegen backend)
- Run `/fd-deploy-check` if preparing for production deployment
```

---

ASSISTANT:
Written to `/home/pontes/rail/.planning/phases/phase-8/DONE.md`.
</conversation_update>
