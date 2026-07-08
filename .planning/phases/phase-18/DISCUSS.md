# Discussion: Intrinsic Emission Wiring

**Phase:** 18
**Date:** 2026-07-03
**Topic:** Wire intrinsic emission into the HIR→MIR lower to enable the full Rail source → EXRAIL pipeline.

## Preflight Evidence Used

- Tech stack: Rust (edition 2024, nightly), Cargo workspace (rail-core + railc)
- ExrailIntrinsic enum, Op::IntrinsicCall, lower_program() — all exist from Phase 17
- MirLower::lower_expr() Call handler at mir.rs:309-327 emits Op::Call only
- HIR HirExprKind::Call { callee, args } → Path(DefKind::Proc(proc_id), name)
- `#[intrinsic(...)]` attribute syntax not yet supported in parser/AST
- Resolver currently has no knowledge of EXRAIL built-ins
- Phase 15 spec: research/exrail-spec.md, Phase 16: EXRAIL IR types, Phase 17: lowering pass

## Decisions

### D-01: Architecture — Prelude with Intrinsic-Annotated Procs
**Topic:** How EXRAIL commands enter the compiler pipeline
**Decision:** Define EXRAIL commands as intrinsic-annotated procs in a prelude module. `#[intrinsic(Throw)]` on a proc definition marks it as an intrinsic. MirLower emits `Op::IntrinsicCall` for calls to intrinsic procs.
**Rationale:** Clean separation — the prelude is a regular `.rail` file, intrinsic info flows naturally through resolution, no special-casing in the resolver for individual names.

### D-02: Parser — `#[intrinsic(...)]` Attribute Syntax
**Topic:** How intrinsic annotations are parsed and stored
**Decision:** Support `#[intrinsic(VariantName)]` attribute syntax on proc definitions. Stored as an `Option<ExrailIntrinsic>` field on `ProcDef` in the AST.
**Rationale:** Minimal syntax addition, carries the exact variant information needed downstream.

### D-03: Mapping — ProcId → ExrailIntrinsic
**Topic:** How intrinsic info flows from parsing to MirLower
**Decision:** Build a `HashMap<ProcId, ExrailIntrinsic>` during type checking. When the checker visits an intrinsic-annotated proc, it records the mapping. MirLower receives this map and consults it during Call lowering.
**Rationale:** The checker already visits all procs; this is a natural place to collect the mapping.

### D-04: MirLower — Emit IntrinsicCall
**Topic:** How MirLower handles calls to intrinsic procs
**Decision:** In `lower_expr`'s Call handler, after extracting the ProcId, check if it has an intrinsic mapping. If so, emit `Op::IntrinsicCall { intrinsic, args }` instead of `Op::Call { callee, args }`.
**Rationale:** Minimum change to MirLower. The downstream lowering pass already handles IntrinsicCall.

### D-05: Acceptance Criteria
**Topic:** Definition of done
**Decision:**
- (A) Parser supports `#[intrinsic(...)]` on proc definitions
- (B) AST stores the intrinsic annotation on ProcDef
- (C) Checker builds ProcId → ExrailIntrinsic map
- (D) MirLower emits Op::IntrinsicCall for intrinsic procs
- (E) Full pipeline: Rail source with intrinsic call → compile → ExrailProgram with expected Inst
- (F) `cargo test` passes, `cargo clippy -- -D warnings` passes

## Next Steps

Run `/fd-plan` to create a wave-structured execution plan from these decisions.
