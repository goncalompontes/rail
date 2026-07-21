# Rail Compiler Knowledge Base

This knowledge base documents the **Rail** compiler project — a DSL compiler that translates a high-level layout-automation language into DCC-EX CommandStation EXRAIL C++ headers for model railroad control.

## Project Identity

| Property | Value |
|---|---|
| Rust Crates | `loco-core` (compiler library), `loco-cli` (CLI binary) |
| Rust Channel | **Nightly** (see `rust-toolchain.toml`) |
| License | MIT OR Apache-2.0 |
| Status | Bachelor's thesis project, active development |
| Repository | `/home/pontes/rail` |

## Quick Navigation

- [[Architecture]] — High-level design and crate structure
- [[Pipeline]] — The 7-stage compiler pipeline
- [[AST]] — Arena-allocated syntax tree types
- [[Lexer]] — Logos-based tokenizer
- [[ParserCombinators]] — Chumsky parser combinators
- [[NameResolution]] — Env::build() 6-pass sub-pipeline
- [[TypeChecker]] — Bottom-up type inference
- [[HirBuilder]] — AST → HIR construction
- [[TypeSystem]] — Ty, DeviceDef, ProcDef, CompDef
- [[ValueSystem]] — Value and IntrinsicCall enums
- [[IdSystem]] — Id\<T\>, IdVec\<T\>, IdMap\<T\>
- [[Optimizer]] — Fixed-point optimization loop
- [[Optimizer/ConstantFolding]] — Constant propagation pass
- [[Optimizer/Specialization]] — Monomorphization pass
- [[Optimizer/Inlining]] — Stub (no-op, not yet implemented)
- [[Optimizer/DeadCodeElimination]] — Liveness-based DCE
- [[HardwareAllocation]] — VPIN assignment from config
- [[HardwareConfig]] — Board types, instances, pin kinds
- [[Codegen/EXRAIL]] — DCC-EX CommandStation macro target
- [[Codegen/EXRAILRuntime]] — How the output runs on hardware
- [[Codegen/Lowering]] — HIR → EXRAIL IR
- [[Codegen/Rendering]] — EXRAIL IR → C++ header
- [[CLI]] — loco-cli commands and project structure
- [[Testing]] — Unit, E2E, and CLI test strategy
- [[ErrorModel]] — Diagnostic, CompileError, LowerError
- [[KnownIssues]] — Dead code, bugs, gaps
- [[RailLanguage]] — The Rail DSL syntax and semantics
- [[BuildSystem]] — Cargo workspace and dependencies
- [[Technologies]] — Technology stack and justifications
- [[MemoryManagement]] — Arena allocation and ID pools
- [[DesignDecisions]] — Key design decisions with rationale
- [[RuntimeBehaviour]] — How compiled output runs on DCC-EX
- [[FutureWork]] — Planned features and known gaps
- [[Glossary]] — Project terminology
- [[RepositoryStructure]] — Full file tree
- [[CompilerSession]] — Session::compile() entry point
- [[StandardLibrary]] — Built-in device type definitions
