# Research: Compilation Pipeline Stage Selection

**Date:** 2026-06-25
**Context:** Phase 13 — Session refactor, CLI, and `CompilationUnit` design.
**Question:** How do rustc and LLVM model compilation pipeline stage selection, and what should Rail do?

---

## 1. Rustc's Query System

### What it is

rustc uses a **demand-driven, lazy, memoized** query system. Every compilation task is a query function: `type_of(def_id)`, `optimized_mir(def_id)`, `borrow_check(def_id)`, etc.

### Key mechanics

- **Query functions** are trait methods on `TyCtxtAt`. Calling `tcx.optimized_mir(def_id)` triggers the query, which may recursively call other queries.
- **Providers** register implementations. The `Providers` and `ExternProviders` structs are populated during compiler initialization and filled by each compiler pass (e.g. `rustc_ty_utils` fills `type_of`, `rustc_mir_transform` fills `optimized_mir`).
- **Incremental caching**: Query results are cached per `DefPathHash`. On recompilation, dirty queries are re-executed, clean ones are reused. The dependency graph (`-Zincremental`) tracks which queries depend on which.
- **Steal mechanism**: Some MIR queries use `steal()` to move data out of one query result into another, avoiding clones — e.g. `optimized_mir` steals from `mir_drops_elaborated_and_const_checked`.

### MIR pipeline named queries

The MIR pipeline is implemented as a chain of named intermediate queries:

```
mir_built(def_id)               — initial MIR from HIR lowering
  → mir_const(def_id)           — const-propagation
  → mir_promoted(def_id)        — promote constant expressions
  → mir_drops_elaborated_and_const_checked(def_id)
  → optimized_mir(def_id)       — full optimization pipeline
```

Each query is a distinct entry point, individually cacheable and invocable. This allows internal pass ordering while keeping each step independently unit-testable.

### Why it's over-engineered for Rail

| Rustc feature | Why Rail doesn't need it |
|---|---|
| Incremental caching | Rail programs are small single-file compilations. Sub-second compile times even with a full rebuild. |
| Query DAG with recursive dependencies | Rail's pipeline is strictly linear — no phase revisits a prior phase. |
| Steal mechanism | Rustc needs this to avoid O(n²) clones on large MIR. Rail's IR is tiny. |
| Split providers across crates | Rail is a single crate (`rail-core`) with ~6 phases. |
| DefPath-based caching across sessions | Rail has no persistent compilation artifact database. |

**Takeaway:** rustc's query system solves problems Rail does not have (incremental rebuilds, large crate graphs, cross-crate inlining, lazy evaluation for expensive analyses). Adopting it would add significant complexity for zero benefit.

---

## 2. LLVM's New Pass Manager

### What it is

LLVM's NewPM (introduced in LLVM 14+, default since LLVM 17) provides `PassBuilder` — a factory that constructs pass managers with named default pipelines and extension points for tool injections.

### Key mechanics

- **`PassBuilder::buildPerModuleDefaultPipeline(OptimizationLevel)`** returns a pre-configured `ModulePassManager` that runs the standard LLVM optimization sequence for the given `-O` level.
- **Optimization levels** are an enum: `O0`, `O1`, `O2`, `Os`, `Oz`. Each level maps to a different named pipeline.
- **Extension points** allow injecting custom passes at specific points in the pipeline via callbacks:

  ```cpp
  PassBuilder PB;
  PB.registerPipelineStartEPCallback(...);
  PB.registerPeepholeEPCallback(...);
  PB.registerLateLoopOptimizationsEPCallback(...);
  ```

  These are registered before calling `PB.parsePassPipeline(...)` or `PB.buildPerModuleDefaultPipeline(...)`.

- **Textual pipeline parsing**: `--passes="function(instcombine,simplifycfg)"` allows debugging and prototyping. The pass pipeline string is parsed by `PassBuilder::parsePassPipeline`.

- **Pass managers** are typed by IR unit:
  - `ModulePassManager` — whole-module passes
  - `FunctionPassManager` — per-function passes
  - `LoopPassManager` — per-loop passes

### Concepts applicable to Rail

| LLVM concept | Rail analog |
|---|---|
| Named profiles per optimization level | Named subsets: `Stage::ALL`, `Stage::CHECK`, `Stage::EMIT_MIR` |
| Extension points for injection | Extension points between phases (hooks for diagnostics, instrumentation) |
| Pass manager hierarchy | Not needed — Rail has no function/loop pass distinction |

