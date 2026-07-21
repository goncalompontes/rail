# Design Decisions

This document captures every significant design decision made during the Rail compiler's development, with rationale.

```mermaid
flowchart TB
    subgraph parser_choices["Parser"]
        D14["D-14: Chumsky combinators over lalrpop/pest"]:::decision
        D14_r["Error recovery, composability"]:::rationale
        D14 --> D14_r
    end

    subgraph memory_choices["Memory"]
        D09["D-09: Per-block expression pools"]:::decision
        D09_r["Pool-scoped IDs prevent cross-block aliasing"]:::rationale
        D09_g["Gap: for_children_mut lacks Block arm"]:::gap
        D09 --> D09_r
        D09 -.-> D09_g
    end

    subgraph pipeline_choices["Pipeline"]
        D01["D-01: HW allocation before optimization"]:::decision
        D01_r["VPINs available to const fold + DCE"]:::rationale
        D01 --> D01_r
        D02["D-02: Error-per-stage short-circuit"]:::decision
        D02_r["Simpler error model, no cross-stage recovery"]:::rationale
        D02 --> D02_r
    end

    subgraph type_choices["Type System"]
        D03["D-03: Synthesis-only (no HM)"]:::decision
        D03_r["Sufficient for DSL, no unification needed"]:::rationale
        D15["D-15: No generics"]:::decision
        D15_r["Not needed for model railroad DSL"]:::rationale
        D03 --> D03_r
        D15 --> D15_r
    end

    subgraph codegen_choices["Code Generation"]
        D16["D-16: Loco as device type (not ambient)"]:::decision
        D16_r["Simpler initial impl, known rendering bugs"]:::rationale
        D16_p["Proposed: LOCO_CONTEXT implicit scoping"]:::proposed
        D16 --> D16_r
        D16 -.-> D16_p
    end

    subgraph gaps["Known Gaps"]
        D17["D-17: State namespace (aspirational)"]:::gap
        D18["D-18: Selected imports not enforced for types"]:::gap
    end

    classDef decision fill:#4a6fa5,color:#fff
    classDef rationale fill:#2c3e50,color:#ccc
    classDef gap fill:#e74c3c,color:#fff
    classDef proposed fill:#e67e22,color:#fff
```

## D-01: Eager Evaluation

**Decision:** Rail evaluates eagerly by default.

**Rationale:** Correct default for an imperative language with mutation and effects (cf. Koka, Flix precedent). Lazy annotations can be added later for deferred evaluation cases.

**Status:** Implemented.

## D-02: Three Namespaces

**Decision:** Separate type, value, and state namespaces ([[RibStack]]).

**Rationale:** Matches rustc's approach. Prevents ambiguity between proc names, variable names, and actor state names. Eliminates need for namespace-qualified references at use sites.

**Status:** Implemented in [[NameResolution]].

## D-03: Arena Allocation for AST

**Decision:** All AST nodes are bump-allocated via `bumpalo`.

**Rationale:** Eliminates individual deallocation overhead, ensures cache-friendly allocation order, simplifies lifetimes (`'prog`). See [[MemoryManagement]].

**Status:** Implemented.

## D-04: RibStack Name Resolution

**Decision:** Rustc-style rib stacks for scope management.

**Rationale:** Provides automatic shadowing, clear scoping rules, simple innermost-to-outermost lookup. Three stacks handle three namespaces independently.

**Status:** Implemented in `semantic/check/rib.rs` (see [[Semantic/RibStack]]).

## D-05: Spans on All Nodes

**Decision:** Every AST node, HIR node, and error type carries its source span.

**Rationale:** Enables precise error messages with source-location underlines at every compiler stage. Essential for developer experience.

**Status:** Implemented pervasively.

## D-06: Multi-Error Pipeline

**Decision:** Collect all errors from each stage rather than aborting on first error.

**Rationale:** Users see all problems in a single pass, reducing edit-compile cycles. Each stage runs to completion before errors are reported.

