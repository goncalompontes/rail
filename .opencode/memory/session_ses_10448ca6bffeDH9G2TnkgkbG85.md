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
Write the discussion artifact at `/home/pontes/rail/.planning/phases/phase-8/DISCUSS.md`. Create the directory if needed.

```markdown
# Discussion: Typed Unique IDs After Name Resolution

**Phase:** 8
**Date:** 2026-06-24
**Topic:** Replacing `Spur`-based identifiers with typed `DefId`, `ProcId`, `BindingId` slotmap keys across all compiler phases after name resolution.

## Preflight Evidence Used

- Tech stack: Rust 2024, slotmap, lasso, chumsky, bumpalo
- Prior decisions loaded: D-01 through D-22 from phases 1-7
- Questions suppressed by evidence: 4

## Decisions

D-23: **ID architecture** — Follow rustc's approach:
- `DefId` — universal definition ID (slotmap key), identifies any named definition
- `ProcId` — type-safe newtype for procedure definitions
- `BindingId` — type-safe newtype for binding/let definitions
- `LocalId(u32)` — dense per-proc index for statements/expressions within a body (like rustc's ItemLocalId)

D-24: **DefKind enum** — Paths resolve to a typed enum rather than opaque Spur:
```rust
pub enum DefKind {
    Proc(ProcId),
    Binding(BindingId),
    Composite(DefId),
    Field(DefId),
    Builtin,
}
```

D-25: **Data structures**:
- `ProcTable` — `SlotMap<ProcId, ProcData>` + `by_name: HashMap<Spur, ProcId>` for resolution-time lookup
- `BindingTable` — `SlotMap<BindingId, BindingData>` + `by_name: HashMap<Spur, BindingId>`
- `MirProgram.procs` — `SlotMap<ProcId, Cfg<'tcx>>` instead of `HashMap<Spur, Cfg>`
- `Op::Call { callee: ProcId }` instead of `Op::Call { callee: Spur }`

D-26: **HIR path representation**:
- `HirExprKind::Path(Spur)` → `HirExprKind::Path(DefKind)`

D-27: **Phase ordering** (8 waves):
1. Define ID types + tables (new module: `rail-core/src/ir/`)
2. Resolver produces IDs (assigns ProcId, BindingId during resolution)
3. Type checker produces ProcTable/BindingTable instead of raw Vecs
4. HIR switches to DefKind paths
5. MIR switches to SlotMap<ProcId, Cfg> + typed callee
6. Optimizer passes use typed IDs
7. Remove now-unnecessary Spur maps
8. Audit + test cleanup

## Answered Recommendations

RQ-01: Which namespaces? — user chose ProcId + DefId + BindingId (matching rustc pattern)
RQ-02: Design approach — user agreed with slotmap-backed DefId + DefKind enum

## Suppressed Questions

- "What is Spur?" — answered by: codebase (lasso interner handle)
- "What does the current pipeline look like?" — answered by: prior phases
- "What is slotmap?" — answered by: Cargo.toml (slotmap = "1.1.1")
- "What is rustc's DefId?" — answered by: research (CrateNum + DefIndex)

## Open Questions

None.

## Next Steps

Run /fd-plan to create an 8-wave implementation plan from these decisions.
```

Make sure the directory exists before writing.

---

ASSISTANT:
Done. Created `/home/pontes/rail/.planning/phases/phase-8/DISCUSS.md` with the full discussion artifact covering D-23 through D-27, answered recommendations, suppressed questions, and next steps.
</conversation_update>