**Takeaway:** LLVM's approach of **named profiles** (optimization levels mapping to preset pipe sequences) is useful. The PassBuilder pattern of assembling a pipeline from named components and providing extension points is directly applicable. The hierarchy of pass managers (module/function/loop) is irrelevant for Rail.

---

## 3. Implications for Rail

### Common pattern across both systems

Neither rustc nor LLVM uses a simple bitflag for "which stages to run." Both use a more sophisticated model:

| System | Model | Complexity |
|---|---|---|
| rustc | Query DAG with memoization | High |
| LLVM NewPM | PassBuilder with named profiles + callbacks | Medium |
| Rail (proposed) | Bitflag enum | Low |

The common conceptual ground is **"run these stages in order, stop when requested."** Both systems support this implicitly (a query returns its result; the next query uses it; if you never call `codegen`, you effectively stopped earlier).

### Why a bitflag is the right choice for Rail

1. **Fixed pipeline, not a DAG.** Rail's 6 stages are strictly sequential:
   ```
   Lex → Parse → NameRes → TypeCheck → Monomorphize → Codegen
   ```
   There is no scenario where phase N needs data from phase N+2 without first passing through N+1. A linear sequence with a stop-bit is the natural model.

2. **CLI subcommands map directly to bitflags.**
   - `railc build` → run all stages
   - `railc check` → run through type checking, stop
   - `railc emit-mir` → run through monomorphization, dump IR
   - `railc emit-ast` → run through parsing, dump AST

   A bitflag `StageSet` with `Stage::ALL` = all bits set, `Stage::CHECK` = lex|parse|name_res|type_check, `Stage::EMIT_MIR` = up to monomorphization, is trivially testable and trivially correct.

3. **Pipeline validation is a single bitwise check.**
   ```rust
   fn stage_completed(&self, stage: Stage) -> bool {
       self.completed & stage as u8 != 0
   }
   ```
   No query DAG, no steal mechanism, no dependency tracking.

4. **No incremental compilation requirement.** Rail compilations are sub-second. There is no need for a persistent artifact database, dirty-set tracking, or fingerprinting.

### Recommendation

Use a simple bitflag-based `StageSet` for the `CompilationUnit` pipeline. The LLVM "named profile" concept is the closest analog — borrow the naming convention (`Stage::ALL`, `Stage::CHECK`) but keep the implementation as a flat bitmask.

Do not adopt:
- Rustc's query system (overkill, wrong model for linear pipeline)
- LLVM's pass manager hierarchy (noneed — Rail has one IR level, no function/loop distinction)
- Any incremental caching infrastructure (not required by use case)

Do borrow:
- LLVM's named profile concept (predefined stage sets map to CLI subcommands)
- Rustc's intermediate named queries as a naming convention for debug/dump purposes (each named stage can independently dump its output)
- The concept of extension points (hooks between stages for diagnostics, instrumentation)

---

## 4. Concrete Design Sketch

```rust
/// Individual pipeline stages.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Stage {
    Lex,
    Parse,
    NameResolution,
    TypeCheck,
    Monomorphize,
    Codegen,
}

/// A set of stages, stored as a bitflag.
#[derive(Debug, Clone, Copy)]
pub struct StageSet(u8);

impl StageSet {
    pub const ALL: StageSet = StageSet(0b0011_1111);
    pub const CHECK: StageSet = StageSet(0b0000_1111); // lex|parse|name_res|type_check
    pub const EMIT_MIR: StageSet = StageSet(0b0001_1111); // up to monomorphization

    pub fn contains(self, stage: Stage) -> bool {
        self.0 & (1 << stage as u8) != 0
    }
}
```

The `CompilationUnit` holds the source, arena, and maintains which stages have been completed. Before each stage, it checks `self.stages.contains(Stage::TypeCheck)` and either runs the stage or returns the intermediate result.

---

## Sources

- Rustc dev guide, "The MIR pipeline": https://rustc-dev-guide.rust-lang.org/mir/pipeline.html
- Rustc dev guide, "Query system": https://rustc-dev-guide.rust-lang.org/query.html
- LLVM NewPM design: https://llvm.org/docs/NewPassManager.html
- LLVM `PassBuilder` API: https://llvm.org/doxygen/classllvm_1_1PassBuilder.html
- Current `Session` implementation: `rail-core/src/semantic/session.rs` (hardcoded linear pipeline)
- Phase 13 spec: `.planning/phases/phase-13/FEATURE.md`
