# Discussion: DeviceDef Builtin System

**Phase:** 21
**Date:** 2026-07-08
**Topic:** DeviceDef builtin system for the recode pipeline

## Preflight Evidence Used

- Tech stack: Rust nightly 2024, Cargo workspace, 2 crates (rail-core + railc)
- Prior decisions loaded: yes (Phase 21 PLAN.md was confirmed)
- Questions suppressed by evidence: 10

## Decisions

**D-01: Target pipeline** — Recode pipeline.
- Rationale: User explicitly chose recode despite risks (type checker is stubs, no pipeline integration, no tests). Scope reduced to compensate (D-03).
- Risk acknowledged: recode has no test coverage, type checker is stubs, not wired into Session::compile(). Mitigated by D-03 (registration only).

**D-02: Initial device type set** — Turnout, Signal, Sensor, Loco, Roster (5 types).
- Sub-variants deferred: TurnoutLinear, PinTurnout, ServoTurnout, VirtualTurnout, SignalH, VirtualSignal, DccSignal, DccXSignal, ServoSignal, NeopixelSignal.
- Rationale: Matches existing stdlib coverage. Roster needed for EXRAIL definition emission. Sub-variants add no new methods — only different definition metadata.

**D-03: Implementation scope** — Level C (Tasks 1-4 only).
- Task 1: DeviceDef types (DeviceKind, DeviceDef, Ty::Device, IdVec<DeviceDef> in DefStore)
- Task 2: register_builtins() in Env
- Task 3: Verify namespace integration only
- Task 4: Verify resolver integration only
- **Deferred to Phase 22:** Task 5 (type checker) and Task 6 (codegen: Fon/Foff, ExrailDefinition expansion)
- Rationale: Type checker is all TODO stubs. register_builtins() alone is independently verifiable via unit tests.

**D-04: Acceptance criteria** — Unit tests for DeviceDef types, DefStore, and register_builtins() plus compilation check.
- Unit tests in ty.rs: DeviceKind variants
- Unit tests in store.rs: allocate/retrieve DeviceDef round-trip
- Unit tests in env.rs: register_builtins() verification
- cargo build -p rail-core passes with zero errors, zero new warnings

**D-05: Workflow class** — Standard (plan → execute → verify).
- Rationale: ~200 lines new code, 2 files modified, patterns are clear from existing code. Standard provides plan check + review gate.

## Answered Recommendations

RQ-01: Which pipeline to target?
  Recommendation: Production pipeline (semantic/)
  User choice: Recode pipeline
  Rationale: User explicitly overrode recommendation
  Asked by: discusser | Stage: discuss | Timestamp: 2026-07-08T12:XX:XXZ

RQ-02: Which device types to support initially?
  Recommendation: 5 types (Turnout, Signal, Sensor, Loco, Roster)
  User choice: Confirmed recommendation
  Rationale: Matches stdlib coverage + Roster for EXRAIL emissions
  Asked by: discusser | Stage: discuss | Timestamp: 2026-07-08T12:XX:XXZ

RQ-03: Minimum viable type checker approach?
  Recommendation: Level B (Device-only inference)
  User choice: Level C (Registration only, Tasks 1-4)
  Rationale: User chose to defer type checker entirely
  Asked by: discusser | Stage: discuss | Timestamp: 2026-07-08T12:XX:XXZ

RQ-04: Acceptance criteria?
  Recommendation: Unit tests (Approach B) + compilation check (Approach A)
  User choice: Confirmed recommendation
  Rationale: Unit tests provide concrete evidence for registration
  Asked by: discusser | Stage: discuss | Timestamp: 2026-07-08T12:XX:XXZ

RQ-05: Workflow class?
  Recommendation: Standard
  User choice: Confirmed recommendation
  Rationale: ~200 lines, 2 files, clear patterns
  Asked by: discusser | Stage: discuss | Timestamp: 2026-07-08T12:XX:XXZ

## Suppressed Questions

- "What is the tech stack?" → answered by: Cargo.toml (Rust nightly, 2-crate workspace)
- "Does the recode pipeline exist?" → answered by: files exist at rail-core/src/recode/
- "Is the recode pipeline integrated into compilation?" → answered by: no, Session::compile() does not call recode
- "Is the recode type checker implemented?" → answered by: no, it's all TODO stubs
- "What device types does EXRAIL support?" → answered by: 15 variants from code exploration
- "What device types are currently in stdlib?" → answered by: Turnout, Signal, Sensor, Loco
- "What ExrailDefinition and ExrailIntrinsic variants exist?" → answered by: code exploration of intrinsic.rs and exrail/ir.rs
- "Does EXRAIL IR have Fon/Foff?" → answered by: yes, Inst::Fon/Inst::Foff in exrail/ir.rs
- "Does ExrailIntrinsic have Fon/Foff?" → answered by: no, missing — deferred to Phase 22
- "Is there existing Ty::Loco in recode?" → answered by: no, only Ty::Unit placeholder in resolve.rs

## Open Questions

None — all design decisions resolved.

## Out of Scope

- Recode type checker implementation for DeviceDef (Phase 22)
- Fon/Foff in ExrailIntrinsic (Phase 22, with Task 6)
- Expanded ExrailDefinition variants beyond current coverage (Phase 22, with Task 6)
- 10 EXRAIL device sub-variants (later phase)
- Recode pipeline integration into Session::compile() (later phase)
- Changes to production pipeline (semantic/, optimizer/, codegen/)

## Next Steps

Run `/fd-plan` to create the implementation plan from these decisions.
