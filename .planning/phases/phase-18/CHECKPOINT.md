# Checkpoint

**Saved:** 2026-07-04T00:05:00Z
**Phase:** 18
**Status:** in_progress
**Plan confirmed:** yes

## What was done

This session spanned Phases 15-18:

- **Phase 15** (complete ✅): EXRAIL language research — web search, cloned CommandStation-EX, reverse-engineered the bytecode VM and multi-pass C preprocessor compiler. Produced `research/exrail-spec.md` (2,077 lines).

- **Phase 16** (complete ✅): EXRAIL IR types + renderer + verifier — `codegen/exrail/` module with `ir.rs`, `render.rs`, `verify.rs`. 371 tests.

- **Phase 17** (complete ✅): MIR→EXRAIL lowering — `ExrailIntrinsic` enum, `Op::IntrinsicCall`, `MirToExrail` lowering pass (CFG flattening, definition extraction). 410 tests.

- **Phase 18** (in progress): Intrinsic emission wiring — `#[intrinsic(...)]` attribute parsing, ProcId→ExrailIntrinsic mapping, MirLower emission. Plan confirmed, 4 waves defined, not yet executed.

## What's next

Run `/fd-execute` to start Wave 1 of Phase 18:
- Add `intrinsic: Option<ExrailIntrinsic>` field to `ProcDef` in `ast.rs`
- Parse `#[intrinsic(VariantName)]` in `parser/proc.rs`
- Update all `ProcDef::new()` call sites
