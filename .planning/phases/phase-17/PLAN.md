# Plan: MIR→EXRAIL Lowering

**Phase:** 17
**Created:** 2026-07-03
**Status:** confirmed
**Workflow:** standard

## Decision Trace

| D-ID | Topic | Plan Coverage |
|------|-------|---------------|
| D-01 | Intrinsic-based opcode mapping | Waves 1 + 2: ExrailIntrinsic enum + per-variant lowering |
| D-02 | Structured-only CFG flattening | Wave 3: Branch→Inst::If, Jump→fall-through, Return→Inst::Return |
| D-03 | Intrinsic-driven definition extraction | Wave 3: Define intrinsics collected into ExrailProgram.definitions |
| D-04 | Co-located inline unit tests | Wave 5: #[cfg(test)] blocks with make_cfg()-style helpers |
| D-05 | Acceptance criteria (A-H) | All 8 criteria covered across all 5 waves |

## Execution Strategy

- Bottom-up: intrinsic enum → lowering pass → pipeline integration → tests
- Wave 1 and 2 are tightly coupled (enum definition + methods are in the same file)
- Wave 3 is the largest — the actual lowering pass that bridges MIR and EXRAIL IR
- Each wave produces compilable code (partial but builds)

## Waves

### Wave 1: ExrailIntrinsic Enum + MIR Op Wiring

**Trace:** D-01 (intrinsic enum), D-03 (Define intrinsics), D-05-A (enum coverage)
**Files created:** `rail-core/src/optimizer/intrinsic.rs`
**Files modified:** `rail-core/src/optimizer/types.rs`, `rail-core/src/optimizer/mod.rs`, `rail-core/src/optimizer/mir.rs`, `rail-core/src/optimizer/passes/*.rs`

1. **Create `optimizer/intrinsic.rs`** — define the `ExrailIntrinsic` enum:
   ```rust
   #[derive(Debug, Clone, PartialEq)]
   pub enum ExrailIntrinsic {
       // Layout definitions (compile-time declarations)
       Define(ExrailDefinition),
       
       // Turnout operations
       Throw(Operand),
       Close(Operand),
       Toggle(Operand),
       
       // Loco operations
       Fwd(Operand),
       Rev(Operand),
       Speed(Operand, Operand),
       
       // Signal operations
       Red(Operand),
       Green(Operand),
       Amber(Operand),
       
       // Output operations
       Set(Operand),
       Reset(Operand),
       
       // Timing
       Delay(Operand),
   }
   
   #[derive(Debug, Clone, PartialEq)]
   pub enum Operand {
       Const(i64),
   }
   
   #[derive(Debug, Clone, PartialEq)]
   pub enum ExrailDefinition {
       Turnout { id: u32, pin: u16 },
       ServoTurnout { id: u32, pin: u16 },
       PinTurnout { id: u32, pin: u16 },
       Signal { id: u32, kind: SignalKind, pin: u16 },
       Route { id: u32, pin: u16 },
       Roster { id: u32, address: u16 },
   }
   ```

2. **Wire into `Op` enum** — add `IntrinsicCall` variant:
   ```rust
   pub enum Op<'tcx> {
       // ... existing variants ...
       IntrinsicCall {
           intrinsic: ExrailIntrinsic,
           args: Vec<Value<'tcx>>,
       },
   }
   ```

3. **Wire into `optimizer/mod.rs`** — add `pub mod intrinsic;`

4. **Update exhaustiveness** — add `IntrinsicCall` arm to every `match` on `Op`:
   - `optimizer/mir.rs`: MirLower, result_type, LowerError
   - `optimizer/passes/mod.rs`: optimization passes
   - `optimizer/passes/cfg.rs`, `fold.rs`, `dce.rs`, `ip.rs`

5. **Emit intrinsics from MIR builder** — update MirLower in `optimizer/mir.rs`:
   - When lowering a Call where callee name matches a known EXRAIL built-in, emit `Op::IntrinsicCall`
   - Use name-based matching as a bridge (proper upstream annotation is future work)
   - Extract constant args from `Value::Const(Literal::Int(n))`

**Verify:** `cargo check -p rail-core` compiles. All existing tests still pass.

---

### Wave 2: Per-Intrinsic Lowering Methods

**Trace:** D-01 (per-intrinsic lowering), D-05-B (lower methods)
**Files modified:** `rail-core/src/optimizer/intrinsic.rs`

Add the lowering method to `ExrailIntrinsic`:

```rust
impl ExrailIntrinsic {
    pub fn lower(&self) -> Vec<Inst> {
        match self {
            ExrailIntrinsic::Throw(op) => {
                vec![Inst::Throw(TurnoutId::from(op.as_u32()))]
            }
            ExrailIntrinsic::Close(op) => {
                vec![Inst::Close(TurnoutId::from(op.as_u32()))]
            }
            ExrailIntrinsic::Fwd(op) => {
                vec![Inst::Fwd(LocoId::from(op.as_u32()))]
            }
            ExrailIntrinsic::Speed(loco, speed) => {
                vec![Inst::Speed(LocoId::from(loco.as_u32()), SpeedValue::from(speed.as_u8()))]
            }
            ExrailIntrinsic::Red(op) => {
                vec![Inst::Red(SignalId::from(op.as_u32()))]
            }
            ExrailIntrinsic::Green(op) => {
                vec![Inst::Green(SignalId::from(op.as_u32()))]
            }
            ExrailIntrinsic::Amber(op) => {
                vec![Inst::Amber(SignalId::from(op.as_u32()))]
            }
            ExrailIntrinsic::Set(op) => {
                vec![Inst::Set(VPin::from(op.as_u16()))]
            }
            ExrailIntrinsic::Reset(op) => {
                vec![Inst::Reset(VPin::from(op.as_u16()))]
            }
            ExrailIntrinsic::Delay(op) => {
                vec![Inst::Delay(op.as_u32())]
            }
            ExrailIntrinsic::Toggle(op) => {
                vec![Inst::ToggleTurnout(TurnoutId::from(op.as_u32()))]
            }
            // Definitions — collected separately by lowering pass
            ExrailIntrinsic::Define(_) => vec![],
        }
    }
}
```

