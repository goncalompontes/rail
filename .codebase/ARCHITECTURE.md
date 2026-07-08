# Architecture

## System Overview

Rail is a **multi-pass compiler** that transforms Rail DSL source code into EXRAIL (the scripting language for DCC-EX CommandStation). The architecture follows a traditional compiler pipeline with arena-allocated AST, incremental lowering through HIR and MIR intermediate representations, a global string interner, and a CLI frontend for diagnostic rendering.

```
Rail Source (.rail)
    │
    ▼
┌──────────────────┐
│   Lexer          │  logos-based tokenizer
│  (rail-core/src/lexer.rs)
└──────────────────┘
    │ Token stream
    ▼
┌──────────────────┐
│   Parser         │  chumsky combinator parser (14 files under parser/)
│                  │  → arena-allocated AST (bumpalo)
└──────────────────┘
    │ Program<'bump>
    ▼
┌──────────────────┐
│  Name Resolution │  Two-phase, rustc-style rib stacks,
│  (semantic/)     │  3 namespaces (type/value/state)
│                  │  → resolutions + typed_defs
└──────────────────┘
    │ resolutions: HashMap<NodeId, ResolvedDef>
    │ typed_defs: HashMap<NodeId, DefKind>
    ▼
┌──────────────────┐
│  Type Checker    │  Type inference + HIR production
│  (semantic/)     │  → HirProgram (fully typed, inline types)
└──────────────────┘
    │ HirProgram (proc_table + binding_table + startup_items)
    ▼
┌──────────────────┐
│  MIR Lowering    │  HIR → CFG-based MIR
│  (optimizer/mir.rs)
│                  │  → MirProgram (per-proc CFGs + startup CFG)
└──────────────────┘
    │ MirProgram
    ▼
┌──────────────────┐
│  Optimizer       │  Intra/inter-procedural passes to fixpoint
│  (optimizer/passes/)
│                  │  → Optimized MirProgram
└──────────────────┘
    │ MirProgram (optimized)
    ▼
┌──────────────────┐
│  EXRAIL Codegen  │  MIR → ExrailProgram → myAutomation.h
│  (codegen/exrail/)
│                  │  → C++ header output
└──────────────────┘
    │
    ▼
   EXRAIL (DCC-EX CommandStation)
```

---

## Compilation Pipeline Orchestration

The pipeline is orchestrated by `Session::compile()` in `rail-core/src/semantic/session.rs`. Each phase is decoupled: `Session` calls into dedicated passes that know nothing about `Session`.

```
Phase 1:  Parse main.rail                           → Program<'bump>
Phase 2:  Load + parse stdlib modules (prelude,     → register virtual modules
          turnout, sensor, signal, loco)
Phase 3:  Name resolution                            → resolutions + typed_defs
Phase 4:  Type checking                              → HirProgram
Phase 5:  MIR lowering                               → MirProgram
Phase 6:  EXRAIL codegen                             → ExrailProgram
```

Output is packaged into `CompileOutput` (`session.rs:45-58`):
- `program` — parsed AST
- `modules` — all loaded `.rail` files
- `resolutions` — `NodeId → ResolvedDef` map from name resolution
- `typed_defs` — `NodeId → DefKind` map from resolution
- `hir` — typed `HirProgram`
- `mir` — lowered `MirProgram`
- `exrail` — generated `ExrailProgram`

Errors are collected per-phase into `CompileError` (3 variants: `Resolution`, `TypeCheck`, `Lower`) — the pipeline does NOT short-circuit on first error.

---

## Major Components

### 1. `rail-core` — Compiler Library

#### 1.1 Lexer (`rail-core/src/lexer.rs`)
- Tokenizes Rail source using **logos** 0.16.1, a lexer-generator crate
- Produces `Token<'src>` values (32 keyword tokens, 19 punctuation tokens, 4 literal types, identifiers)
- Uses `logos(skip(...))` for whitespace and `//` comments
- Unrecognized characters produce `Token::Error` instead of failing (enables error recovery)
- Exports: `lex()`, `lex_to_vec()`, `lex_with_errors()`, `token_stream()`
- `token_stream()` wraps lex output into a chumsky-compatible `ValueInput` for the parser
- `LexError` type carries `span` and `LexErrorKind::InvalidCharacter`

