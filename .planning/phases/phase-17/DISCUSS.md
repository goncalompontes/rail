# Discussion: MIR→EXRAIL Lowering

**Phase:** 17
**Date:** 2026-07-03
**Topic:** MIR→EXRAIL lowering pass — the core codegen phase bridging Rail's optimization pipeline to the EXRAIL target format.

## Preflight Evidence Used

- Tech stack: Rust (edition 2024, nightly), Cargo workspace (rail-core + railc)
- MIR types: `MirProgram`, `Cfg`, `BasicBlock`, `Instruction { dst, op }`, `Op { Call, Copy, Binary, etc. }`, `Terminator { Branch, Jump, Return }`
- EXRAIL IR: `ExrailProgram { definitions, sequences, event_handlers }`, `Inst` (47 variants), `Definition` (10)
- Prior phases: Phase 15 (EXRAIL spec), Phase 16 (EXRAIL IR types, renderer, verifier)
- MIR debug/test pattern: `make_cfg()` helper constructs test programs
- Design intent: each ExrailIntrinsic variant decides its own lowering logic

## Decisions

### D-01: Opcode Mapping — Intrinsic-based
**Topic:** How to recognize which MIR Op::Call maps to which EXRAIL Inst
**Decision:** Add `ExrailIntrinsic` enum to MIR `Op`. When the type checker/HIR→MIR lower recognizes a call to a known EXRAIL built-in, emit `Op::IntrinsicCall { intrinsic, args }` instead of generic `Op::Call`. Each `ExrailIntrinsic` variant implements its own lowering logic via a `lower()` method.
**Rationale:** Avoids fragile name-matching. Each intrinsic owns its lowering, keeping the codegen pass clean and extensible.

### D-02: CFG Flattening — Structured-only
**Topic:** How to flatten MIR CFG into sequential EXRAIL
**Decision:** Structured-only flattening. Branch(cond, then, else) → Inst::If { then_body, else_body }. Jump → fall-through (inline the target block). Return → Inst::Return. Error on irreducible CFGs.
**Rationale:** Rail has no loop constructs yet. All MIR CFGs are structured if/else patterns from the frontend. EXRAIL CALL stack is limited to depth 4, making recursive loop simulation impractical. Extend when loops are added to the language.

### D-03: Definition Extraction — Intrinsic-driven
**Topic:** How to extract TURNOUT, SIGNAL, etc. from MIR into Definition variants
**Decision:** Intrinsic-driven. When type checking recognizes a MakeComposite targeting a known layout type, emit `IntrinsicCall { intrinsic: Intrinsic::Define(DefVariant), args }`. The codegen pass collects all Define intrinsics into `ExrailProgram.definitions` and drops them from sequences.
**Rationale:** Consistent with D-01's intrinsic approach. Each Define variant carries its own extraction logic.

### D-04: Testing Strategy — Co-located inline unit tests
**Topic:** How to test the lowering pass
**Decision:** Follow existing project conventions: co-located `#[cfg(test)] mod tests { ... }` blocks with programmatic MIR construction helpers (following the `make_cfg()` pattern in optimizer/passes/mod.rs). Construct MirProgram instances, lower to ExrailProgram, assert on resulting IR or rendered output.
**Rationale:** Matches the established project testing pattern. No external test framework, no snapshot testing.

### D-05: Acceptance Criteria
**Topic:** Definition of done
**Decision:** All 8 criteria:
- (A) ExrailIntrinsic enum defined with variants for all EXRAIL commands
- (B) Each intrinsic variant implements its own `lower()` method
- (C) CFG flattening: Branch → Inst::If with block-structured bodies
- (D) Definition extraction: ExrailProgram.definitions populated from Define intrinsics
- (E) Startup block: MIR startup CFG → EXRAIL startup sequence
- (F) Full pipeline integration: Rail source → compile → valid EXRAIL IR → render → verify
- (G) Co-located unit tests for every lowering component
- (H) cargo test passes, cargo clippy -- -D warnings passes

## Suppressed Questions

None — all questions were asked and answered.

## Next Steps

Run `/fd-plan` to create a wave-structured execution plan from these decisions.
