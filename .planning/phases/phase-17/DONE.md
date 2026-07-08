# Phase 17 — Done

**Completed:** 2026-07-03T23:45:00Z
**Completed by:** fd-done
**Prior status:** verified
**Steps complete:** 1, 2, 3, 4, 5 (all waves completed)

## Verification

✅ /fd-verify ran — all checks passed before closing

## Codebase Mapping

ℹ️ Codebase mapping reused — already fresh (status: fresh)

## Changed Files

**New files:**

| File | Lines | Purpose |
|------|-------|---------|
| `rail-core/src/optimizer/intrinsic.rs` | 420 | ExrailIntrinsic enum (13 variants), Operand, ExrailDefinition, per-variant lower() methods |
| `rail-core/src/codegen/exrail/lower.rs` | 230 | MirToExrail lowering pass (CFG flattening, definition extraction, startup mapping) |

**Modified files:**

| File | Change |
|------|--------|
| `rail-core/src/optimizer/types.rs` | Added `Op::IntrinsicCall` variant + result_type arm |
| `rail-core/src/optimizer/mod.rs` | Added `pub mod intrinsic;` |
| `rail-core/src/optimizer/mir.rs` | Added IntrinsicCall arms in MirVerify |
| `rail-core/src/optimizer/passes/dce.rs` | Added IntrinsicCall to has_side_effect |
| `rail-core/src/optimizer/passes/visit.rs` | Added IntrinsicCall to walk_operands |
| `rail-core/src/codegen/exrail/mod.rs` | Added `pub mod lower;` |
| `rail-core/src/codegen/exrail/ir.rs` | Added `PartialEq` to `Inst` and `IfCondition` derives |

## Feature Summary

| Dimension | Detail |
|-----------|--------|
| **Intrinsic enum** | 13 ExrailIntrinsic variants covering EXRAIL commands (Throw, Close, Toggle, Fwd, Rev, Speed, Set, Reset, Red, Green, Amber, Delay, Define) + 6 ExrailDefinition variants for compile-time declarations |
| **Lowering** | `MirToExrail` struct flattens CFGs (Branch→Inst::If, Jump→fall-through, Return→end), extracts definitions from Define intrinsics, maps startup CFGs |
| **Pipeline** | `lower_program(&MirProgram) -> ExrailProgram` → `.render()` → `ExrailVerify::verify()` |
| **Tests** | 410 passing, 7 pre-existing ignores, clippy -D warnings clean |
| **Security** | 3 findings fixed during review (SlotMap panic guard, Operand truncation clamping, DCE retention) |

## Acceptance Checklist (D-05)

- [x] (A) ExrailIntrinsic enum with 13 variants
- [x] (B) Each intrinsic implements its own `lower()` method
- [x] (C) CFG flattening: Branch → Inst::If with block-structured bodies
- [x] (D) Definition extraction: 6 definition types collected into ExrailProgram.definitions
- [x] (E) Startup block: MIR startup CFG → EXRAIL sequence
- [x] (F) Full pipeline: MIR → lower → render → verify
- [x] (G) 10+ unit tests across all components
- [x] (H) `cargo test` passes (410/410), `cargo clippy -- -D warnings` clean

## Next Steps

- Run `/fd-new-feature` to start Phase 18 (wire intrinsic emission into HIR→MIR lower, enable full Rail source → EXRAIL pipeline)
- The public API `lower_program()` is ready for integration into Session
- The next phase should bridge the gap between Session::compile() output and lower_program() input