#### 1.2 Parser (`rail-core/src/parser/`, 14 files)
- Chumsky 0.13.0 combinator-based parser with PRATT expression parsing
- Arena-allocated AST via `bumpalo::Bump` — no individual deallocation overhead
- Every AST node carries a `NodeId` (monotonic `Cell<u32>`, cheaper than `AtomicU32` since parsing is single-threaded)
- `ParseState` bundles the bump arena + `NodeIdGen` — implements chumsky's `Inspector` trait
- Sub-modules per grammar production:

| File | Parses |
|------|--------|
| `program.rs` | Top-level `Program` (list of `ProgramItem`) |
| `expr.rs` | Expressions with precedence climbing |
| `stmt.rs` | Statements (`let`, `launch`, `fork`, `send`, blocks) |
| `proc.rs` | Procedure definitions (`proc name(params) -> Ret { body }`) |
| `composite.rs` | Composite type definitions (`composite Name { ... }`) |
| `actor.rs` | Actor state machine definitions |
| `binding.rs` | Top-level binding declarations (`let name = ...`) |
| `route.rs` | Route definitions (`route name = "desc" { ... }`) |
| `automation.rs` | Automation definitions (`automation name = "desc" { ... }`) |
| `startup.rs` | Startup blocks (`startup { ... }`) |
| `types.rs` | Type annotations |
| `import.rs` | Import declarations (`import path::*` or `import path::{Name}`) |
| `util.rs` | Shared parser utilities |

#### 1.3 AST Types (`rail-core/src/ast.rs`, 801 lines)
- Generic over span type `S` (defaults to `SimpleSpan`)
- Arena-allocated: inner enum data is `&'bump` into arena; `Expr` handle is `Copy`-sized
- Key types:

| Type | Purpose |
|------|---------|
| `Program<'bump>` | Root — list of `ProgramItem` |
| `ProgramItem<'bump>` | Enum: `Automation`, `Binding`, `Composite`, `Import`, `Proc`, `Route`, `Startup` |
| `Expr<'bump>` / `ExprKind<'bump>` | Expression handle + expr variant (14 variants) |
| `Stmt<'bump>` | Statement: `Expr`, `Block`, `Binding`, `Launch`, `Fork`, `Send` |
| `Block<'bump>` | Braced statement sequence |
| `ProcDef<'bump>` | Procedure: name, params, return type, optional intrinsic, body |
| `CompositeDef<'bump>` | Composite type: name, fields, items (proc + actor) |
| `ActorDef<'bump>` | State machine: list of states with transitions |
| `BindingDecl<'bump>` | Top-level `let` binding |
| `RouteDef<'bump>` / `AutomationDef<'bump>` | Named action blocks |
| `Ident<S>` | Interned name + span + NodeId |
| `PathIdent<'bump>` | Qualified path (`foo::bar::Baz`) |

#### 1.4 Name Resolution (`rail-core/src/semantic/`, split across 4 files)

**Architecture** (from `resolution.rs:1-35`):
- Follows rustc's approach: **two-phase resolution**
  - Phase 1: Load all imported modules, collect their exports
  - Phase 2: Walk AST top-down, resolve every name use
- **Per-namespace ribs**: separate scope stacks for types, values, and state names
  - `type_ribs`, `value_ribs`, `state_ribs` in `Resolver` struct
  - A name in the type namespace (`Signal`) does not clash with values (`let signal`)
- **Rib = a single scope**: every scope boundary (block, proc, composite, actor) pushes a new `Rib`

**Resolver** (`resolver.rs`, 918 lines):
- Owns 3 rib stacks, module cache, resolution maps
- Registers virtual modules (stdlib) via `register_virtual_module()`
- Output: `HashMap<NodeId, ResolvedDef>` + `HashMap<NodeId, DefKind>` + `Vec<ResolutionError>`
- Also generates slotmap-based `ProcId`, `BindingId`, `DefId` for typed definitions

**ResolvedDef** (`resolution_error.rs:25-33`): enum with variants `Proc`, `Composite`, `Binding`, `Param`, `CompositeField`, `State`, `Builtin`

