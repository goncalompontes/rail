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
Write the completed discussion artifact at `/home/pontes/rail/.planning/phases/phase-5/DISCUSS.md`. Create the directory if it doesn't exist.

```markdown
# Discussion: Composite Instantiation Lowering

**Phase:** 5
**Date:** 2026-06-24
**Topic:** Adding composite type support to HIR and MIR

## Preflight Evidence Used

- Tech stack: Rust edition 2024, bumpalo arena, lasso interner, chumsky parser, slotmap, ariadne
- Prior decisions loaded: D-05 (multi-phase MIR rollout), D-06 through D-09 (MIR design)
- Questions suppressed by evidence: 5

## Decisions

D-10: **HirItem::Composite** — Add variant to HIR with name, fields, methods. Used as structural metadata for init_expr lowering and name resolution. Produces no MIR directly.

D-11: **Op::MakeComposite** — One MIR variant for composite construction: `Op::MakeComposite { ty: Ty<'tcx>, args: Vec<Value<'tcx>> }`. Named construction resolved to positional during lowering.

D-12: **HirExprKind::MakeComposite** — New HIR expression variant for composite construction. Implemented via dedicated `check_init_expr` method on TypeChecker. Returns `HirExpr { kind: HirExprKind::MakeComposite { ty, args }, ty }`.

D-13: **MIR-level type verification** — Add a verify pass that checks well-typedness of MIR after lowering: operand types match instruction constraints, MakeComposite arg types match field types, binary/unary operand types are valid, etc.

## Constraints

C-01: **EXRAIL const-eval requirement** — EXRAIL does not support runtime composite values. MakeComposite args must be compile-time constants (`Value::Const`). MIR lowering should verify this; constant propagation may be needed before codegen.

## Answered Recommendations

RQ-01: HIR composite representation — user chose HirItem::Composite variant (D-10)
RQ-02: MIR Op variants — user chose single positional MakeComposite (D-11)
RQ-03: InitExpr lowering — user chose dedicated check_init_expr + HirExprKind::MakeComposite (D-12)
RQ-04: Verification — user agreed with 4-layer test coverage + MIR type verification (D-13)

## Suppressed Questions

- "What AST nodes exist for composites?" — answered by: ast.rs (CompositeDef, InitExpr, InitKind)
- "What resolver constructs exist?" — answered by: resolution.rs (ResolvedDef::Composite, resolve_composite)
- "What type checker support exists?" — answered by: type_check.rs (TyKind::Composite, BindingKind::Init)
- "What HIR items currently exist?" — answered by: hir.rs (only ProcDef + Startup)
- "What MIR ops already exist?" — answered by: mir.rs (Op::Field exists, no MakeComposite)

## Open Questions

None.

## Next Steps

Run /fd-plan to create an implementation plan from these decisions.
```

Make sure the directory exists before writing.

---

ASSISTANT:
The directory and file have been created at `/home/pontes/rail/.planning/phases/phase-5/DISCUSS.md`. The flowdeck block is expected — that fires when trying to execute a plan, not relevant to writing the artifact.
</conversation_update>
