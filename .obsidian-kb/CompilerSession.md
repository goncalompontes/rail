# Compilation Session

**File:** `loco-core/src/compile.rs`

The `Session` struct is the stateless entry point for the compiler pipeline.

```mermaid
sequenceDiagram
    participant S as Session
    participant Env as Env::build
    participant TC as TypeChecker
    participant HB as HirBuilder
    participant Alloc as allocate::apply
    participant Opt as Optimizer
    participant Low as lower_to_exrail
    participant Rend as write_to_file

    S->>S: load_hardware_config()
    S->>Env: Env::build(arena, config)
    alt errors
        Env-->>S: Err(Diagnostics)
    else
        Env-->>S: Ok(Env)
        S->>TC: TypeChecker::check(&amp;env)
        alt errors
            TC-->>S: Err(CompileErrors)
        else
            TC-->>S: Ok(TcSnapshot)
            S->>HB: HirBuilder::build(env, snapshot)
            HB-->>S: HirProgram
            S->>Alloc: allocate::apply(program, hw_config)
            Alloc-->>S: AllocationResult
            S->>Opt: Optimizer::optimize(&amp;mut program)
            loop max 20 iterations
                Opt->>Opt: const_fold → specialize → inline → dce
            end
            S->>Low: lower_to_exrail(program)
            alt errors
                Low-->>S: Err(LowerErrors)
            else
                Low-->>S: Ok(ExrailProgram)
                S->>Rend: write_to_file(exrail, output_dir)
                Rend-->>S: files written
                S-->>S: Ok(())
            end
        end
    end
```

## Session

```rust
pub struct Session;

impl Session {
    pub fn new() -> Self { Session }
    pub fn compile<'prog>(
        &self,
        source_dir: &Path,
        hw_config: &HardwareConfig,
        arena: &'prog Bump,
    ) -> Result<CompileOutput<'prog>, PipelineError>
}
```

The `Session` is stateless — created fresh per compilation. `compile()` wires all seven pipeline stages together (see [[Pipeline]]).

## CompileOutput

```rust
pub struct CompileOutput<'prog> {
    pub env: Env<'prog>,                    // Resolved module environment
    pub tc_snapshot: TcSnapshot,             // Type checker results
    pub hir: HirProgram,                     // Optimized HIR
    pub allocation: AllocationResult,        // VPIN assignments
    pub exrail: ExrailProgram,              // EXRAIL IR
}
```

All intermediate results are exposed for debugging and tooling:

- `env` — the full module tree after [[NameResolution]]
- `tc_snapshot` — per-node type annotations after [[TypeChecker|type checking]]
- `hir` — the program after [[HardwareAllocation]] and [[Optimizer]]
- `allocation` — which boards/pins each device uses
- `exrail` — the final [[EXRAIL]] program ready for rendering

## Pipeline Wiring

```rust
// Stage 1: Parse + name resolution
let mut env = Env::build(source_dir, arena)?;

// Stage 2: Type checking
let (compile_errors, tc_snapshot) = {
    let type_checker = TypeChecker::new(&mut env);
    type_checker.check()
};

// Stage 3: HIR construction
let hir = HirBuilder::new(...).build();

// Stage 4: HW allocation
let allocation = allocate::apply(&mut hir, hw_config);

// Stage 5: Optimization
let hir = Optimizer::new(hir).optimize().into_program();

// Stage 6: EXRAIL lowering
let exrail = hir.lower_to_exrail(&allocation)?;

Ok(CompileOutput { env, tc_snapshot, hir, allocation, exrail })
```

## Compilation Example

```rust
let arena = Bump::new();
let session = Session::new();
match session.compile(source_dir, &hw_config, &arena) {
    Ok(output) => {
        let cpp = render::write_to_string(&output.exrail)?;
        fs::write("myAutomation.h", cpp)?;
    }
    Err(PipelineError::Diagnostics(diags)) => {
        // Render diagnostics via ariadne
    }
    Err(PipelineError::CompileErrors(errors)) => {
        // Handle type errors
    }
    Err(PipelineError::LowerErrors(errors)) => {
        // Handle lowering errors
    }
}
```