**ResolutionErrorKind** (`resolution_error.rs:46-57`): `UnresolvedName`, `CircularImport`, `ModuleNotFound`, `ParseError`, `PrivateImport`

#### 1.5 Type Checker (`rail-core/src/semantic/type_check.rs` + `checker.rs`)
- Walks AST after name resolution, checks type consistency
- Produces `HirProgram` with types embedded inline (hash-consing interner for deduplication)
- `ProcTable` and `BindingTable` as slotmap-based lookup tables
- Registers foreign (stdlib) module proc signatures for intrinsic recognition
- Reports `Vec<TypeError>`, each typed error variant

#### 1.6 HIR (`rail-core/src/semantic/hir.rs`)

```
HirProgram
├── proc_table: ProcTable (slotmap: ProcId → ProcData)
├── binding_table: BindingTable (slotmap: BindingId → BindingData)
└── startup_items: Vec<HirItem>
```

- **Owned**, recursive tree (not arena-allocated like AST)
- Types embedded directly on each `HirExpr` node via the `ty: Ty<'tcx>` field
- `HirExprKind` variants: `Lit`, `Path(DefKind, Spur)`, `Binary`, `Unary`, `If`, `Block`, `Call`, `MethodCall`, `Field`, `Paren`, `MakeComposite`
- `HirStmt` variants: `Expr`, `Block`, `Binding`, `Launch`, `Fork`, `Send`

**DefKind** (`ir.rs:45-56`): enum identifying what a resolved name refers to — `Proc(ProcId)`, `Binding(BindingId)`, `Composite(DefId)`, `Field(DefId)`, `Builtin`

#### 1.7 MIR (`rail-core/src/optimizer/`)

**Types** (`types.rs`):
- `MirProgram` — full program: `HashMap<ProcId, Cfg>` for procs + optional startup `Cfg` + proc name map
- `Cfg` — per-procedure control flow graph: entry `BlockId` + `SlotMap<BlockId, BasicBlock>` + return type
- `BasicBlock` — linear sequence of `Instruction`s + a `Terminator`
- `Instruction` — `dst: TempId` + `op: Op`
- `Op` — `Binary`, `Unary`, `Call`, `MethodCall`, `Field`, `Copy`, `MakeComposite`, `Launch`, `Fork`, `Send`, `IntrinsicCall`
- `Value` — `Const(Literal)` or `Temp(TempId, Ty)`
- `Terminator` — `Return`, `Jump(BlockId)`, `Branch { cond, then, else }`
- `TempId` / `BlockId` — key-generating newtypes

**Lowering** (`mir.rs`, 1492 lines):
- `MirLower` — stateful lowering engine
  - `locals` map: `Spur → TempId` for binding/param references
  - `intrinsic_map`: `ProcId → ExrailIntrinsic` for recognized EXRAIL built-ins
  - `binding_proxies`: top-level bindings get proxy `ProcId` CFGs
- Diamond CFG pattern for if-expressions: `if cond { then } else { else }` → Branch block + then/else blocks + merge block
- Pre-allocated result temps in merge blocks (no phi nodes)
- Verification pass: `MirVerify` checks well-typedness of the CFG

**Intrinsics** (`intrinsic.rs`, 542 lines):
- `ExrailIntrinsic` enum: `Define(def)`, `Throw`, `Close`, `Toggle`, `Fwd`, `Rev`, `Speed`, `Red`, `Green`, `Amber`, `Set`, `Reset`, `Delay`, `Wait`
- `ExrailDefinition` enum: `Turnout`, `ServoTurnout`, `PinTurnout`, `Sensor`, `Signal`, `Route`, `Roster`
- `from_name(name: Spur)` — maps interned name to intrinsic variant
- `lower(&self, args)` — produces one or more `Inst` values from call-site args
- Validates argument ranges (e.g. speed ≤ u8::MAX)

**Optimization Passes** (`passes/`):

