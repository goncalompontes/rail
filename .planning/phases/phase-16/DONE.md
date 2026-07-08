# Phase 16 — Done

**Completed:** 2026-07-03T22:30:00Z
**Completed by:** fd-done
**Prior status:** verified
**Steps complete:** 1, 2, 3, 4, 5 (all waves completed)

## Verification

✅ /fd-verify ran — all checks passed before closing

## Codebase Mapping

ℹ️ Codebase mapping reused — already fresh (status: fresh)

## Changed Files

**New codegen module (6 files):**

| File | Lines | Purpose |
|------|-------|---------|
| `rail-core/src/codegen/mod.rs` | 6 | Codegen module root |
| `rail-core/src/codegen/exrail/mod.rs` | 420 | Core types: Opcode (83 variants), 10 identifier newtypes, SignalKind |
| `rail-core/src/codegen/exrail/ir.rs` | 372 | Structural IR: ExrailProgram, Definition (10), Inst (47), IfCondition (15), EventTrigger (11) |
| `rail-core/src/codegen/exrail/render.rs` | 326 | myAutomation.h C++ header renderer |
| `rail-core/src/codegen/exrail/verify.rs` | 495 | ExrailVerify: 4-pass semantic verifier (stateful struct with methods) |
| `rail-core/src/codegen/exrail/tests.rs` | ~1500 | 371 tests covering construction, rendering, verification |

**Modified existing files:**
- `rail-core/src/lib.rs` — added `pub mod codegen;`
- `rail-core/src/semantic/resolution_error.rs` — fixed pre-existing clippy lint

**Planning artifacts:**
- `.planning/STATE.md` — phase 16 state updates
- `.planning/phases/phase-16/` — FEATURE.md, DISCUSS.md (6 decisions), PLAN.md (5 waves), DONE.md
- `.planning/ROADMAP.md` — Phase 16 entry added

## Feature Summary

| Dimension | Detail |
|-----------|--------|
| **IR types** | 47 `Inst` variants covering all EXRAIL categories (MVP + Subroutine + Task + Event) |
| **Structure** | Block-structured IF/ELSE/ENDIF (nested `Inst::If`), named entities via typed newtypes |
| **Render target** | Valid `myAutomation.h` C++ header — all definitions, sequences, events rendered |
| **Verifier** | 4-pass semantic verifier: references, ranges, structure, size — 15 error variants |
| **Tests** | 371 passing, clippy clean, 7 pre-existing ignores |
| **Fix-bug** | Consolidated `ExrailVerify` into stateful struct with methods |

## Acceptance Checklist (D-06)

- [x] (A) ~85 opcodes modeled as typed `Inst` variants
- [x] (B) Block-structured IF/ELSE/ENDIF
- [x] (C) Named entities via typed newtypes
- [x] (D) IR renders to valid `myAutomation.h`
- [x] (E) Verifier catches structural, range, reference, size errors
- [x] (F) Tests covering IR construction, rendering, verification
- [x] (G) `cargo test` passes, `cargo clippy` clean

## Next Steps

- Run `/fd-new-feature` to start Phase 17 (MIR→EXRAIL lowering)
- Use `research/exrail-spec.md` as the target specification
- The IR types at `codegen/exrail/ir.rs` are the consumer API for the lowering pass
