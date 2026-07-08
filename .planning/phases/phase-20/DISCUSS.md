# Discussion: Loco and Call Semantics for Parser

**Phase:** 20
**Date:** 2026-07-07
**Topic:** Parser and recode integration for implicit loco, route/automation naming, and async call variants

## Preflight Evidence Used

- Tech stack: Rust (rail-core lib + railc CLI), chumsky parser, bumpalo arena, EXRAIL target
- Prior decisions loaded: yes (loco-context-design, loco-codegen-rule, route-automation-syntax entities in memory)
- Questions suppressed by evidence: 0 (all decisions made in direct discussion)

## Decisions

### Syntax

**D-01: Route/automation syntax** — Both use `name = "desc" { }` form. Name for cross-referencing, description for throttle UI display.
  - `route shuttle = "Shuttle: A to B" { ... }`
  - `automation watchdog = "Watchdog" { ... }`
  - Rationale: EXRAIL spec shows all three sequence types share a flat SequenceId namespace. The ROUTE/AUTOMATION header emits a description string for throttle visibility. The identifier name is needed for call-site reference.

**D-02: Implicit `loco` binding** — All sequence types (proc, route, automation) have `loco` implicitly in scope.
  - `loco` represents the current task's loco field (`task->loco` in EXRAIL VM)
  - Accessed via method syntax: `loco.fwd(50)`, `loco.stop()`, `loco.fon(2)`
  - Assignment: `loco = 42` compiles to `SETLOCO(42)`
  - Rationale: Every EXRAIL task has a loco field. Implicit loco commands (`FWD`, `REV`) operate on `task->loco`. Making it an explicit binding avoids magic while keeping the common case ergonomic.

**D-03: Explicit loco calls** — Named loco values use the same method syntax but compile to X-prefixed EXRAIL commands.
  - `engine.fwd(50)` compiles to `XFWD(engine, 50)`
  - Rationale: EXRAIL provides both implicit and explicit-address forms. The same `.fwd()` method on any loco-typed value works for both.

### Call Semantics

**D-04: Sync calls** — `my_seq()` compiles to `CALL(seq_id)`.
  - Monomorphized at compile time (args baked in)
  - Works with any sequence type (proc, route, automation)

**D-05: Async calls — `launch`** — `launch my_seq()` compiles to `START(seq_id)`.
  - New task, no loco (`task->loco = 0`)
  - Monomorphized at compile time

**D-06: Async calls — `fork`** — `fork my_seq()` compiles to `START_SHARED(seq_id)`.
  - New task copies current loco (`new_task.loco = current_task.loco`)
  - Monomorphized at compile time

**D-07: Async calls — `send`** — `send loco my_seq()` / `send 42 my_seq()` / `send engine my_seq()`.
  - `send loco my_seq()` — current loco transfers to new task → `START_SEND(seq_id)` (current loses it)
  - `send 42 my_seq()` — explicit address → `SENDLOCO(42, seq_id)`
  - `send engine my_seq()` — named loco value → `SENDLOCO(engine_addr, seq_id)`
  - No automatic SETLOCO insertion — loco handling is purely via spawn mechanism
  - Monomorphized at compile time

**D-08: No automatic SETLOCO insertion** — No compiler-directed SETLOCO before loco method calls.
  - `task->loco` is set by the spawning mechanism (launch/fork/send) or by explicit `loco = addr` assignment
  - The compiler trusts `task->loco` is correct at runtime
  - Rationale: The earlier "conservative SETLOCO" design was based on a misunderstanding. EXRAIL's task model handles loco propagation via spawn variants, not via compiler-inserted SETLOCO.

### Sequence Types

**D-09: Sequence type distinction** — Proc, route, and automation are structurally identical sequences.
  - All share the same flat SequenceId namespace (EXRAIL constraint, must be unique)
  - All have `loco` in scope
  - The only difference is the emitted EXRAIL header:
    - `proc` → `SEQUENCE(id)` — not visible to throttles
    - `route` → `ROUTE(id, "desc")` — visible as button on throttles
    - `automation` → `AUTOMATION(id, "desc")` — visible in automation list

## Acceptance Criteria

1. Parser accepts `route name = "desc" { body }` and `automation name = "desc" { body }` syntax
2. `fork expr()` parses as async call with shared loco
3. `send expr name()` parses as async call with specific/transferred loco
4. Recode pipeline injects `loco` binding into rib stack for all sequence bodies
5. Recode declare/define/resolve handles new ProgramItem variants
6. All 456 existing tests continue to pass

## Out of Scope

- EXRAIL codegen for route/automation headers (ProcKind → ROUTE/AUTOMATION/SEQUENCE emission deferred)
- Event handler syntax (`on sensor.active { }`)
- `loco` declaration statement (separate feature)
- `AUTOSTART` keyword

## Decisions

D-01: Route/automation syntax — name = "desc" form
D-02: Implicit loco binding in all sequence types
D-03: Explicit loco calls compile to X-prefixed commands
D-04: Sync calls compile to CALL
D-05: launch → START (no loco)
D-06: fork → START_SHARED (same loco)
D-07: send → START_SEND / SENDLOCO
D-08: No automatic SETLOCO insertion
D-09: Sequence type distinction is purely EXRAIL header metadata

## Open Questions

None — all design decisions resolved.

## Next Steps

Run `/fd-plan` to create implementation plan from these decisions.