| File | Pass | Description |
|------|------|-------------|
| `mod.rs` | Orchestrator | Top-level loop: intra-procedural → call graph → IP folding → branch elim → jump chain → re-run intra → program DCE, to fixpoint (max 10 iterations) |
| `cfg.rs` | CFG utilities | Block manipulation helpers |
| `fold.rs` | Constant folding | Fold binary/unary ops on const operands, fold `MakeComposite` of consts |
| `dce.rs` | Dead code elimination | Remove unused temps and unreachable blocks |
| `ip.rs` | Inter-procedural | Cross-procedure constant propagation, inline constant calls |
| `visit.rs` | Visitor | CFG walker infrastructure |

`CallGraph` (`passes/mod.rs`): `HashMap<ProcId, HashSet<ProcId>>` for calls + `called_by`, builds with Kahn's topological sort, reachability analysis via BFS.

#### 1.8 EXRAIL Codegen (`rail-core/src/codegen/exrail/`)

**IR types** (`ir.rs`, 340 lines):
- `ExrailProgram` — top-level: `definitions`, `sequences`, `event_handlers`
- `Definition` — layout declarations: `Turnout`, `Signal`, `ServoTurnout`, `PinTurnout`, `SignalH`, `DccSignal`, `ServoSignal`, `Route`, `Roster`, `Automation`
- `Sequence` — `id: SequenceId` + optional `name` + `body: Vec<Inst>`
- `EventHandler` — `trigger: EventTrigger` + `handler: SequenceId`
- `EventTrigger` — `OnChange`, `OnButton`, `OnClose`, `OnThrow`, `OnActivate`, `OnDeactivate`, `OnRed`, `OnTime`, `OnClockTime`, `OnSensor`, `OnBitmap`
- `Inst` — EXRAIL instructions (40+ variants covering turnout, loco, signal, output, sensor wait, timing, control flow, subroutine, task, power)
- `IfCondition` — conditional expressions with composite `All`/`Any` combinators

**Opcodes** (`mod.rs`): `Opcode` enum with 83 meaningful variants (0-82), `#[repr(u8)]`. Reserved padding variants 83-255 exist to fill the discriminant space.

**Lowering** (`lower.rs`, 743 lines):
- `MirToExrail` — stateful engine: maps CFG blocks to EXRAIL sequences/flattened instructions
- Phase 1: Extract layout definitions from all procs + startup
- Phase 2: Convert each proc CFG into an EXRAIL sequence
- Phase 3: Convert startup CFG into a sequence
- Flattens nested CFGs into linear instruction streams; if-expressions become IF blocks

**Renderer** (`render.rs`, 326 lines):
- `ExrailProgram::render()` → C++ header string (`myAutomation.h`)
- Preamble: `#ifndef` / `#define` / `#include "EXRAIL2.h"`
- Definition declarations, SEQUENCE blocks, event handlers
- IF / ELSE / ENDIF nested blocks
- Closing `#endif`

**Verifier** (`verify.rs`, 469 lines):
- 4-pass verification:
  - Pass 1: Collect defined entities, detect duplicates
  - Pass 2: Walk sequences — validate references, operand ranges, structure
  - Pass 3: Walk event handlers — validate handler sequence references
  - Pass 4: Check program size against bytecode limits (8KB, ~2730 instructions)

#### 1.9 Global String Interner (`rail-core/src/interner.rs`)
- Singleton `LazyLock<ThreadedRodeo>` from `lasso` 0.7.3
- `intern(s: &str) -> Spur` — cheap copyable key
- `resolve(spur: Spur) -> &str` — recover original string
- Used throughout: AST identifiers, type names, proc names, error messages

#### 1.10 Diagnostic Types (`rail-core/src/diagnostic.rs`)
- `Diagnostic` — lightweight: `span: Range<usize>`, `message: String`, `notes: Vec<String>`
- `From<ResolutionError>`, `From<TypeError>`, `From<LowerError>`, `From<LexError>` conversions
- Bridges compiler errors to CLI rendering (ariadne)

#### 1.11 Pretty Printer (`rail-core/src/pretty/`)
- AST pretty-printing: `decl.rs` (declarations), `expr.rs` (expressions), `stmt.rs` (statements)
- Used for debugging/testing AST structure

#### 1.12 Standard Library (`rail-core/src/stdlib/`)
Embedded `.rail` source files compiled as virtual modules:

