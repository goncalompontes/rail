# Plan: Full Pipeline Integration

**Phase:** 23
**Date:** 2026-07-11
**Status:** planned
**Workflow:** standard (plan → execute → verify)

## Decision Trace

| Decision | Topic | Value |
|----------|-------|-------|
| D-01 | RecodeOutput type | Bundle: `Env`, `TcSnapshot`, `HirProgram` (post-opt), `AllocationResult`, `ExrailProgram` |
| D-02 | HardwareConfig | Required (non-optional) parameter to `compile()` |
| D-03 | RecodeError enum | 3 variants: `Diagnostics(Vec<Diagnostic>)`, `CompileErrors(Vec<CompileError>)`, `LowerErrors(Vec<LowerError>)` |
| D-04 | CLI | Separate `railc-recode` binary (not a `--recode` flag) |
| D-05 | Acceptance | Integration test compiling `.rail` through recode + existing e2e pass-through |

## Pipeline Stage Signatures (verified against source)

```
Stage 1: Env::build(source_dir: &Path, arena: &'prog Bump) -> Result<Env, Diagnostics>
Stage 2: TypeChecker::new(&mut env).check() -> (Vec<CompileError>, Option<TcSnapshot>)
Stage 3: HirBuilder::new(&store, &modules, &nodes, &resolved, root_id).build() -> HirProgram
Stage 4: Optimizer::new(program).optimize().into_program() -> HirProgram
Stage 5: allocate(config: &HardwareConfig) -> AllocationResult
Stage 6: program.lower_to_exrail(&allocation) -> Result<ExrailProgram, Vec<LowerError>>
Stage 7: exrail.write_to_file(path) -> io::Result<()>
         exrail.write(&mut impl Write) -> io::Result<()>
```


## Wave Structure

```
Wave 1: recode/compile.rs — core types + RecodeSession orchestrator
        (THIS IS THE SCOPE — session wiring only)
```

**NOT in scope for this phase:**
- CLI binary (railc-recode) — deferred to separate phase
- Integration tests — deferred to separate phase

## Implementation Tasks (Wave 1)

### Task 1.1: Define RecodeOutput
- **File:** `rail-core/src/recode/compile.rs` (NEW)
- **Traces to:** D-01
- Bundle struct with: `env`, `tc_snapshot: TcSnapshot`, `hir: HirProgram`, `allocation: AllocationResult`, `exrail: ExrailProgram`

### Task 1.2: Define RecodeError
- **File:** `rail-core/src/recode/compile.rs` (NEW)  
- **Traces to:** D-03
- Enum with 3 variants: `Diagnostics(Vec<Diagnostic>)`, `CompileErrors(Vec<CompileError>)`, `LowerErrors(Vec<LowerError>)`
- `Display` + `From` impls for each variant

### Task 1.3: Define RecodeSession
- **File:** `rail-core/src/recode/compile.rs` (NEW)
- `pub struct RecodeSession;` (stateless, like old `Session`)
- `impl RecodeSession { pub fn new() -> Self }`

### Task 1.4: Implement RecodeSession::compile()
- **File:** `rail-core/src/recode/compile.rs` (NEW)
- **Traces to:** D-01, D-02, D-03
- Signature: `pub fn compile<'prog>(&mut self, source_dir: &Path, hw_config: &HardwareConfig, arena: &'prog Bump) -> Result<RecodeOutput<'prog>, RecodeError>`
- Pipeline steps in order:
  1. `Env::build(source_dir, arena)` → map Err to `RecodeError::Diagnostics`
  2. `TypeChecker::new(&mut env).check()` → map errors to `RecodeError::CompileErrors`
  3. Extract `TcSnapshot` (unwrap or handle None)
  4. `HirBuilder::new(...).build()` → `HirProgram`
  5. `Optimizer::new(program).optimize()` then `.into_program()`
  6. Run HW allocation: `passes::allocate::apply(&mut program, hw_config)` → `AllocationResult`
  7. `program.lower_to_exrail(&allocation)` → map errors to `RecodeError::LowerErrors`
  8. Return `RecodeOutput { env, tc_snapshot, hir, allocation, exrail }`

### Task 1.5: Register the module
- **File:** `rail-core/src/recode/mod.rs` (MODIFY)
- Add `pub mod compile;`

### Task 1.6: Verify compilation
- Run `cargo build -p rail-core` to confirm it compiles
- Run `cargo test -p rail-core` to confirm no regressions

## File Dependencies

```
recode/compile.rs  ────── depends on ─────►  Env, TypeChecker, HirBuilder,
                                              Optimizer, HardwareConfig,
                                              AllocationResult, HirProgram,
                                              ExrailProgram, LowerError,
                                              CompileError, Diagnostic
                                              (all exist, no new deps needed)
```

## Estimated Effort

| Task | Lines | Est. Time |
|------|-------|-----------|
| 1.1 RecodeOutput | ~20 | 5 min |
| 1.2 RecodeError | ~40 | 10 min |
| 1.3 RecodeSession struct | ~5 | 1 min |
| 1.4 compile() implementation | ~80 | 20 min |
| 1.5 Module registration | ~1 | <1 min |
| 1.6 Verify compilation | — | 5 min |
| **Total** | **~146** | **~45 min** |
