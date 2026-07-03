# Discussion: Intrinsic system — annotated procs + IntrinsicKind storage bank

**Phase:** 16
**Date:** 2026-07-03
**Topic:** Intrinsic system design for Rail compiler

## Preflight Evidence Used

- Tech stack: Rust (nightly), chumsky parser, logos lexer, slotmap, lasso interner, bumpalo arena, ariadne diagnostics
- Prior decisions loaded: Phase 15 design doc (MIR spec), EXRAIL command reference from codegen branch
- Questions suppressed by evidence: 8 (ProcData structure, Op enum shape, no `@` token, no annotation parser, no ProcDef annotation field, no stdlib, DCE coverage, verifier coverage)

## Decisions

D-01: **IntrinsicKind variants (first pass)** — 19 intrinsics covering pin I/O, timing, signals, turnouts, sensors, and DCC loco control:

| Intrinsic | EXRAIL | Signature | Side Effects |
|-----------|--------|-----------|:---:|
| `PinOn` | `SET(pin)` | `(pin: Int) -> ()` | ✅ |
| `PinOff` | `RESET(pin)` | `(pin: Int) -> ()` | ✅ |
| `Wait` | `DELAY(ms)` | `(ms: Int) -> ()` | ✅ |
| `SignalRed` | `RED(pin)` | `(pin: Int) -> ()` | ✅ |
| `SignalAmber` | `AMBER(pin)` | `(pin: Int) -> ()` | ✅ |
| `SignalGreen` | `GREEN(pin)` | `(pin: Int) -> ()` | ✅ |
| `SignalIsRed` | `IFRED(pin)` | `(pin: Int) -> Bool` | ❌ |
| `SignalIsAmber` | `IFAMBER(pin)` | `(pin: Int) -> Bool` | ❌ |
| `SignalIsGreen` | `IFGREEN(pin)` | `(pin: Int) -> Bool` | ❌ |
| `TurnoutThrow` | `THROW(id)` | `(id: Int) -> ()` | ✅ |
| `TurnoutClose` | `CLOSE(id)` | `(id: Int) -> ()` | ✅ |
| `TurnoutIsThrown` | `IFTHROWN(id)` | `(id: Int) -> Bool` | ❌ |
| `TurnoutIsClosed` | `IFCLOSED(id)` | `(id: Int) -> Bool` | ❌ |
| `SensorActive` | `IF(pin)` | `(pin: Int) -> Bool` | ❌ |
| `SensorNotActive` | `IFNOT(pin)` | `(pin: Int) -> Bool` | ❌ |
| `LocoSpeed` | `SPEED(n)` | `(n: Int) -> ()` | ✅ |
| `LocoFwd` | `FWD(n)` | `(n: Int) -> ()` | ✅ |
| `LocoRev` | `REV(n)` | `(n: Int) -> ()` | ✅ |
| `LocoStop` | `STOP` | `() -> ()` | ✅ |

D-02: **Annotation syntax** — `@intrinsic("name")` as a proc attribute preceding `pub`/visibility. The annotation parser is a chumsky combinator that consumes `@intrinsic("name")` and attaches the name to the ProcDef.

D-03: **Storage** — `IntrinsicKind` enum in a new `rail-core/src/intrinsic.rs` module. Each variant carries its EXRAIL lowering as a method or associated data. `ProcData` gets an `intrinsic: Option<IntrinsicKind>` field.

D-04: **MIR Op** — `Op::Intrinsic { kind: IntrinsicKind, args: Vec<Value<'tcx>> }` variant in the MIR Op enum. Lowered from `HirExprKind::Call` when the callee `ProcData` has `intrinsic: Some(...)`.

D-05: **DCE** — `Instruction::has_side_effects()` returns `true` for `Op::Intrinsic` where `IntrinsicKind::has_side_effects()` is true.

## Answered Recommendations

RQ-01: Which intrinsics for first pass?
  Recommendation: 19 variants covering pin I/O, signals, turnouts, sensors, timing, and DCC loco control
  User choice: Confirmed 19, plus signal/turnout IF* query variants
  Rationale: Validates the full annotation→MIR→DCE pipeline with representative EXRAIL surface
  Asked by: discusser
  Stage: discuss

## Suppressed Questions

- "What does ProcData look like?" → answered by: rail-core/src/semantic/ir.rs
- "What does Op look like?" → answered by: rail-core/src/optimizer/types.rs
- "Does `@` token exist?" → answered by: rail-core/src/lexer.rs (no)
- "Is there an existing annotation parser?" → answered by: rail-core/src/parser/proc.rs (no)
- "Does ProcDef have annotation field?" → answered by: rail-core/src/ast.rs (no)
- "Is there a stdlib on main?" → answered by: codebase exploration (no)
- "Is Op::Intrinsic handled in DCE?" → answered by: rail-core/src/optimizer/passes/dce.rs (no)
- "Is Op::Intrinsic in the verifier?" → answered by: rail-core/src/optimizer/mir.rs (no)

## Open Questions

None.

## Next Steps

Run `/fd-plan` to create the implementation plan from these decisions.