| File | Module Name | Purpose |
|------|-------------|---------|
| `stdlib/prelude.rail` | `prelude` | 12 intrinsic EXRAIL procs (`throw`, `close`, `toggle`, `fwd`, `rev`, `speed`, `red`, `green`, `amber`, `set`, `reset`, `delay`, `wait`) + 3 non-intrinsic |
| `stdlib/turnout.rail` | `turnout` | Turnout composite type definition |
| `stdlib/signal.rail` | `signal` | Signal composite type definition |
| `stdlib/sensor.rail` | `sensor` | Sensor composite type definition |
| `stdlib/loco.rail` | `loco` | Locomotive composite type definition |

Each is embedded at compile time via `include_str!()` in `stdlib.rs` and referenced as `PRELUDE_SOURCE`, `TURNOUT_SOURCE`, etc.

Integration in `Session::compile()`:
1. Each stdlib source is parsed via `import_loader::parse_string()`
2. Parsed programs are registered as virtual modules on the `Resolver`
3. Type checker registers them as foreign modules (twice for prelude: once before composite methods, once after, so free-function intrinsics take priority over composite methods with the same name)

#### 1.13 Unit (`rail-core/src/unit.rs`)
- Placeholder module for runtime representation of Rail's `Unit` type (equivalent to Rust's `()`)
- Currently just documentation — type checker handles `Unit` internally

---

### 2. `railc` — CLI Binary (`railc/src/`, 3 source files)

| File | Purpose |
|------|---------|
| `main.rs` | Entrypoint: parse args, call `Session::compile()`, handle output/errors |
| `lib.rs` | Re-exports (currently minimal, placeholder) |
| `render.rs` | Converts `Diagnostic` → `ariadne::Report` for terminal output |

Usage: `railc <source-file>`

Flow:
1. Parse args, determine source directory (parent of source file)
2. Create `bumpalo::Bump` arena + `Session`
3. Call `session.compile(&source_dir, &arena)`
4. On success: print summary (`N procedures, M resolutions, K MIR blocks, L EXRAIL sequences`)
5. On error: convert `CompileError` to diagnostics, render via `render::render_diagnostics()` (ariadne error reports to stderr)

---

### 3. `recode` Module — In-Progress Semantic Rewrite

`rail-core/src/recode/` (12 files) is an **in-progress rewrite** of the semantic analysis layer (name resolution + type checking). It co-exists alongside the current `semantic/` module.

| File | Purpose |
|------|---------|
| `mod.rs` | Module exports |
| `env.rs` | `Env` — build environment, walks directories, parses modules, runs resolution pipeline |
| `ctx.rs` | `ModuleCtx` — per-module type checking context wraps store + modules + namespace + binds |
| `store.rs` | `DefStore` — definition storage for types, procs, composites, bindings |
| `ty.rs` | `Ty` type enum, `ProcDef`, `CompDef`, `BindDef`, `Param`, `Field` definitions (using `SmolVec`) |
| `namespace.rs` | `Namespace` — module-level name registry, import resolution |
| `module_tree.rs` | `ModuleId`, `ModuleKind` (File/Folder), file-level module representation |
| `resolve.rs` | `Resolve` — name resolution using the new `RibStack` infrastructure |
| `rib.rs` | `Rib<T>` / `RibStack<T>` — scope stacks (same pattern as current semantic but simplified) |
| `id_vec.rs` | `Id<T>` / `IdVec<T>` — typed index-based storage |
| `hir.rs` | HIR types (currently skeleton — 8 lines) |
| `typechecker.rs` | Type checker (wip) |

Key differences from current `semantic/`:
- Simpler type system (uses SmolVec instead of Vec where possible)
- Different store pattern (centralized `DefStore` with typed IDs)
- File-per-module approach (walks directory tree instead of single-file + imports)

---

## External Dependencies Architecture

