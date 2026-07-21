# Architecture

Rail is a **straight-line, non-incremental compiler** from the Rail DSL to EXRAIL C++ headers. There is no query system, caching, or incremental recompilation — each stage feeds the next via simple function calls, orchestrated by [[Pipeline#Session::compile|Session::compile()]].

## Crate Structure

```mermaid
flowchart TB
    subgraph workspace["rail/ Cargo Workspace"]
        direction LR
        loco_core["loco-core<br/>(compiler library)"]
        loco_cli["loco-cli<br/>(CLI binary)"]
    end

    subgraph core_internals["loco-core internals"]
        direction TB
        parser["parser/ — Lexer, AST, combinators"]
        semantic["semantic/ — Name resolution, type check, HIR"]
        optimizer["optimizer/ — Fixed-point optimization loop"]
        codegen["codegen/ — HW config, lowering, render"]
        core["core/ — Id, IdVec, IdMap"]
        shared["shared/ — Diagnostics, interning"]
        compile["compile.rs — Pipeline orchestration"]
        error["error.rs — Error types"]
        stdlib["stdlib.rs — Embedded stdlib source (DEAD CODE)"]
    end

    subgraph cli_internals["loco-cli internals"]
        main["main.rs"]
        commands["commands/ — init, check, build, config"]
    end

    subgraph tests["Tests"]
        e2e["e2e/ — Compilation tests"]
        regression["regression/"]
        snapshots["snapshots/"]
        cli_tests["cli_tests.rs"]
    end

    loco_core --> parser
    loco_core --> semantic
    loco_core --> optimizer
    loco_core --> codegen
    loco_core --> core
    loco_core --> shared
    loco_core --> compile
    loco_core --> error
    loco_core --> stdlib
    loco_core --> tests
    loco_cli --> loco_core
    loco_cli --> main
    loco_cli --> commands
    loco_cli --> cli_tests

    parser --> semantic
    semantic --> optimizer
    optimizer --> codegen
    parser --> core
    semantic --> core
    optimizer --> core
    codegen --> core
    parser --> shared
    semantic --> shared
    optimizer --> shared
    codegen --> shared

    style compile fill:#e67e22,color:#fff
    style stdlib fill:#e74c3c,color:#fff,stroke-dasharray: 5 5
```

## Memory Model

```mermaid
flowchart TB
    subgraph Arena["Arena (bumpalo::Bump)"]
        ast["AST nodes — &amp;'bump T<br/>Immutable after parsing"]
    end

    subgraph IdPools["Typed ID Pools"]
        defstore["DefStore — IdVec per kind<br/>(proc + comp + bind)"]
        h_pools["HirBlock.exprs — IdVec per block<br/>Pool-scoped Id&lt;HirExpr&gt;"]
        modules["Env.modules — IdVec for module tree"]
    end

    subgraph SideTables["Side Tables"]
        tcsnap["TcSnapshot — NodeId → Ty<br/>and NodeId → ResolvedKind"]
    end

    subgraph TwoPhase["Two-Phase Construction"]
        alloc["allocate(): reserve slot"]
        assign["assign(): fill data"]
    end

    Arena -->|"all AST nodes"| tcsnap
    IdPools --> TwoPhase
    Arena -.->|"borrowed references"| ast
```

## Key Design Decisions

| Decision | Rationale |
|---|---|
| Per-block expression pools | Each `HirBlock` owns an `IdVec<HirExpr>`. `Id<HirExpr>` is only valid within its block. `for_children_mut` lacks a `Block` arm — 3 of 4 callers compensate manually. |
| HW allocation before optimization | VPIN assignment happens *before* [[Optimizer|optimization]], not during codegen. [[Optimizer/ConstantFolding]] and [[Optimizer/DeadCodeElimination]] run on the allocated HIR. |
| Error-per-stage | Each pipeline stage produces its own error type. Later stages assume earlier ones succeeded via `.expect()`. |
| [[Codegen/EXRAIL]] is not a runtime | EXRAIL is a C preprocessor macro language compiled into bytecode arrays embedded in Arduino firmware. Rail abstracts over this with a typed, modular DSL. |
| [[Optimizer/Inlining]] is a stub | Inlining is wired into the optimizer loop but does nothing. Device-typed proc parameters silently resolve to default device ID 1 as a result. |

## Dependencies

`loco-core` key dependencies: `logos` (lexer), `chumsky` (parser combinators), `bumpalo` (arena), `lasso` (string interning), `ariadne` (error diagnostics), `serde`/`toml` (hardware config).

`loco-cli` key dependencies: `clap` (argument parsing), `dialoguer` (interactive prompts), `toml_edit` (TOML editing).