**Status:** Implemented via [[ErrorModel#PipelineError|PipelineError]].

## D-07: Stage-Specific Error Types

**Decision:** Three distinct error types for three pipeline segments (Diagnostic, CompileError, LowerError).

**Rationale:** Each stage has different error semantics. Parsing produces spans + messages, type checking produces typed mismatches, lowering produces EXRAIL-specific errors. Keeping them separate avoids a monolithic error enum.

**Status:** Implemented (see [[ErrorModel]]).

## D-08: HW Allocation Before Optimization

**Decision:** VPIN assignment happens before optimization passes, not during codegen.

**Rationale:** [[ConstantFolding]] and [[DeadCodeElimination]] can eliminate dead device bindings before lowering. The optimizer sees concrete VPIN values, enabling better constant propagation.

**Status:** Implemented in [[Pipeline]] Stage 4.

## D-09: Per-Block Expression Pools

**Decision:** Each `HirBlock` owns its own `IdVec<HirExpr>` pool.

**Rationale:** Pool-scoped IDs simplify memory management and enable local reasoning. `Id<HirExpr>` is only valid within its block — cross-block references are impossible by construction.

**Trade-off:** Traversal helpers (`for_children`) need special handling. Known gap: `for_children_mut` lacks a `Block` arm (3 of 4 callers compensate manually; `allocate.rs`'s `walk_init_body` does not, causing silent missed visits for nested device `MakeComposite` nodes). See [[Optimizer/DeadCodeElimination#for_children_mut Gap]].

**Status:** Implemented in [[HirBuilder]].

## D-10: Method Calls Deferred to Type Checker

**Decision:** Method calls (`receiver.method(args)`) are NOT resolved during name resolution.

**Rationale:** Method resolution requires the receiver's type, which is only known after type inference. Name resolution operates on structure, not types.

**Status:** Implemented. [[ParserCombinators]] builds the call tree; [[TypeChecker]] resolves method dispatch.

## D-11: Two-Phase ID Construction

**Decision:** Use `allocate()` / `assign()` two-phase pattern for semantic stores.

**Rationale:** Enables forward references during [[NameResolution]] (declare IDs in Pass 3, fill definitions in Pass 5). Debug-mode double-assign guards catch bugs.

**Status:** Implemented in [[IdSystem]].

## D-12: Fixed-Point Optimization Loop

**Decision:** Run optimization passes in a fixed-point loop (max 20 iterations).

**Rationale:** Passes interact — constant folding enables more specialization, which enables more DCE. Fixed-point loop ensures convergence. 20-iteration cap prevents infinite loops.

**Status:** Implemented in [[Optimizer]].

## D-13: Token-Based Lexer (logos) over Hand-Written

**Decision:** Use `logos` derive-macro for the lexer.

**Rationale:** Compile-time generation is faster and less error-prone than hand-written lexers. Regex-based token patterns are declarative and self-documenting.

**Status:** Implemented (see [[Lexer]]).

## D-14: Combinator Parser (chumsky) over Parser Generator

**Decision:** Use chumsky combinators rather than lalrpop/pest.

**Rationale:** Combinators map 1:1 to grammar productions, support error recovery (chumsky `either`), and compose naturally. No code generation step required.

**Status:** Implemented (see [[ParserCombinators]]).

## D-15: No Generics / Trait System

**Decision:** Rail has no generics, traits, or higher-kinded types.

**Rationale:** Not needed for the domain (model railroad layout automation). Simpler type system means simpler implementation, faster compilation, fewer error messages.

**Status:** By design. [[TypeSystem]] remains minimal.

## D-16: Loco as Device Type (Current) vs. Ambient Context (Proposed)

**Decision (current):** Loco is a device type with methods (`forward`, `reverse`, `stop`).

**Proposed redesign:** Loco as ambient context flowing through lexical scopes (see `share/docs/LOCO_CONTEXT.md`). This would enable implicit loco addressing (`FWD(speed)` vs `LOCO(addr).FWD(speed)`).

**Status:** Current implementation has known bugs: loco commands render `LOCO(id).FWD()` which is not valid EXRAIL. Also, the implicit loco injected into every proc body is typed `Ty::Unit` (never `Ty::Loco`), so the synthetic binding has no real device type.

## D-17: State Namespace (Aspirational)

**Decision:** Rail maintains three namespaces: type, value, and state.

**Rationale:** Docs and code comments describe a third "state" namespace for actor state names, modelled after rustc.

**Status:** **Not implemented.** `Resolve::resolve` never visits `CompositeItem::Actor`, so no state rib stack exists. The doc comment on `ActorState` describing a state namespace is aspirational — state names are never resolved. See [[KnownIssues]].

## D-18: `ImportKind::Selected` Not Enforced for Type Imports

**Decision (current):** Selected imports (`import foo::{A, B}`) are enforced for proc names but not for type names.

**Rationale:** `lookup_type_path` treats `Selected` and `Wildcard` identically, so type names leak through selective imports. This is either a bug or an undocumented asymmetry. See [[KnownIssues]].
