# Compiler Pipeline

The entire pipeline is orchestrated by `Session::compile()` in `loco-core/src/compile.rs:145`. Seven stages run sequentially; any stage's errors short-circuit and halt before the next stage begins.

## Pipeline Overview

```mermaid
flowchart LR
    subgraph Input["Input"]
        src["Source (.rail files)"]
        config["HardwareConfig (rail.toml)"]
    end

    subgraph Stage1["Stage 1"]
        env["Env::build() — Parser + Name Resolution"]
    end

    subgraph Stage2["Stage 2"]
        tc["TypeChecker::check() — Type Inference"]
    end

    subgraph Stage3["Stage 3"]
        hir["HirBuilder::build() — AST → HIR"]
    end

    subgraph Stage4["Stage 4"]
        alloc["Allocate::apply() — VPIN Assignment"]
    end

    subgraph Stage5["Stage 5"]
        opt["Optimizer::optimize() — Fixed-Point Loop"]
    end

    subgraph Stage6["Stage 6"]
        lower["lower_to_exrail() — HIR → EXRAIL IR"]
    end

    subgraph Stage7["Stage 7"]
        render["write_to_file() — EXRAIL IR → C++ Header"]
    end

    subgraph Output["Output"]
        h["myAutomation.h"]
        wr["wiring_report.txt"]
    end

    src --> env
    env -->|"Env&lt;'prog&gt;"| tc
    tc -->|"TcSnapshot"| hir
    config -.-> alloc
    hir -->|"HirProgram"| alloc
    alloc -->|HirProgram| opt
    opt -->|HirProgram| lower
    lower -->|"ExrailProgram"| render
    render --> h
    alloc -.->|"AllocationResult"| wr

    style env fill:#4a6fa5,color:#fff
    style tc fill:#4a6fa5,color:#fff
    style hir fill:#4a6fa5,color:#fff
    style alloc fill:#4a6fa5,color:#fff
    style opt fill:#4a6fa5,color:#fff
    style lower fill:#4a6fa5,color:#fff
    style render fill:#4a6fa5,color:#fff
```

## Stage 1: Parse + Name Resolution — `Env::build()`

**File:** `loco-core/src/semantic/env/mod.rs`

A 6-pass sub-pipeline:
1. **Walk** — Discover and parse all `.rail` files via chumsky combinators
2. **Register builtins** — Inject [[NameResolution#Built-in Device Types|DEVICE_TYPES]] into every module's type namespace
3. **Declare** — Register names (composites, procs, routes, automations, startup) without bodies
4. **Resolve imports** — Wire import declarations to target `ModuleId`s
5. **Define** — Resolve type annotations, store full definitions in [[DefStore]]
6. **Resolve** — [[Semantic/RibStack]]-based name resolution, maps `NodeId → BindId`

**Output:** `Env<'prog>` — module tree with resolved names
**Errors:** `Vec<Diagnostic>` (parse errors, duplicate names, unresolved imports)

## Stage 2: Type Checking — `TypeChecker::check()`

**File:** `loco-core/src/semantic/check/typechecker.rs`

Pure bottom-up [[TypeChecker|synthesis (inference)]] type checker. Walks every module's AST items.

**Output:** `TcSnapshot` — maps `NodeId → Ty` and `NodeId → ResolvedKind`
**Errors:** `Vec<CompileError>` — hard stop if non-empty

## Stage 3: HIR Construction — `HirBuilder::build()`

**File:** `loco-core/src/semantic/check/builder.rs`

Reads `TcSnapshot` + module tree, builds [[HirBuilder#HirProgram|HirProgram]] with typed expression pools. Translates device method calls to [[Semantic/IntrinsicCall]] variants.

**Output:** `HirProgram`
**Precondition:** Type checking must have zero errors

## Stage 4: Hardware Allocation — `allocate::apply()`

**File:** `loco-core/src/optimizer/passes/allocate.rs`

Walks `init_bodies`, finds `MakeComposite` nodes for `Ty::Device`, assigns VPINs from [[HardwareConfig]]. Replaces `Value::UnallocatedPin` sentinels with assigned constants.

**Output:** Mutates [[HirBuilder#HirProgram|HirProgram]] in place, returns `AllocationResult`

## Stage 5: Optimization — `Optimizer::optimize()`

**File:** `loco-core/src/optimizer/driver.rs`

Fixed-point loop (max 20 iterations): const_fold → specialize → inline (STUB) → dce, repeat until no change.

**Output:** Optimized [[HirBuilder#HirProgram|HirProgram]]
**Passes:** [[Optimizer/ConstantFolding]], [[Optimizer/Specialization]], [[Optimizer/Inlining]] (stub — see [[KnownIssues]]), [[Optimizer/DeadCodeElimination]]

**Note:** A second entry point `passes::run_all()` exists with an unbounded loop — never called from production code (dead).

## Stage 6: EXRAIL Lowering — `lower_to_exrail()`

**File:** `loco-core/src/codegen/lower/mod.rs`

Two sub-passes:
- **Pass 0:** Init bodies → `ExrailDefinition` (device definitions like `TURNOUT`, `SENSOR`)
- **Pass 1:** Proc bodies → `ExrailSequence`; startup → `SEQUENCE(0)`

**Output:** `ExrailProgram`
**Errors:** `Vec<LowerError>` — hard stop if non-empty

## Stage 7: C++ Rendering — `write_to_file()`

**File:** `loco-core/src/codegen/render/mod.rs`

Writes `myAutomation.h` with `#ifndef` guard, `#include "EXRAIL2.h"`, device definition macros, SEQUENCE/ROUTE/AUTOMATION blocks, event handler `ON*` blocks.

**Output:** Complete C++ header file

## Error Propagation

```rust
pub enum PipelineError {
    Diagnostics(Vec<Diagnostic>),      // Stage 1
    CompileErrors(Vec<CompileError>),  // Stage 2
    LowerErrors(Vec<LowerError>),      // Stage 6
}
```

Each variant short-circuits. The next stage only runs if the previous one produced zero errors. See [[ErrorModel]].
