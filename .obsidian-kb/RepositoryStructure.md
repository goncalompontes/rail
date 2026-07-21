# Repository Structure

## Workspace Layout

```mermaid
flowchart TB
    subgraph root["rail/ Workspace Root"]
        cargo["Cargo.toml<br/>loco-core + loco-cli"]
        toolchain["rust-toolchain.toml<br/>(nightly)"]
        gh[".github/workflows/ci.yml"]
    end

    subgraph compiler["loco-core/"]
        lib["lib.rs"]
        compile["compile.rs"]
        error["error.rs"]
        stdlib["stdlib.rs (DEAD)"]
        core["core/ — Id, IdVec, IdMap"]
        shared["shared/ — Diagnostic, interner, span"]
        parser["parser/ — lexer, AST, combinators"]
        semantic["semantic/ — IR, env, type check, HIR"]
        opt["optimizer/ — driver + passes/*"]
        cg["codegen/ — HW config, lower, render"]
    end

    subgraph tests["loco-core/tests/"]
        e2e["e2e/"]
        reg["regression/"]
        snap["snapshots/"]
    end

    subgraph cli["loco-cli/"]
        main["main.rs"]
        cmds["commands/ — init, check, build, config"]
        ct["tests/cli_tests.rs"]
    end

    subgraph docs["share/docs/"]
        syn["RAIL_SYNTAX.md"]
        lang["RAIL_LANGUAGE.md"]
        review["COMPILER_REVIEW.md"]
        gap["GAP_REGISTER.md"]
        loco["LOCO_CONTEXT.md"]
        guide["USER_GUIDE.md"]
        state["STATE.md"]
        exrail["exrail/ — SPEC, RUNTIME, QUIRKS"]
    end

    subgraph vault[".obsidian-kb/"]
        idx["_index.md — entry point"]
        arch["Architecture.md"]
        pipe["Pipeline.md"]
        issues["KnownIssues.md"]
        future["FutureWork.md"]
        sem["Semantic/"]
        opt2["Optimizer/"]
        codegen["Codegen/"]
        parser2["Parser/"]
    end

    root --> cargo
    root --> compiler --> tests
    root --> cli
    root --> docs
    root --> vault
    cargo --> compiler
    cargo --> cli
```
rail/
├── Cargo.toml                 # Workspace manifest
├── Cargo.lock                 # Dependency lockfile
├── rust-toolchain.toml        # Nightly channel + rustfmt + clippy
├── clippy.toml                # Shared clippy config
├── README.md                  # Project README
├── LICENSE-MIT                # MIT license
├── LICENSE-APACHE             # Apache 2.0 license
├── opencode.json              # OpenCode workspace config
│
├── loco-core/                 # Compiler library crate
│   ├── Cargo.toml
│   ├── clippy.toml            # Per-crate clippy overrides
│   ├── AGENTS.md              # AI assistant guidance (crate-specific)
│   ├── src/
│   │   ├── lib.rs             # Crate root — module declarations
│   │   ├── compile.rs         # [[Pipeline]] orchestrator
│   │   ├── error.rs           # [[ErrorModel]]
│   │   ├── stdlib.rs          # Embedded stdlib source ([[KnownIssues|DEAD CODE]])
│   │   ├── unit.rs            # Test utilities
│   │   ├── parser/
│   │   │   ├── mod.rs         # ParseState, NodeId, NodeIdGen
│   │   │   ├── ast.rs         # [[AST]] types
│   │   │   ├── lexer.rs       # [[Lexer]] — logos token definitions
│   │   │   ├── combinator/    # [[ParserCombinators]] — chumsky
│   │   │   └── pretty/        # AST pretty printer
│   │   ├── core/
│   │   │   ├── mod.rs
│   │   │   ├── id.rs          # [[IdSystem|Id<T>]]
│   │   │   ├── id_vec.rs      # [[IdSystem|IdVec<T>]]
│   │   │   └── id_map.rs      # [[IdSystem|IdMap<K,V>]]
│   │   ├── shared/
│   │   │   ├── mod.rs
│   │   │   ├── diagnostic.rs  # [[ErrorModel#Diagnostic|Diagnostic]]
│   │   │   └── interner.rs    # [[StringInterner]]
│   │   ├── semantic/
│   │   │   ├── mod.rs
│   │   │   ├── env/
│   │   │   │   ├── mod.rs     # [[NameResolution|Env::build()]]
│   │   │   │   ├── builtins.rs# [[NameResolution#Built-in Device Types]]
│   │   │   │   ├── declare.rs # Declare/define two-pass
│   │   │   │   └── imports.rs # Import resolution
│   │   │   ├── check/
│   │   │   │   ├── mod.rs
│   │   │   │   ├── typechecker.rs  # [[TypeChecker]]
│   │   │   │   ├── builder.rs      # [[HirBuilder]]
│   │   │   │   ├── ctx.rs          # ModuleCtx
│   │   │   │   ├── module_tree.rs  # FileModule, FolderModule
│   │   │   │   ├── namespace.rs    # Namespace
│   │   │   │   ├── resolve.rs      # RibStack name resolver
│   │   │   │   ├── rib.rs          # [[Semantic/RibStack]]
│   │   │   │   └── store.rs        # [[DefStore]]
│   │   │   └── ir/
│   │   │       ├── mod.rs
│   │   │       ├── ty.rs           # [[TypeSystem]]
│   │   │       ├── program.rs      # [[HirBuilder#HirProgram]]
│   │   │       └── value.rs        # [[ValueSystem]]
│   │   ├── optimizer/
│   │   │   ├── mod.rs
│   │   │   ├── driver.rs       # [[Optimizer]]
│   │   │   └── passes/
│   │   │       ├── mod.rs          # run_all() ([[KnownIssues|DEAD CODE]])
│   │   │       ├── allocate.rs     # [[HardwareAllocation]]
│   │   │       ├── const_fold.rs   # [[ConstantFolding]]
│   │   │       ├── specialize.rs   # [[Specialization]]
│   │   │       ├── inline.rs       # [[KnownIssues|STUB]]
│   │   │       └── dce.rs          # [[DeadCodeElimination]]
│   │   └── codegen/
│   │       ├── mod.rs
│   │       ├── ir.rs           # [[EXRAIL]] IR types
│   │       ├── types.rs        # Newtype wrappers (VPin, SequenceId, etc.)
│   │       ├── hw/
│   │       │   ├── mod.rs
│   │       │   ├── config.rs   # [[HardwareConfig]]
│   │       │   └── allocator.rs# Board/VPIN allocator
│   │       ├── lower/
│   │       │   ├── mod.rs      # [[Codegen/Lowering]]
│   │       │   ├── ctx.rs      # LowerCtx
│   │       │   ├── device.rs   # InitBody → ExrailDefinition
│   │       │   ├── expr.rs     # HIR expr → ExrailStmt
│   │       │   └── sequence.rs # HirProc → ExrailSequence
│   │       └── render/
│   │           ├── mod.rs      # [[Codegen/Rendering]]
│   │           ├── definitions.rs
│   │           ├── events.rs
│   │           └── statements.rs
│   └── tests/
│       ├── e2e/
│       │   ├── working.rs      # 14+ E2E compilation tests
│       │   ├── compatibility.rs# EXRAIL error catalog tests
│       │   ├── helpers.rs      # Test utilities
│       │   └── error_catalog.md
│       ├── regression/         # Fixed-bug regression tests
│       ├── snapshots/          # Output snapshots
│       ├── crashes/            # Crash reproduction tests
│       ├── fixtures/           # Test Rail source files
│       ├── exrail_fixtures/    # Expected EXRAIL output samples
│       └── helpers/            # Shared test helpers
│
├── loco-cli/                   # CLI binary crate
│   ├── Cargo.toml
│   ├── src/
│   │   ├── main.rs             # clap CLI entry point
│   │   └── commands/
│   │       ├── mod.rs
│   │       ├── init.rs         # `init` command
│   │       ├── check.rs        # `check` command
│   │       ├── build.rs        # `build` command
│   │       └── config.rs       # `config` subcommands
│   └── tests/
│       └── cli_tests.rs        # CLI integration tests
│
├── share/
│   ├── docs/
│   │   ├── RAIL_SYNTAX.md      # Language reference (1365 lines)
│   │   ├── RAIL_LANGUAGE.md    # Semantics reference (814 lines)
│   │   ├── USER_GUIDE.md       # CLI usage (172 lines)
│   │   ├── GAP_REGISTER.md     # P0-P3 feature gaps (154 lines)
│   │   ├── COMPILER_REVIEW.md  # Bug/anti-pattern audit (380+ lines)
│   │   ├── CONTROLLER_INTEGRATION.md  # EX-Controller research (307 lines)
│   │   ├── CS_STRUCTURE.md     # DCC-EX codebase map (479 lines)
│   │   ├── LOCO_CONTEXT.md     # Loco context design (870 lines)
│   │   ├── RECODE_NAME_RESOLUTION_GAPS.md  # Name resolution analysis (434 lines)
│   │   ├── hw-allocation-plan.md  # HW allocation design (436 lines)
│   │   └── api/                # API documentation
│   ├── AGENTS.md               # Memory system instructions
│   ├── CLAUDE.md               # AI assistant guidance (root)
│   ├── CONTRIBUTING.md         # Contributor guide (outdated)
│   └── SECURITY.md             # Security policy
│
├── .github/
│   └── workflows/
│       └── ci.yml              # CI matrix: 3 OS × 2 Rust channels
│
├── .planning/
│   ├── STATE.md                # Phase-by-phase implementation history
│   └── phases/                 # Individual phase plans
│
├── report/                     # Bachelor's thesis LaTeX source
│   ├── Chapters/               # Chapter TeX files
│   ├── Bibliography/           # BibTeX
│   └── template.tex            # Main document
│
└── docs/
    └── report/                 # Additional report materials
```
