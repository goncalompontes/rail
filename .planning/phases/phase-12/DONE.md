# Phase 12 — Done: EXRAIL Codegen Backend + Annotation System

**Completed:** 2026-06-25
**Completed by:** fd-done
**Prior status:** planned
**Steps complete:** 0-14 + R1 + R2

## Verification

✅ /fd-verify ran — all checks passed before closing

## Codebase Mapping

✅ Codebase mapping refreshed (status: fresh)

## Changed Files

### New files
- `rail-core/src/codegen/mod.rs` — codegen module root
- `rail-core/src/codegen/exrail.rs` — EXRAIL AST types (44 ExrailStmt variants) + Display impl
- `rail-core/src/codegen/lower.rs` — MIR→EXRAIL lowering (lower_program, lower_startup, lower_intrinsic, ~23 tests)
- `rail-core/tests/codegen_test.rs` — integration test
- `docs/EXRAIL_COMMANDS.md` — EXRAIL command reference (18 categories, 150+ commands)

### Modified files
- `rail-core/src/ast.rs` — Attribute struct, attributes on ProcDef
- `rail-core/src/lexer.rs` — # [ ] tokens
- `rail-core/src/parser/proc.rs` — #[intrinsic] attribute parsing
- `rail-core/src/semantic/ir.rs` — DefKind::Intrinsic
- `rail-core/src/semantic/resolution.rs` — intrinsic proc dispatch
- `rail-core/src/semantic/hir.rs` — HirItem::Intrinsic
- `rail-core/src/semantic/type_check/check.rs` — skip intrinsic type checking
- `rail-core/src/semantic/session.rs` — CompileOutput::exrail, codegen pipeline phase
- `rail-core/src/optimizer/mir.rs` — skip HirItem::Intrinsic during lowering
- `rail-core/src/lib.rs` — pub mod codegen
- `rail-core/src/pretty.rs` — ProcDef::new signature update

## Decisions Implemented

- D-01: EXRAIL AST types + pretty-printer
- D-02: Attribute-based intrinsic annotation (#[intrinsic("cmd")])
- D-03: MVP scope = startup + intrinsics + bindings + composites
- D-04: All three testing levels (structural AST, snapshot, integration)
- D-05: Recursive lowering functions

## Test Results (final)

- 320 tests passed, 0 failed, 7 pre-existing ignored
- 0 clippy warnings

## Next Steps

- Run `/fd-status` to see the full project state
- Run `/fd-new-feature` to start the next phase (Phase 13: diagnostics)