**Verify:** `cargo check -p rail-core` compiles.

---

### Wave 3: MirToExrail Lowering Pass

**Trace:** D-02 (CFG flattening), D-03 (definition extraction), D-05-C, D-05-D, D-05-E
**Files created:** `rail-core/src/codegen/exrail/lower.rs`
**Files modified:** `rail-core/src/codegen/exrail/mod.rs`

Implement the core lowering pass:

1. **`MirToExrail` struct**:
   ```rust
   pub struct MirToExrail {
       next_seq_id: u32,
       definitions: Vec<Definition>,
       sequences: Vec<Sequence>,
   }
   ```

2. **`lower_program(&mut self, mir: &MirProgram) -> ExrailProgram`** — main entry point:
   - Phase 1: Walk ALL procs + startup. Collect `Define` intrinsics into definitions.
   - Phase 2: For each MIR proc (with Define instrinsics removed), flatten CFG → Sequence.
   - Phase 3: If `mir.startup` exists, flatten → startup sequence (mapped to `AUTOSTART` or named sequence).
   - Phase 4: Return `ExrailProgram { definitions, sequences, event_handlers: vec![] }`.

3. **CFG flattening**:
   - `flatten_block(block_id, cfg) -> Vec<Inst>`:
     - Lower instructions: `IntrinsicCall { intrinsic, .. }` → call `intrinsic.lower()`
     - Skip non-intrinsic ops (Copy, Binary, etc. — compile-time computations)
     - `Terminator::Return(_)` → `Inst::Return`
     - `Terminator::Jump(target)` → inline target block (fall-through)
     - `Terminator::Branch { cond, then, else }` → `Inst::If { cond, then_body, else_body }`
   - IfCondition extraction: trace TempId back to find the condition source

4. **`lower_program` public API**:
   ```rust
   pub fn lower_program(mir: &MirProgram) -> ExrailProgram;
   ```

**Verify:** `cargo check -p rail-core` compiles.

---

### Wave 4: Full Pipeline Integration

**Trace:** D-05-F (full pipeline integration)
**Files modified:** `rail-core/src/semantic/session.rs`, `rail-core/src/codegen/exrail/mod.rs`

1. **Wire into session.rs** — add codegen step:
   ```rust
   pub fn compile_to_exrail(&mut self, source_dir: &Path, arena: &Bump)
       -> Result<ExrailProgram, CompileError>
   ```

2. **Create smoke test fixture** — `tests/exrail_smoke/main.rail`:
   - A minimal Rail program with turnout + throw + startup

3. **End-to-end smoke test**:
   - Compile `.rail` → ExrailProgram → render → verify → all clean

**Verify:** The full end-to-end test passes.

---

### Wave 5: Tests + Clippy

**Trace:** D-04 (testing strategy), D-05-G (unit tests), D-05-H (clippy)
**Files created:** Test sections in `optimizer/intrinsic.rs`, `codegen/exrail/lower.rs`

1. **Intrinsic lowering tests**:
   - `test_intrinsic_throw`, `test_intrinsic_speed`, `test_intrinsic_define_turnout`

2. **CFG flattening tests**:
   - `test_flatten_single_block`, `test_flatten_if_else`, `test_flatten_nested_if`

3. **Definition extraction tests**:
   - `test_extract_turnout_def`, `test_extract_signal_def`, `test_extract_multiple_defs`

4. **Full pipeline smoke test** (from Wave 4)

5. **Clippy:** `cargo clippy -p rail-core --all-targets -- -D warnings` clean

**Verify:** `cargo test -p rail-core` passes. `cargo clippy -p rail-core --all-targets -- -D warnings` clean.

---

## Wave Dependency Graph

```
Wave 1 (intrinsic enum + Op wiring) → Wave 2 (per-intrinsic lowering methods)
                                           ↓
Wave 3 (MirToExrail lowering pass) ←──────┘
      ↓
Wave 4 (pipeline integration) → Wave 5 (tests + clippy)
```

## Verification Gates

1. `cargo check -p rail-core` compiles after each wave
2. `cargo test -p rail-core` passes all tests (Wave 5)
3. `cargo clippy -p rail-core --all-targets -- -D warnings` clean (Wave 5)
4. Full pipeline end-to-end test passes (Wave 4-5)

## Constraints

- No new external dependencies
- CFG flattening assumes structured control flow (no irreducible CFGs)
- Intrinsic emission from MIR builder uses name-based bridge initially
- MIR optimizer passes handle `IntrinsicCall` as a no-op (intrinsics consumed by codegen)

## Acceptance Checklist (from D-05)

- [ ] (A) ExrailIntrinsic enum defined with variants for all EXRAIL commands
- [ ] (B) Each intrinsic variant implements its own `lower()` method
- [ ] (C) CFG flattening: Branch → Inst::If with block-structured bodies
- [ ] (D) Definition extraction: ExrailProgram.definitions populated from Define intrinsics
- [ ] (E) Startup block: MIR startup CFG → EXRAIL startup sequence
- [ ] (F) Full pipeline integration: Rail source → compile → valid EXRAIL IR → render → verify
- [ ] (G) Co-located unit tests for every lowering component
- [ ] (H) cargo test passes, cargo clippy -- -D warnings passes
