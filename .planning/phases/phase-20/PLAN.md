# Plan: MVP EXRAIL Code Generator with Verifier

**Phase:** 20
**Status:** confirmed

## Decision Trace

| Decision | Topic | Summary |
|----------|-------|---------|
| D-01 | Scope | Intrinsic calls + control flow + constants + procedures + startup. Method/field/composite/binary deferred. |
| D-02 | Snippet | Start simple (turnout controller), build up complexity. |
| D-03 | Verifier | Typed EXRAIL IR + structural/semantic/type checks before text emission. |
| D-04 | Spec Sources | DCC-EX website docs + CommandStation-EX source code for real features. |
| D-05 | Pipeline | Codegen as final step in Session::compile. ExrailProgram in CompileOutput. Verifier in rail-core. |
| D-06 | Out of Scope | Only D-01 deferred variants excluded. |

## Waves

### Wave 0 — EXRAIL Language Specification
- Research DCC-EX website documentation and CommandStation-EX source code (github.com/DCC-EX/CommandStation-EX)
- Extract all EXRAIL syntax, semantics, commands, and architecture
- Write `docs/EXRAIL_SPEC.md` — the authoritative reference document
- **Files:** `docs/EXRAIL_SPEC.md` (new)
- **Dependencies:** none
- **Decision trace:** D-04

### Wave 1 — EXRAIL IR Data Structure
- Create `rail-core/src/codegen/` module directory
- Declare `pub mod codegen;` in `lib.rs`
- Define EXRAIL typed IR in `codegen/exrail.rs`:
  - `ExrailProgram` — top-level: procedures + optional automatic section
  - `ExrailProcedure` — named procedure with commands + labels
  - `ExrailCommand` — typed EXRAIL commands (SET, RESET, DELAY, RED, AMBER, GREEN, etc.)
  - `ExrailValue` — arguments (Int, Bool, PinRef, LabelRef)
  - `ExrailLabel` — named label for control flow targets
  - `ExrailType` — type system for EXRAIL values
- **Files:** `rail-core/src/codegen/mod.rs` (new), `rail-core/src/codegen/exrail.rs` (new), `rail-core/src/lib.rs` (edit)
- **Dependencies:** Wave 0 (spec informs IR design)
- **Decision trace:** D-03, D-05

### Wave 2 — MIR-to-EXRAIL Lowering
- Implement `ExrailLower` struct in `codegen/lower.rs`:
  - `lower(mir: &MirProgram) -> Result<ExrailProgram, LowerError>`
  - Lower procedures → ExrailProcedure (one per MIR Cfg)
  - Lower intrinsic calls (Op::Intrinsic) → ExrailCommand
  - Lower control flow (Terminator::Branch) → ExrailCommand::If/IfNot + GOTO
  - Lower control flow (Terminator::Jump) → ExrailCommand::Goto
  - Lower constants (Value::Const) → inline command arguments
  - Lower startup block → ExrailProgram.automatic section
  - Skip intrinsic-only procs (they have no MIR body)
- **Files:** `rail-core/src/codegen/lower.rs` (new), `rail-core/src/codegen/mod.rs` (edit)
- **Dependencies:** Wave 1 (EXRAIL IR types)
- **Decision trace:** D-01

### Wave 3 — EXRAIL Verifier
- Implement `ExrailVerify` struct in `codegen/verify.rs`:
  - `verify(program: &ExrailProgram) -> Vec<ExrailVerifyError>`
  - Structural checks: well-formed commands, correct argument count
  - Semantic checks: GOTO/label targets exist, no duplicate labels
  - Type checks: argument types match command signature, branch conditions are boolean, DELAY args are non-negative integers
  - `ExrailVerifyError` enum with typed error variants (UnknownCommand, TypeMismatch, UndefinedLabel, DuplicateLabel, InvalidArgument, etc.)
- **Files:** `rail-core/src/codegen/verify.rs` (new), `rail-core/src/codegen/mod.rs` (edit)
- **Dependencies:** Wave 1 (EXRAIL IR types)
- **Decision trace:** D-03

### Wave 4 — Text Emission
- Implement `emit(program: &ExrailProgram) -> Result<String, EmitError>` in `codegen/emit.rs`
- EXRAIL text format:
  - `PROCEDURE name` / `DONE` for procedures
  - `AUTOMATIC` / `DONE` for startup block
  - Commands on individual lines: `SET(pin)` / `DELAY(ms)` / etc.
  - Labels as `:label_name` before commands
  - GOTO as `GOTO(label_name)`
- **Files:** `rail-core/src/codegen/emit.rs` (new), `rail-core/src/codegen/mod.rs` (edit)
- **Dependencies:** Wave 1 (EXRAIL IR types)
- **Decision trace:** D-05

### Wave 5 — Pipeline Integration
- Add `exrail: ExrailProgram` field to `CompileOutput`
- Add `CompileError::Codegen(Vec<CodegenError>)` variant (wraps LowerError + ExrailVerifyError + EmitError)
- Wire codegen step in `Session::compile` after `mir.optimize()`:
  1. Lower: `ExrailLower::new().lower(&mir)?`
  2. Verify: `ExrailVerify::new().verify(&exrail)?` → return CompileError::Codegen if errors
  3. Emit: store ExrailProgram in CompileOutput (emit on demand)
- Update `railc/src/main.rs`:
  - Import codegen types
  - On success, call `output.exrail.emit()` and print EXRAIL text
- **Files:** `rail-core/src/semantic/session.rs` (edit), `railc/src/main.rs` (edit)
- **Dependencies:** Waves 2, 3, 4 (full codegen pipeline)
- **Decision trace:** D-05

### Wave 6 — Test Fixtures
- Create turnout controller snippet `.rail` file with:
  - Intrinsic calls (pin_on, pin_off, wait, etc.)
  - Control flow (if/else via Branch)
  - Startup block
  - Constants and value bindings
  - Main procedure entry point
- Integration test: `test_exrail_round_trip(source) -> verify -> emit`
- Unit tests per wave (co-located in each module):
  - EXRAIL IR construction and display
  - Lowering each MIR construct
  - Verifier catching each error type
  - Emission format correctness
- **Files:** `rail-core/tests/exrail_fixtures/` (new directory), codegen modules (inline tests)
- **Dependencies:** Waves 0-5 (everything must work)
- **Decision trace:** D-02

## Wave Dependencies

```
Wave 0 (Spec) ──→ Wave 1 (IR) ──→ Wave 2 (Lower) ──→ Wave 5 (Pipeline)
                   ├─────────────────→ Wave 3 (Verify) ─┘
                   └─────────────────→ Wave 4 (Emit) ──┘
                                              ↓
                                       Wave 6 (Tests)
```

## Files Touched (Summary)

| File | Action |
|------|--------|
| `docs/EXRAIL_SPEC.md` | **New** — EXRAIL language specification |
| `rail-core/src/lib.rs` | **Edit** — add `pub mod codegen;` |
| `rail-core/src/codegen/mod.rs` | **New** — module root, re-exports |
| `rail-core/src/codegen/exrail.rs` | **New** — EXRAIL IR types |
| `rail-core/src/codegen/lower.rs` | **New** — MIR-to-EXRAIL lowering |
| `rail-core/src/codegen/verify.rs` | **New** — EXRAIL type/structure verifier |
| `rail-core/src/codegen/emit.rs` | **New** — EXRAIL text emission |
| `rail-core/src/semantic/session.rs` | **Edit** — wire codegen into pipeline |
| `railc/src/main.rs` | **Edit** — display EXRAIL output |
| `rail-core/tests/exrail_fixtures/` | **New** — test data |
