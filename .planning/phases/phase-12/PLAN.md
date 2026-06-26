# Plan: Phase 12 — EXRAIL Codegen Backend + Annotation System

## Overview

Implement the EXRAIL code generation backend, transforming optimized MIR into
executable EXRAIL scripts for DCC-EX CommandStation. Also implement an
attribute-based annotation system (`##[intrinsic("...")]`) to mark built-in
procedures that map directly to EXRAIL runtime commands.

## Decisions (from DISCUSS.md)

- D-01: EXRAIL AST types + pretty-printer
- D-02: Attribute-based intrinsic annotation (`#[intrinsic("name")]` on proc decls)
- D-03: MVP scope = startup + intrinsics + bindings + composites (state machines deferred)
- D-04: All three testing levels (structural AST, snapshot, integration)
- D-05: Recursive lowering functions (matching MirLower pattern)

## Steps

### Wave 0 — EXRAIL Command Research (blocks everything)

#### Step 0 — Research EXRAIL commands from memory database
**Files:** research notes → `docs/EXRAIL_COMMANDS.md`
**Sources:** obsidian-kb `exrail.md` (18 categories, ~150 commands), DCC-EX documentation
**Output:** Documented MVP-relevant EXRAIL command subsets:
- **I/O Output**: SET, RESET, WRITE, PWM, SERVO, CONFIGURE_SERVO
- **Sensor/Input**: SENSOR, IF, IFNOT, IF_ALL, IF_ANY, AT, AFTER
- **Flow Control**: DELAY, DELAYRANDOM, DELAYMINS, DONE
- **Declaration/Entry**: AUTOMATION, SEQUENCE, AUTOSTART
- **Turnout**: THROW, CLOSE, TURNOUT, TOGGLE_TURNOUT
- **Signal**: SIGNAL, RED, AMBER, GREEN
- **Loco**: SETLOCO, SPEED, FWD, REV, STOP, ESTOP
- **Device Declarations**: PIN_TURNOUT, TURNOUT, SENSOR, SIGNAL, SERVO,, SERVO_TURNOUT
- **Event Callbacks**: ONSENSOR, ONTHESW, ONCHANGE, ONRED, ONCLOSE
- **Device Objects**: BITMAP_SET, BITMAP_CLR, BITMAP_GET, RESERVE, FREE
- **Display**: PRINT, PRINTLN
- **Power**: POWERON, POWEROFF, SET_POWER

### Wave 1 — Foundation (parallel, after Wave 0)

#### Step 1 — Define EXRAIL AST types (D-01)
**Files:** New `rail-core/src/codegen/` module root, `rail-core/src/codegen/exrail.rs`
**Task:** Define types mirroring EXRAIL language structure.

#### Step 2 — Research EXRAIL attribute syntax (D-02)
**Files:** research notes
**Research sources:** rustc `#[rustc_intrinsic]` pattern, RFcs
**Output:** Design for `#[intrinsic("command_name")]` attribute on proc declarations.

#### Step 3 — Add #[intrinsic] attribute to parser (D-02)
**Files:** `rail-core/src/parser/proc.rs`, `rail-core/src/ast.rs`
**Task:**
- Add `attributes: Vec<Attribute>` field to `ProcDef` in AST
- Parse `#[intrinsic("name")]` before `proc` keyword

#### Step 4 — Thread intrinsic through resolution/HIR (D-02)
**Files:** `rail-core/src/semantic/resolution.rs`, `rail-core/src/semantic/hir.rs`
 **Task:** Preserve intrinsic annotation through name resolution and HIR lowering.

### Research Gate 1 (after Wave 1, before Wave 2)

#### R1 — Research lowering patterns
**Sources:** MirLower pattern, Dragon Book § 8, LLVM target lowering
**Output:** Confirm recursive lowering architecture (D-05).

### Wave 2 — Lowering (after Wave 1 + R1)

#### Step 5 — Implement EXRAIL pretty-printer (D-01)
**Files:** `rail-core/src/codegen/pretty.rs`
 **Task:** Implement Display for ExrailProgram with proper EXRAIL formatting.

#### Step 6 — Implement lower_startup (D-03, D-05)
**Files:** `rail-core/src/codegen/lower.rs`
**Task:** Lower MirProgram.startup → ExrailBlock(Sequence).

#### Step 7 — Implement intrinsic dispatch (D-02, D-05)
**Files:** `rail-core/src/codegen/lower.rs`
**Task:** Match Op::MethodCall against known intrinsic names, emit ExrailStmt.

#### Step 8 — Implement lower_binding (D-03, D-05)
**Files:** `rail-core/src/codegen/lower.rs`
**Task:** Lower binding declarations to EXRAIL declarations.

#### Step 9 — Implement lower_composite (D-03, D-05)
**Files:** `rail-core/src/codegen/lower.rs`
**Task:** Lower MakeComposite to EXRAIL device declarations.

#### Step 10 — Implement lower_program orchestrator (D-05)
**Files:** `rail-core/src/codegen/mod.rs`, `rail-core/src/codegen/lower.rs`
**Task:** Top-level lower_program(mir) → ExrailProgram.

### Research Gate 2 (after Wave 2, before Wave 3)

#### R2 — Research integration patterns
**Sources:** session.rs compile flow, insta/trybuild docs
**Output:** Codegen output integration point, snapshot testing setup.

### Wave 3 — Pipeline Integration + Tests (after Wave 2 + R2)

#### Step 11 — Wire codegen into Session (D-04)
**Files:** `rail-core/src/semantic/session.rs`
**Task:** Add codegen phase after optimize_program().

#### Step 12 — Structural AST tests (D-04)
**Files:** `rail-core/src/codegen/tests.rs`
**Task:** Assert ExrailProgram structural equality.

#### Step 13 — Snapshot tests (D-04)
**Files:** tests/codegen/ or rail-core/src/codegen/tests.rs`
**Task:** Snapshot tests comparing Rail input to EXRAIL output.

#### Step 14 — Integration tests (D-04)
**Files:** tests/codegen_integration.rs`
**Task:** Full pipeline: Rail source → compile → verify EXRAIL output.

## New Files

| File | Purpose |
|——|——--|
| rail-core/src/codegen/mod.rs | Module root |
| rail-core/src/codegen/exrail.rs | EXRAIL AST types |
| rail-core/src/codegen/lower.rs | MIR→EXRAIL lowering |
| rail-core/src/codegen/pretty.rs | EXRAIL pretty-printer |
| docs/EXRAIL_COMMANDS.md | EXRAIL command reference |

## Modified Files

| File | Change |
|——|——-|
| rail-core/src/lib.rs | Add pub mod codegen |
| rail-core/src/parser/proc.rs | Parse #[intrinsic] |
| rail-core/src/ast.rs | Add attributes to ProcDef |
| rail-core/src/semantic/resolution.rs | Preserve intrinsic |
| rail-core/src/semantic/hir.rs | Add intrinsic fields |
| rail-core/src/semantic/session.rs | Wire codegen phase |

## Verification

cargo build -p rail-core && cargo test -p rail-core && cargo clippy -p rail-core -- -D warnings

## Rollback

- git checkout -- rail-core/src/ for code issues
- rm -rf rail-core/src/codegen/ to remove the entire new module
