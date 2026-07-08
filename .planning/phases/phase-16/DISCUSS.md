# Discussion: EXRAIL Data Structures & Verifier

**Phase:** 16
**Date:** 2026-07-03
**Topic:** EXRAIL IR types, structural representation, and semantic verifier

## Preflight Evidence Used

- Tech stack: Rust (edition 2024, nightly), Cargo workspace (rail-core + railc)
- MIR pattern: `MirLower`, `MirVerify` in `optimizer/mir.rs`, `Op`/`Instruction` in `optimizer/types.rs`
- EXRAIL spec: 2,077 lines at `research/exrail-spec.md` — ~115 opcodes, 3-byte format, PROGMEM storage
- Type system: `TypeInterner`, `TyKind` in `semantic/type_builder.rs`
- Pipeline: Lex → Parse → Resolve → TypeCheck → HIR → MIR → Optimize → (future: codegen)
- Prior phases: Phase 15 completed (EXRAIL research), Phase 12-14 completed
- Not UI-heavy — pure backend compiler work

## Decisions

### D-01: Opcode Coverage
**Topic:** Which EXRAIL opcodes to model in IR
**Decision:** MVP subset (Definitions, Turnout, Loco, Function, Signal, Output, Sensor, Timing, Flow, Power) + Subroutine (CALL, RETURN, FOLLOW), Task (START, KILL, PAUSE, RESUME, AUTOSTART), and Event (ONCHANGE, ONBUTTON, etc.) — ~80-85 opcodes total
**Rationale:** Covers basic track control, structured subroutines, concurrency, and event-driven automation. Deferred: Section, Stash, Programming Track, Output/Display, Other.

### D-02: IR Structure
**Topic:** How to represent EXRAIL IR in Rust
**Decision:** Hybrid approach with **structural IR** — typed enum with block-structured control flow (IF/ELSE/ENDIF as nested structures, not flat labels), named entities (tasks, routes, signals by name/id), and typed operands. `to_bytes()` flattens to 3-byte format for emission
**Rationale:** Block structure prevents invalid states at construction time. Typed operands provide Rust-level type safety. `to_bytes()` provides clean emission path. Follows MIR conventions.

### D-03: Verifier Checks
**Topic:** What the EXRAIL verifier should validate
**Decision:** Full semantic validation — opcode validity (enforced by typed enum), operand type correctness, operand range checking (VPINs 0-255, speed values 0-127), structural correctness (IF blocks balanced, FOLLOW/CALL targets exist), PROGMEM size limits, subroutine nesting depth, task name uniqueness, event type validity, cross-reference consistency
**Rationale:** Generated code must be 100% valid syntactically and semantically before emission to avoid undefined behavior on the CommandStation.

### D-04: Module Location
**Topic:** Where EXRAIL IR + verifier live in codebase
**Decision:** New `codegen/exrail/` module in rail-core. `codegen/` at top level (parallel to `semantic/`, `optimizer/`), `exrail/` as sub-module
**Rationale:** Leaves room for other compilation targets later (sibling sub-modules under `codegen/`). Matches existing conventions.

### D-05: Pipeline Integration
**Topic:** Whether to stub MIR→EXRAIL lowering
**Decision:** Deferred — IR types + verifier only this phase. MIR→EXRAIL lowering is a future phase
**Rationale:** Keep Phase 16 focused on data structures and verifier. Tests use hand-constructed IR. Lowering will validate IR API when built later.

### D-06: Acceptance Criteria
**Topic:** Definition of done
**Decision:** ALL of the following:
- (A) All ~85 selected opcodes modeled as typed `ExrailInst` variants
- (B) Block-structured control flow (IF/ELSE/ENDIF as nested structures)
- (C) Named entities (tasks, routes, signals by name/id)
- (D) `to_bytes()` encodes IR to 3-byte format correctly
- (E) Verifier catches: structural errors, operand range errors, reference errors, size limits
- (F) Tests covering IR construction, encoding, and verification
- (G) `cargo test` passes, `cargo clippy` clean
**Rationale:** Generated code must be provably correct before emission to hardware.

## Suppressed Questions

None — all questions were asked and answered.

## Open Questions

None.

## Out of Scope (for Phase 16)

- MIR→EXRAIL lowering pass
- Section, Stash, Programming Track, Output/Display, Other opcode categories
- Runtime/CLI integration
- Arduino build system integration
- PROGMEM byte layout optimization

## Next Steps

Run `/fd-plan` to create the implementation plan from these decisions.