```
railc
 ├── rail-core (path dependency)
 ├── ariadne 0.4       →  CLI error rendering
 └── bumpalo 3         →  arena allocation

rail-core
 ├── logos 0.16.1      →  lexer generation
 ├── chumsky 0.13.0    →  parser combinators (features: pratt, either)
 ├── lasso 0.7.3       →  string interning (features: multi-threaded)
 ├── bumpalo 3.20.3    →  arena allocation (features: collections)
 ├── either 1.16.0     →  Either type
 ├── slotmap 1.1.1     →  key-generating maps (ProcId, BindingId, BlockId, etc.)
 ├── smolvec 1.0.0     →  small-vector optimization (used in recode)
 └── ariadne 0.6.0     →  span types (SimpleSpan), unused for rendering in core
```

---

## Module Dependency Graph (within rail-core)

```
lib.rs (root)
 ├── lexer.rs          — no dependencies on other rail-core modules
 ├── parser/           — depends on: lexer (Token type), ast (types), interner
 ├── ast.rs            — depends on: interner (Spur), parser (NodeId)
 ├── interner.rs       — standalone (lasso singleton)
 ├── semantic/         — depends on: ast, parser, interner, diagnostic
 │   ├── session.rs    — orchestrates: resolver, type_check, optimizer, codegen
 │   ├── resolver.rs   — depends on: ast, parser, interner, scope (ribs)
 │   ├── type_check.rs — depends on: ast, semantic/ir, semantic/hir
 │   ├── checker.rs    — type checker implementation
 │   ├── hir.rs        — HIR types (owns ProcTable, BindingTable)
 │   ├── ir.rs         — DefKind, ProcData, BindingData, ProcTable, BindingTable
 │   ├── scope.rs      — Rib type for name resolution
 │   ├── import_loader — file I/O + parsing for imports
 │   └── resolution.rs — re-exports Resolver, ResolvedDef, ResolutionError
 ├── optimizer/        — depends on: ast (BinaryOp, Literal), semantic/ir (ProcId), codegen (Inst)
 │   ├── mir.rs        — MirLower + MirVerify
 │   ├── types.rs      — MirProgram, Cfg, BasicBlock, Op, Value, Terminator
 │   ├── intrinsic.rs  — ExrailIntrinsic → codegen::exrail::Inst
 │   └── passes/       — mod.rs + cfg/fold/dce/ip/visit — depends on: optimizer/types, optimizer/mir
 ├── codegen/          — depends on: optimizer (MirProgram, intrinsic types)
 │   └── exrail/
 │       ├── ir.rs     — ExrailProgram, Inst, Definition, Sequence, etc.
 │       ├── lower.rs  — MirToExrail lowering engine
 │       ├── render.rs — ExrailProgram::render() → C++ string
 │       ├── verify.rs — ExrailProgram verification (4 passes)
 │       └── tests.rs  — 1514 lines of tests
 ├── diagnostic.rs     — depends on: resolution_error, type_check error, lower error types
 ├── pretty/           — depends on: ast
 ├── stdlib.rs         — standalone (include_str! wrappers)
 ├── stdlib/prelude.rail — embedded Rail sources (independent)
 └── unit.rs           — standalone placeholder
```

---

## Key Design Decisions

| # | Decision | Detail |
|---|----------|--------|
| D-01 | **Eager evaluation** | Correct default for imperative DSL with effects (model railroad control) |
| D-02 | **Three namespaces** | Type / value / state — rustc-style rib stacks, separate scope stacks per namespace |
| D-03 | **Arena allocation** | `bumpalo` — no individual deallocation, all AST nodes freed at once after compilation |
| D-04 | **Two-phase name resolution** | Phase 1 loads modules + exports; Phase 2 resolves names against rib stacks |
| D-05 | **Spans on all nodes** | Every AST/HIR/error node carries source location |
| D-06 | **Multi-error pipeline** | Collects ALL errors per stage, does not abort on first error |
| D-07 | **NodeId via Cell<u32>** | Cheaper than AtomicU32, safe because parsing is single-threaded |
| D-08 | **Pre-allocated result temps** | If-expression CFG uses merge blocks with pre-allocated temps (no phi nodes) |
| D-09 | **Intrinsic annotation** | `#[intrinsic(Name)]` on proc defs maps to EXRAIL built-in operations |
| D-10 | **Fixpoint optimization** | Runs intra/inter-procedural passes until no change (max 10 outer iterations) |
| D-11 | **Stdlib as virtual modules** | Standard library is embedded `.rail` source, parsed and registered as modules |
