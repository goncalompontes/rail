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
Create PLAN.md for Phase 2 of the Rail compiler at /home/pontes/rail.

## Current state

The type checker at `rail-core/src/semantic/type_check.rs` uses `String` for all type representations. `CompileError` has `message: String`. No HIR exists.

## Decisions (DISCUSS.md)

D-01: `TyKind<'tcx>` enum with `Int, Float, Bool, String, Unit, Unknown, FnDef{params, ret}, Composite(Spur)`
D-02: `TypeInterner` with dedup (rustc pattern), `Ty<'tcx>` pointer type
D-03: `enum CompileError { Resolution(ResolutionError), TypeCheck(TypeError) }` — no more `message: String`
D-04: Scope — TyKind, TypeInterner, TypeChecker rewrite, TypeErrorKind rewrite, CompileError enum, Display impls, ariadne diagnostics (spans + to_report), HIR creation (slotmap/indexmap), pipeline wiring, tests

## Output PLAN.md content

Write the plan with these 10 steps across 4 waves:

**Wave 1: Foundation** (no dependencies)
1. Define `TyKind<'tcx>`, `type Ty<'tcx>`, `TypeInterner` with dedup in type_check.rs (D-01, D-02)
2. Define `CompileError` enum + Display impls for ResolutionError and TypeError (D-03)
3. Define HIR types using slotmap in new file `rail-core/src/semantic/hir.rs` (D-04)

**Wave 2: Type Checker Rewrite** (depends on Wave 1)
4. Rewrite TypeChecker: `String` → `Ty`, update TypeErrorKind, add spans (D-04 items 3-4)
5. Implement ariadne `to_report()` for TypeError (D-04 item 7)
6. Produce HIR nodes during type checking (D-04 item 8)

**Wave 3: Pipeline** (depends on Wave 2)
7. Wire TypeInterner, new CompileError, and HIR through Session::compile()
8. Register `pub mod hir;` in mod.rs

**Wave 4: Tests** (parallel with Wave 2)
9. Update existing tests for new TypeErrorKind fields
10. Add HIR construction tests

Each step should reference its D-XX decisions. Include file paths and key types/functions.

Write the result as pure markdown PLAN.md content. No extra text.

---

ASSISTANT:
Phase 2 PLAN.md written to `.planning/phases/phase-2/PLAN.md` (11,523 bytes, 10 steps across 4 waves).

**Summary of the plan:**

| Wave | Steps | Content |
|------|-------|---------|
| **1 — Foundation** | 1–3 | `TyKind`/`Ty`/`TypeInterner` in type_check.rs, `CompileError` enum + `Display` impls, HIR types in new `hir.rs` |
| **2 — Rewrite** | 4–6 | TypeChecker rewrite `String→Ty`, ariadne `to_report()`, HIR production during type checking |
| **3 — Pipeline** | 7–8 | Wire everything through `Session::compile()`, register `pub mod hir` |
| **4 — Tests** | 9–10 | Update existing tests for `Ty`-based `TypeErrorKind`, add HIR construction tests |

Each step references its D‑XX decisions, file paths, and key types. Success criteria cover build, clippy, test pass, and structural invariants.
</conversation_update>
