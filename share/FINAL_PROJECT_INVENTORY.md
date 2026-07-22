# Final Project Inventory — Loco / Rail DSL Compiler

**Date:** 2026-07-22
**Purpose:** Authoritative factual description of the final implementation as it actually exists.

---

## 1. Project Overview

Loco is a DSL compiler that translates the Rail language into DCC-EX CommandStation EXRAIL C++ headers (`myAutomation.h`) for model railroad control. Two internal crates (`loco-core`, `loco-cli`), one Tree-sitter grammar repository, six editor integration repositories, and one project website repository.

| Aspect | Detail |
|--------|--------|
| Workspace root | `/home/pontes/rail/` |
| Rust edition | 2024 |
| Toolchain | Rust **nightly** (`rust-toolchain.toml`) |
| License | MIT OR Apache-2.0 |
| Lines of Rust | ~22,297 (loco-core + loco-cli source, excluding tests) |
| Test count | 351 `#[test]` annotations across all crates |
| CI | GitHub Actions (ubuntu/windows/macos × stable/nightly), build+test+clippy+fmt |

---

## 2. Repository/Component Inventory

### 2.1 Internal Crates (Cargo workspace, `/home/pontes/rail/`)

| Crate | Path | Purpose | Status |
|-------|------|---------|--------|
| `loco-core` | `loco-core/` | Compiler core: lexer, parser, type checker, HIR, optimizer, codegen | Implemented |
| `loco-cli` | `loco-cli/` | CLI frontend: init, check, build, config, install | Implemented |

### 2.2 External Repositories

| Repository | Path | Purpose | Status |
|------------|------|---------|--------|
| `tree-sitter-loco` | `/home/pontes/tree-sitter-loco/` | Tree-sitter grammar for Rail | Implemented |
| `loco-neovim` | `/home/pontes/loco-neovim/` | Neovim plugin | Implemented |
| `loco-vim` | `/home/pontes/loco-vim/` | Vim plugin (syntax + ftdetect) | Implemented |
| `loco-helix` | `/home/pontes/loco-helix/` | Helix editor config | Implemented |
| `loco-zed` | `/home/pontes/loco-zed/` | Zed editor extension | Implemented |
| `loco-vscode` | `/home/pontes/loco-vscode/` | VS Code extension (syntax highlighting, completion, diagnostics, document symbols) | Implemented |
| `loco-emacs` | `/home/pontes/loco-emacs/` | Emacs integration via tree-sitter | Implemented |
| `loco-lang.github.io` | `/home/pontes/loco-lang.github.io/` | Project website (Jekyll, GitHub Pages) | Implemented |

### 2.3 Supporting Infrastructure

| Component | Path | Purpose | Status |
|-----------|------|---------|--------|
| EX-Installer patch | `share/ex-installer-patch/` | Patch to add `--auto-config-dir` flag to EX-Installer | Implemented |
| Compile verification script | `share/scripts/verify-exrail-compiles.sh` | Real firmware compile check against CommandStation-EX | Implemented |
| CI config | `.github/workflows/ci.yml` | Build+test+clippy+fmt across platforms | Implemented |
| Traceability system | `share/traceability/` | Report-to-code mapping, change log, impact analysis | Implemented |
| Report figures | `report/figures/` | Mermaid diagrams + PNG renders | Implemented |
| Mermaid sources | `report/figures/mermaid/` | 21 `.mmd` source files | Implemented |

---

## 3. Compiler Architecture

### 3.1 Pipeline

The compiler is orchestrated by `Session::compile()` (`loco-core/src/compile.rs`). The pipeline has 8 conceptual stages; `Session::compile()` covers 6 stages internally, rendering is CLI-level:

```
Source (.rail files)
  → Lexer (logos)                           parser/lexer.rs
  → Parser (chumsky combinators)            parser/combinator/*
  → Env::build (name resolution)            semantic/env/* — 6-pass sub-pipeline
  → TypeChecker::check                      semantic/check/typechecker.rs
  → HirBuilder::build                       semantic/check/builder.rs
  → HW allocation (allocator pass)          optimizer/passes/allocate.rs
  → Optimizer (fixed-point loop)            optimizer/driver.rs
     → const_fold, specialize, inline, dce  optimizer/passes/*
  → Lower to EXRAIL                         codegen/lower/*
  → Render C++ header (CLI-level)           codegen/render/*
```

### 3.2 Key Types

| Symbol | File | Purpose |
|--------|------|---------|
| `Session::compile()` | `compile.rs:111` | Main entry point |
| `CompileOutput` | `compile.rs:33` | All intermediate results |
| `PipelineError` | `compile.rs:65` | Aggregated error type (Vec<Diagnostic> | Vec<CompileError> | Vec<LowerError>) |
| `Env` | `semantic/env/mod.rs` | Module tree + name binding state |
| `TcSnapshot` | `semantic/check/typechecker.rs` | Type-checker results |
| `HirProgram` | `semantic/ir/program.rs` | Optimized HIR |
| `AllocationResult` | `codegen/hw/allocator.rs` | VPIN assignments |
| `ExrailProgram` | `codegen/ir.rs` | Lowered EXRAIL IR |
| `Optimizer` | `optimizer/driver.rs:9` | Fixed-point loop over passes |

### 3.3 Memory Model

- **Arena allocation** via `bumpalo::Bump` — AST nodes are arena-allocated, live for `'prog` lifetime
- **Typed ID pools** — `Id<T>`, `IdVec<T>`, `IdMap<T>` (`core/id.rs`, `core/id_vec.rs`, `core/id_map.rs`)
- **Per-block expression pools** — `HirBlock` owns its own `IdVec<HirExpr>`, IDs are local to block
- **NodeId** (`parser/mod.rs:60`) — monotonic `Cell<u32>`-backed ID per AST node, assigned during parsing
- **ParseState** (`parser/mod.rs:115`) — bundles arena + id generator, implements chumsky `Inspector`

### 3.4 Error Model

| Error type | Variants | Stage | File |
|------------|----------|-------|------|
| `Diagnostic` | N/A (span + message + notes) | Parse / name resolution | `shared/diagnostic.rs` |
| `CompileError` | ~20 `CompileErrorKind` variants | Type checking | `error.rs` |
| `LowerError` | 8 `LowerErrorKind` variants | EXRAIL lowering | `error.rs` |

All aggregated into `PipelineError` (`compile.rs:65`). Diagnostic rendering via `ariadne` crate (`diagnostics.rs`).

---

## 4. Rail/Loco Language Implementation

### 4.1 Language Features

| Feature | Status | Notes |
|---------|--------|-------|
| Primitive types (Int, Bool, Pin, Condition, Unit) | Implemented | Plus Float, String, Char (parsed but limited lowering) |
| Device types | Implemented | turnout, signal, sensor, loco, roster, servo_turnout, dcc_turnout, virtual_turnout, dcc_signal, servo_signal, generic pin |
| Composite types | Implemented | User-defined struct-like types |
| Procedures | Implemented | With parameters, `pub` visibility |
| Routes | Implemented | WiThrottle/JMRI-invokable labeled sequences |
| Automations | Implemented | Like routes but automation-specific |
| Startup block | Implemented | Single per project |
| Event handlers (`on <condition> { }`) | Implemented | 6 condition types (is_red/is_green/is_amber/is_closed/is_thrown/is_active) |
| If/else | Implemented | Condition-typed expressions only |
| Bindings (let) | Implemented | With shadowing permitted |
| Launch/fork/send | Implemented | Concurrent task spawning |
| Import system | Implemented | Folder imports, selected imports, non-transitive |
| Three namespaces | Implemented | Type, value, state |
| Actor state machines | Partially implemented | Parsed (ActorDef, ActorState in AST) but silently dropped during HIR construction |
| For loops | Planned | No implementation |
| Automation blocks (`automation { }`) | Planned | Parsed as proc-kind |
| Layout, pin, float, string, char features | Deferred | Parsing exists, lowering/usage is limited |

### 4.2 Built-in Device Types

All defined in `semantic/env/builtins.rs`'s `DEVICE_TYPES` table:

| Device Kind | Fields | Methods | EXRAIL Output |
|-------------|--------|---------|---------------|
| `Turnout` | pin | throw, close, is_thrown, is_closed | TURNOUT(id, vpin) |
| `Sensor` | pin | is_active, wait, at, after, latch, unlatch, wait_gte, wait_lt, wait_timeout | SENSOR(vpin), AT, AFTER, LATCH, UNLATCH, ATGTE, ATLT, ATTIMEOUT |
| `Signal` | red_pin, amber_pin, green_pin | red, green, amber, is_red, is_green, is_amber, wait_red, blink_red/green/amber, fade_red/green/amber | SIGNAL(red, amber, green), WAIT_WHILE_RED, BLINK, FADE |
| `Loco` | roster_id | forward, reverse, stop, set_speed, function_on, function_off | XFWD, XREV, XFON, XFOFF (stop/set_speed = compile error) |
| `Roster` | address, name, functions | (none — definition only) | ROSTER(id, name, "") |
| `ServoTurnout` | pin, active, inactive, profile | throw, close, is_thrown, is_closed | SERVO_TURNOUT(id, vpin, active, inactive, profile) |
| `DccTurnout` | address, subaddress | throw, close, is_thrown, is_closed | TURNOUT(id, addr, subaddr) |
| `VirtualTurnout` | none (dummy pin) | throw, close, is_thrown, is_closed | TURNOUT(id, 0, 0) |
| `DccSignal` | address, subaddress | red, green, amber, is_red, is_green, is_amber | DCC_SIGNAL(addr, subaddr) |
| `ServoSignal` | pin, red_pos, amber_pos, green_pos | red, green, amber, is_red, is_green, is_amber | SIGNAL_SERVO(vpin, red, amber, green) |
| `GenericPin` | pin | set, reset, blink, fade, servo, latch, unlatch | SET, RESET, BLINK, FADE, SERVO, LATCH, UNLATCH |

### 4.3 Free (Non-Device) Intrinsics

Defined in `semantic/ir/free_intrinsic.rs`'s `free_intrinsics!` macro:

| Intrinsic | Parameters | EXRAIL Output |
|-----------|-----------|---------------|
| `delay` | ms | DELAY(ms) |
| `delay_mins` | mins | DELAYMINS(mins) |
| `delay_random` | min_ms, max_ms | RANDWAIT(min_ms, max_ms) |

---

## 5. Parser and Semantic Analysis

### 5.1 Lexer

**File:** `parser/lexer.rs`
**Library:** `logos` 0.16.1
**Important types:** `Token<'src>`, `LexError`, `LexErrorKind`
**Entry points:** `lex()`, `lex_with_errors()`, `token_stream()`
**Token count:** 30 keyword tokens, ~23 punctuation tokens, 3 literal-carrying tokens (Int, String, Char)
**Identifier interning:** `lasso` (`shared/interner.rs`)
**Status:** Implemented

### 5.2 Parser Combinators

**Directory:** `parser/combinator/`
**Library:** `chumsky` 0.13.0 (combinator-style, Pratt expression parsing)
**Files:** `program.rs`, `proc.rs`, `binding.rs`, `stmt.rs`, `expr.rs`, `types.rs`, `composite.rs`, `import.rs`, `route.rs`, `automation.rs`, `actor.rs`, `startup.rs`, `event_handler.rs`, `util.rs`
**AST types:** `parser/ast.rs` — `Expr`, `ExprKind` (10 variants), `Program`, `ProgramItem`, `ProcDef`, `CompositeDef`, `BindingDecl`, `Stmt`, `BinaryOp`, `UnaryOp`, `Literal`
**Expression precedence:** 5 levels (Pratt parser)
**Status:** Implemented

### 5.3 Name Resolution

**Entry:** `semantic/env/mod.rs` — `Env::build()`
**Six-pass sub-pipeline:**

1. Walk — discover and parse `.rail` files (`walkdir`)
2. Register builtins — inject device types (`semantic/env/builtins.rs`)
3. Declare — register names per namespace (`semantic/env/declare.rs`)
4. Resolve imports — wire imports to modules (`semantic/env/imports.rs`)
5. Define — resolve type annotations, store definitions
6. Resolve — cross-module binding resolution (`semantic/check/resolve.rs`)

**Key types:** `RibStack` (`semantic/check/rib.rs`), `Namespace` (`semantic/check/namespace.rs`), `DefStore` (`semantic/check/store.rs`), `FileModule`/`ModuleKind` (`semantic/check/module_tree.rs`)
**Status:** Implemented

### 5.4 Type Checking

**Entry:** `semantic/check/typechecker.rs` — `TypeChecker::check()`
**Output:** `TcSnapshot` (node-type mappings + resolution maps)
**Approach:** Bottom-up type synthesis, no unification variables
**~20 `CompileErrorKind` variants**, including `ConditionOutsideIf`, `BinaryOpType`, `TypeMismatch`, etc.
**Method call resolution:** Deferred from name resolution to type checking
**Status:** Implemented

---

## 6. HIR and Intermediate Representations

### 6.1 HIR Program

**Entry:** `semantic/check/builder.rs` — `HirBuilder::build()`
**Types:** `semantic/ir/program.rs`

| Type | Purpose |
|------|---------|
| `HirProgram` | Top-level: procs, device defs, event handlers, startup |
| `HirProc` | Procedure body with params and block |
| `HirBlock` | Expression pool + statements + terminator |
| `HirExpr` / `HirExprKind` | Individual expression nodes (17 variants) |
| `HirStmt` | Statement (Expr, Block, Binding, Launch, Fork, Send) |
| `HirTerminator` | Block result (Expr or Unit) |

**Key translations:** `Lit→Const`, `Path→BindRef`, `Call→Call`, `MethodCall→IntrinsicCall`

### 6.2 Type System

**File:** `semantic/ir/ty.rs`
**Types:** `Ty` (Int, Float, Bool, String, Char, Pin, Condition, Composite, Proc, Device, Error, Unit)
**Supporting:** `DeviceDef`, `ProcDef`, `CompDef`, `DeviceKind`, `DeviceMethod`
**Status:** Implemented

### 6.3 Value System

**File:** `semantic/ir/value.rs`
**Types:** `Value` (Int, Bool, Float, String, Char, Unit, ProcRef, Composite, Device)
**Key type:** `IntrinsicCall` — macro-generated enum of all device-method call variants
**Status:** Implemented

### 6.4 Device Method System

**File:** `semantic/ir/device_method.rs`
**Approach:** Single `device_methods!` macro generates both `DeviceMethod` (typecheck-time identity) and `IntrinsicCall` (HIR-time call) from one table — they cannot drift apart
**12 method variants** across all device types
**Status:** Implemented

### 6.5 Free Intrinsic System

**File:** `semantic/ir/free_intrinsic.rs`
**Approach:** `free_intrinsics!` macro generates `FreeIntrinsic` + `FreeIntrinsicCall` for non-device builtins
**3 intrinsics:** delay, delay_mins, delay_random
**Status:** Implemented

### 6.6 Pretty Printer

**Directory:** `parser/pretty/`
**Files:** `mod.rs`, `decl.rs`, `expr.rs`, `stmt.rs`
**Purpose:** AST pretty-printing for debugging
**Not wired into compile pipeline.** Has its own inline test suite (38 tests).
**Status:** Implemented

---

## 7. Hardware Allocation

### 7.1 Hardware Configuration

**File:** `codegen/hw/config.rs`
**Key types:** `HardwareConfig`, `BoardType` (with `driver: HalDriver`), `BoardInstance`, `PinCapabilities`, `PinKind`, `AddressRange`
**Driver types:** Mcp23017, Pcf8574, Pca9685Servo
**Config file:** `hardware.toml` (TOML format, serde)
**Status:** Implemented

### 7.2 Allocator

**File:** `codegen/hw/allocator.rs`
**Key types:** `AllocateResult`, `AllocatedBoard`, `PinAllocation`, `AllocationResult`
**Algorithm:** Assigns VPINs to device init bodies based on board instances
**Enforces:** I2C reserved ranges (0x00-0x07, 0x78-0x7F), configurable vpin_floor (default 100)
**VPIN type:** i16 (-32768..32767, matching real EXRAIL int16_t)
**Status:** Implemented

### 7.3 Optimizer Allocator Pass

**File:** `optimizer/passes/allocate.rs`
**Runs between HIR construction and optimization** (not inside the fixed-point loop).
Replaces device field paths with VPIN constants from `AllocationResult`.
**Status:** Implemented

---

## 8. Optimization

### 8.1 Driver

**File:** `optimizer/driver.rs`
**Type:** `Optimizer` — owns `HirProgram` + `MonoCtx`
**Algorithm:** Fixed-point loop (no iteration cap), runs until no pass reports a change
**Pass order:** const_fold → specialize → inline → dce

### 8.2 Passes

| Pass | File | Status | Notes |
|------|------|--------|-------|
| Constant folding | `optimizer/passes/const_fold.rs` | Implemented | Folds constant expressions |
| Specialization (monomorphization) | `optimizer/passes/specialize.rs` | Implemented | Specializes proc calls, device-typed BindRef args, literal Const args |
| Inlining | `optimizer/passes/inline.rs` | **Stub** | Dead code — always returns `false` (no change) |
| Dead code elimination | `optimizer/passes/dce.rs` | Implemented | Liveness analysis, roots startup/event-handlers/route/automation |
| Shared traversal | `optimizer/passes/walk.rs` | Implemented | `walk_block`/`walk_block_mut` utilities |

---

## 9. EXRAIL Lowering and Code Generation

### 9.1 EXRAIL IR

**File:** `codegen/ir.rs`
**Key types:**

| Type | Purpose |
|------|---------|
| `ExrailProgram` | Top-level: list of `ExrailItem` |
| `ExrailItem` | Definition, Sequence, EventHandler, Hal, or HalIgnoreDefaults |
| `ExrailDefinition` | Device definitions (Turnout, Signal, Sensor, Loco, Roster, etc.) |
| `ExrailSequence` | Named sequence with block body |
| `EventHandler` | Trigger + block body |
| `HalDeclaration` | HAL(driver, firstVpin, numPins, i2cAddress) |
| `EventTrigger` | ~22 EXRAIL event trigger variants |
| `ExrailBlock` | Ordered list of EXRAIL statements |

**Status:** Implemented

### 9.2 Lowering

**Entry:** `codegen/lower/mod.rs` — `HirProgram::lower_to_exrail()`

**Sub-passes:**

| Pass | File | Purpose |
|------|------|---------|
| Pass -1 (HAL) | `codegen/lower/hal.rs` | Board declarations from AllocationResult |
| Pass 0 (definitions) | `codegen/lower/device.rs` | Init bodies → ExrailDefinition |
| Pass 1 (sequences) | `codegen/lower/sequence.rs` | Procs/route/automation/startup → ExrailSequence |
| Events | `codegen/lower/events.rs` | Event trigger resolution |
| Expressions | `codegen/lower/expr.rs` | IntrinsicCall → EXRAIL opcode mapping |
| Context | `codegen/lower/ctx.rs` | LowerCtx (sequence ID tracking, device resolution) |

**Status:** Implemented

### 9.3 C++ Rendering

**Entry:** `codegen/render/mod.rs`
**Output:** `myAutomation.h` (C++ header), `wiring_report.txt`

**Files:**

| File | Purpose |
|------|---------|
| `render/mod.rs` | Top-level render orchestration, `write_to_file()` |
| `render/definitions.rs` | ExrailDefinition → C++ macro calls |
| `render/statements.rs` | Statement rendering |
| `render/events.rs` | Event handler rendering |
| `render/escape.rs` | C string literal escaping (security-relevant) |

**Status:** Implemented

### 9.4 Type Constraints

**File:** `codegen/types.rs`
**Wrappers:** `Vpin`, `SequenceId`, `LocoId`, etc. with range enforcement
**Status:** Implemented

---

## 10. CLI

**Crate:** `loco-cli`
**Entry:** `main.rs`
**Library:** `clap` 4.x

### 10.1 Subcommands

| Command | File | Purpose | Status |
|---------|------|---------|--------|
| `init` | `commands/init.rs` | Scaffold new Rail project | Implemented |
| `check` | `commands/check.rs` | Type-check only, no output | Implemented |
| `build` | `commands/build.rs` | Full pipeline + render to file | Implemented |
| `config` | `commands/config.rs` | board add / instance add for hardware.toml | Implemented |
| `install` | `commands/install.rs` | Compile + patch + launch EX-Installer | Implemented |

### 10.2 install Command Details

- Resolves EX-Installer source checkout (explicit flag, remembered path, or prompted clone)
- Applies `share/ex-installer-patch/auto-select-config.patch` idempotently
- Creates staging directory with `myAutomation.h` + `default-config.h`
- Launches EX-Installer with `--auto-config-dir <staging>`
- Never modifies the official tool for normal usage

---

## 11. Tree-sitter Implementation

**Repository:** `/home/pontes/tree-sitter-loco/`
**Grammar:** `grammar.js` (8.6 KB)
**Generated parser:** `src/parser.c` (1.3 MB), `src/scanner.c`
**Generated metadata:** `src/grammar.json`, `src/node-types.json`
**WASM build:** `tree-sitter-loco.wasm`
**Bindings:** Node.js (`bindings/node/`)
**Test:** `test/` directory

### Queries

| Query File | Purpose |
|------------|---------|
| `queries/highlights.scm` | Syntax highlighting |
| `queries/folds.scm` | Code folding |
| `queries/locals.scm` | Local variable scoping |
| `queries/tags.scm` | Tag navigation |
| `queries/textobjects.scm` | Text object selection |

**Editor config sync:** `editors/sync.sh` copies queries to individual editor repos.
**Status:** Implemented

---

## 12. Editor Integrations

### 12.1 Neovim (`/home/pontes/loco-neovim/`)

- Tree-sitter-based (`queries/loco/*.scm` copied from tree-sitter-loco repo)
- `.github/workflows/ci.yml`
- README with install instructions
- **Status:** Implemented

### 12.2 Vim (`/home/pontes/loco-vim/`)

- Traditional Vim plugin
- `syntax/loco.vim` — syntax highlighting rules
- `ftdetect/loco.vim` — filetype detection
- `.github/workflows/ci.yml`
- **Status:** Implemented

### 12.3 Helix (`/home/pontes/loco-helix/`)

- `languages.toml` — Helix grammar + language config
- `runtime/queries/loco/` — highlights.scm, etc.
- **Status:** Implemented

### 12.4 Zed (`/home/pontes/loco-zed/`)

- `extension.toml` — extension manifest
- `languages/loco/` — grammar reference + config
- **Status:** Implemented

### 12.5 VS Code (`/home/pontes/loco-vscode/`)

- Full Language Server Protocol-inspired extension
- `src/extension.ts` — activation entry point
- `src/completionProvider.ts` — code completion
- `src/diagnosticProvider.ts` — diagnostics from compiler output
- `src/documentSymbolProvider.ts` — document symbol outline
- `syntaxes/loco.tmLanguage.json` — TextMate grammar
- `wasm/tree-sitter-loco.wasm` — bundled WASM parser
- **Status:** Implemented

### 12.6 Emacs (`/home/pontes/loco-emacs/`)

- `loco-ts-mode.el` — tree-sitter-based major mode
- `queries/loco/` — tree-sitter query files
- **Status:** Implemented

---

## 13. Syntax Highlighting

Syntax highlighting is provided at three levels:

| Level | Provider | Notes |
|-------|----------|-------|
| Tree-sitter queries | `tree-sitter-loco/queries/highlights.scm` | Used by Neovim, Helix, Emacs, Zed |
| TextMate grammar | `loco-vscode/syntaxes/loco.tmLanguage.json` | Used by VS Code |
| Vim syntax file | `loco-vim/syntax/loco.vim` | Used by Vim |

**Status:** Implemented

---

## 14. Testing Infrastructure

### 14.1 Inline Unit Tests (primary)

All tests are `#[cfg(test)] mod tests` alongside implementation code. 351 `#[test]` annotations total.

| Module | Test Count | What It Tests |
|--------|-----------|---------------|
| `parser/combinator/program.rs` | 44 | Full program parsing |
| `parser/pretty/mod.rs` | 38 | Pretty-printer round-trip |
| `semantic/check/typechecker.rs` | 28 | Type checking diagnostics |
| `parser/lexer.rs` | 24 | Tokenization |
| `compile.rs` | 19 | Full pipeline compilation |
| `semantic/env/builtins.rs` | 15 | Device type registration |
| `codegen/hw/allocator.rs` | 10 | HW allocation |
| `codegen/lower/mod.rs` | 17 | Lowering |
| `parser/combinator/stmt.rs` | 25 | Statement parsing |
| `codegen/render/mod.rs` | 35 | C++ rendering |
| `semantic/check/store.rs` | 7 | DefStore |
| `parser/combinator/expr.rs` | 5 | Expression parsing |
| `parser/combinator/automation.rs` | 5 | Automation parsing |
| `parser/combinator/route.rs` | 6 | Route parsing |
| `parser/combinator/binding.rs` | 8 | Binding parsing |
| `semantic/ir/device_method.rs` | 7 | Device method macro |
| `semantic/ir/free_intrinsic.rs` | 6 | Free intrinsic macro |
| `semantic/check/namespace.rs` | 6 | Namespace resolution |
| `semantic/check/resolve.rs` | 2 | Cross-module resolution |
| Others | 60+ | Miscellaneous |

### 14.2 CLI Integration Tests

**File:** `loco-cli/tests/cli_tests.rs` — 5 tests

### 14.3 Old E2E Suite (DELETED)

The `loco-core/tests/e2e/` directory (compatibility.rs, working.rs, helpers.rs, error_catalog.md) was **deleted** (change-2026-0722-011). It predated the major restructure, referenced deleted APIs, and was never wired into Cargo test auto-discovery.

---

## 15. Documentation and Examples

### 15.1 User-Facing Documentation

| Document | Path | Purpose |
|----------|------|---------|
| RAIL_SYNTAX.md | `share/docs/RAIL_SYNTAX.md` | Language grammar/reference |
| RAIL_LANGUAGE.md | `share/docs/RAIL_LANGUAGE.md` | Language design rules |
| USER_GUIDE.md | `share/docs/USER_GUIDE.md` | CLI usage |
| EXRAIL SPEC.md | `share/docs/exrail/SPEC.md` | EXRAIL command reference |
| EXRAIL RUNTIME.md | `share/docs/exrail/RUNTIME.md` | EXRAIL execution model |
| EXRAIL QUIRKS.md | `share/docs/exrail/QUIRKS.md` | EXRAIL undocumented behaviors |
| EXRAIL SYNTAX_NOTES.md | `share/docs/exrail/SYNTAX_NOTES.md` | EXRAIL syntax details |
| CONTROLLER_INTEGRATION.md | `share/docs/CONTROLLER_INTEGRATION.md` | DCC-EX controller integration |
| CS_STRUCTURE.md | `share/docs/CS_STRUCTURE.md` | CommandStation structure |
| EX_INSTALLER_INTEGRATION.md | `share/docs/EX_INSTALLER_INTEGRATION.md` | EX-Installer workflow |
| GAP_REGISTER.md | `share/docs/GAP_REGISTER.md` | Feature gap analysis |
| LOCO_CONTEXT.md | `share/docs/LOCO_CONTEXT.md` | Ambient-loco-context design proposal |
| COMPILER_REVIEW.md | `share/docs/COMPILER_REVIEW.md` | Compiler bug/anti-pattern review (580 lines) |
| COMPILE_VERIFICATION.md | `share/docs/COMPILE_VERIFICATION.md` | Real firmware compile verification |
| hw-allocation-plan.md | `share/docs/hw-allocation-plan.md` | HW allocation design |
| RECODE_NAME_RESOLUTION_GAPS.md | `share/docs/RECODE_NAME_RESOLUTION_GAPS.md` | Name resolution gaps |

### 15.2 Project Website

**Repository:** `/home/pontes/loco-lang.github.io/`
**Framework:** Jekyll (GitHub Pages, cayman theme)
**Pages:** index, quickstart, install, language-reference, editor-setup, 404

### 15.3 README

**File:** `README.md` — Project overview

---

## 16. Build and Development Infrastructure

### 16.1 Cargo Workspace

**File:** `Cargo.toml`
**Members:** `loco-core`, `loco-cli`
**Resolver:** v3
**Edition:** 2024
**License:** MIT OR Apache-2.0

### 16.2 Key Dependencies

#### loco-core

| Dependency | Version | Purpose |
|-----------|---------|---------|
| `logos` | 0.16.1 | Lexer generation |
| `chumsky` | 0.13.0 | Parser combinators (features: pratt, either) |
| `bumpalo` | 3.20.3 | Arena allocation (features: collections) |
| `lasso` | 0.7.3 | String interning (features: multi-threaded) |
| `ariadne` | 0.6.0 | Diagnostic rendering |
| `slotmap` | 1.1.1 | Slot map storage |
| `smolvec` | 1.0.0 | Small vector optimization |
| `walkdir` | 2.5.0 | File discovery |
| `toml` | 0.8 | TOML parsing |
| `serde` | 1.0 | Serialization |

#### loco-cli

| Dependency | Version | Purpose |
|-----------|---------|---------|
| `clap` | 4.x | CLI argument parsing (features: derive) |
| `dialoguer` | 0.11 | Interactive prompts |
| `toml_edit` | 0.22 | TOML editing |
| `colored` | 2 | Terminal colors |
| `dirs` | 5 | OS config directories |

### 16.3 CI

**File:** `.github/workflows/ci.yml`
**Matrix:** ubuntu-latest, windows-latest, macos-latest × stable, nightly
**Steps:** Checkout → Install Rust → Build → Test → Clippy (-D warnings) → Format check
**Schedule:** Weekly Monday 06:00 UTC

### 16.4 Linting

**File:** `clippy.toml`
**File:** `loco-core/src/lib.rs` — `#![warn(clippy::pedantic)]` with selected `#![allow]`s

---

## 17. Important Design Decisions

### Compiler Pipeline

1. **HW allocation between HIR and optimization** — not during codegen. The allocate optimizer pass runs before the fixed-point loop, so pin-assigned constants are visible to const_fold and DCE.

2. **Typed ID pools, not indices** — `Id<T>` is a distinct type per pool, cross-kind mixups caught at compile time (`core/id.rs`, `core/id_vec.rs`, `core/id_map.rs`).

3. **Per-block expression pools** — `HirBlock` owns its own `IdVec<HirExpr>`, preventing cross-block ID aliasing. Inlining requires pool merge + ID rebase.

4. **No unification variables** — Type checking is bottom-up synthesis only, simplifying the implementation at the cost of not inferring types through compound expressions.

5. **Method calls deferred from name resolution to type checking** — Device method names are not resolved until the type checker knows the receiver type, avoiding a complex name-resolution pass for methods.

6. **Macro-generated DeviceMethod/IntrinsicCall** — The `device_methods!` macro (`semantic/ir/device_method.rs`) generates both from one table, preventing drift between the type-check and HIR representations.

7. **No module-level prelude injection** — `stdlib.rs` and `stdlib/*.rail` are entirely dead code. The real device-type system uses a hardcoded Rust table (`DEVICE_TYPES` in `builtins.rs`).

8. **Rendering is CLI-level** — `Session::compile()` covers parsing through lowering but not rendering. The CLI's `build` command calls rendering separately, matching the "6-stage pipeline" (not 7).

### Language Design

9. **Three namespaces** (type, value, state) — kept separate to avoid ambiguity. Each namespace has its own scope and resolution rules.

10. **Non-transitive imports** — A qualified path cannot continue through a `File` import into that file's own imports. Folder imports to arbitrary depth are unaffected.

11. **Shadowing permitted** — `let` rebinding shadows previous bindings, matching Rust's behavior.

12. **`pub` = cross-module visibility, not external entry point** — `pub` only governs import visibility. Only `route`, `automation`, `startup`, and event handlers are DCE roots.

13. **Device-bound loco stop/set_speed unsupported** — No EXRAIL explicit-cab opcodes (XSTOP/XSPEED) exist. SETLOCO+bare STOP/SPEED would be racy under concurrency.

### Implementation

14. **Cell<u32> over Arc<AtomicU32> for NodeIdGen** — Parsing is single-threaded, Cell is cheaper.

15. **Arena allocation via bumpalo** — All AST nodes bump-allocated, lifetime tied to `'prog`. No destructor tracking needed.

16. **No LSP** — Deferred. Editor diagnostics use the CLI's check command results, not a persistent language server.

17. **EX-Installer integration is patch-based** — Maintains a minimal source patch to add `--auto-config-dir`, rather than trying to work around the official tool's config-file deletion behavior.

---

## 18. Known Limitations and Intentionally Unsupported Features

### 18.1 Compiler Limitations

| Limitation | Impact | Priority |
|------------|--------|----------|
| No inlining | `optimizer/passes/inline.rs` is a dead stub; some optimizations not possible | P1 |
| No `follow`/loop support | Sequences always terminate with DONE; `FOLLOW` IR exists but never emitted | P1 |
| No block reservation | RESERVE/FREE/FREEALL IR exists but never emitted | P1 |
| No `loco.stop()`/`set_speed()` on device-bound locos | Compile error; no safe EXRAIL form exists | P1 |
| Actor state machines silently dropped | Parsed but never reach lowering | P2 |
| 16 of 22 EventTrigger variants unreachable | No Rail syntax to construct ONTIME/ONCLOCKTIME/ONBITMAP/etc. | P2 |
| Turntables unconstructable | IR supports DccTurntable/ExtTurntable but no DEVICE_TYPES entry | P2 |
| stdlib.rs and stdlib/*.rail are dead code | include_str!'d but never injected into compilation | P3 |
| No LSP | Editor support via CLI, not persistent server | P3 |
| No WebAssembly build | No WASM target configured | P3 |

### 18.2 Deferred Language Features

| Feature | Status | Notes |
|---------|--------|-------|
| For loops | No implementation | Nothing beyond parsing |
| Automation keyword | Partially implemented | Parsed as proc-kind, no distinct semantics |
| Layout blocks | No implementation | |
| Pin type expressions | Parsed but limited | No user-facing pin literal syntax |
| Float/string/char operations | Limited | Parsed but minimal lowering |
| Turntable positions | IR exists | No way to construct from Rail source |
| `for_children` visitor | Not shared | Most callers need custom recursion |

### 18.3 Removed/Obsoluted Components

| Component | Removal | Reason |
|-----------|---------|--------|
| `loco-core/tests/e2e/` | change-2026-0722-011 | Predated restructure, referenced deleted APIs, never wired |
| `stdlib.rs` + `stdlib/*.rail` (all constants) | Dead code | Superseded by hardcoded DEVICE_TYPES table; removal pending |
| `#[intrinsic(Name)]` attribute syntax | Removed (change-2026-0722-007) | Unused by all later compiler stages |
| Old E2E test directories | Deleted | `tests/{crashes,regression,snapshots,fixtures,exrail_fixtures,helpers}/` |

---

## 19. Cross-Component Relationships

```
                   ┌─────────────┐
                   │  Source      │
                   │  (.rail)     │
                   └──────┬──────┘
                          │
                   ┌──────▼──────┐
                   │  Lexer      │  parser/lexer.rs
                   │  (logos)    │
                   └──────┬──────┘
                          │ tokens
                   ┌──────▼──────┐
                   │  Parser     │  parser/combinator/*
                   │  (chumsky)  │
                   └──────┬──────┘
                          │ AST (arena-allocated, bumpalo)
                   ┌──────▼──────┐
                   │  Env::build │  semantic/env/*
                   │  (6-pass)   │  → FileModule, RibStack, DefStore
                   └──────┬──────┘
                          │ Env
                   ┌──────▼──────────┐
                   │  TypeChecker    │  semantic/check/typechecker.rs
                   │  → TcSnapshot   │  → uses compile_error types
                   └──────┬──────────┘
                          │ typed AST
                   ┌──────▼──────────┐
                   │  HirBuilder     │  semantic/check/builder.rs
                   │  → HirProgram   │  → DeviceMethod→IntrinsicCall
                   └──────┬──────────┘
                          │ HirProgram
                   ┌──────▼──────────────┐
                   │  HW Allocation      │  optimizer/passes/allocate.rs
                   │  → AllocationResult │  → uses codegen/hw/config + allocator
                   └──────┬──────────────┘
                          │ HirProgram + AllocationResult
                   ┌──────▼──────────┐
                   │  Optimizer      │  optimizer/driver.rs
                   │  fixed-point    │  passes: const_fold, specialize,
                   │  loop           │          inline(stub), dce
                   └──────┬──────────┘
                          │ optimized HirProgram
                   ┌──────▼──────────────┐
                   │  Lower to EXRAIL    │  codegen/lower/*
                   │  → ExrailProgram    │  sub-passes: -1(HAL), 0(defs), 1(seqs)
                   └──────┬──────────────┘
                          │ ExrailProgram
                   ┌──────▼──────────┐
                   │  C++ Renderer   │  codegen/render/*
                   │  myAutomation.h │  CLI-level (build command)
                   └─────────────────┘

Editor/tooling layer (external repos):
  tree-sitter-loco ──→ loco-neovim, loco-helix, loco-emacs, loco-zed
                    ──→ loco-vscode (via WASM), loco-vim (manual syntax)

Documentation layer:
  share/docs/* ──→ loco-lang.github.io (project website)
```

---

## 20. Complete List of Important Implementation Concepts

| # | Concept | Module | Key File | Status |
|---|---------|--------|----------|--------|
| 1 | Pipeline orchestration | `compile` | `compile.rs` | Implemented |
| 2 | Arena allocation | `parser` | `parser/mod.rs` (`ParseState`, `NodeId`) | Implemented |
| 3 | Typed ID pools (Id, IdVec, IdMap) | `core` | `id.rs`, `id_vec.rs`, `id_map.rs` | Implemented |
| 4 | Tokenization (logos) | `parser` | `parser/lexer.rs` | Implemented |
| 5 | Combinator parsing (chumsky) | `parser/combinator` | `program.rs`, `expr.rs`, etc. | Implemented |
| 6 | AST types | `parser` | `parser/ast.rs` | Implemented |
| 7 | Pretty printer | `parser/pretty` | `mod.rs`, `decl.rs`, `expr.rs`, `stmt.rs` | Implemented |
| 8 | String interner (lasso) | `shared` | `shared/interner.rs` | Implemented |
| 9 | Span types | `shared` | `shared/span.rs` | Implemented |
| 10 | Diagnostic types | `shared` | `shared/diagnostic.rs` | Implemented |
| 11 | Ariadne diagnostic rendering | `diagnostics` | `diagnostics.rs` | Implemented |
| 12 | Error types (CompileError, LowerError) | `error` | `error.rs` | Implemented |
| 13 | Pipeline error aggregation | `compile` | `compile.rs` (PipelineError) | Implemented |
| 14 | Module tree | `semantic/check` | `module_tree.rs` | Implemented |
| 15 | Namespace (type/value/state) | `semantic/check` | `namespace.rs` | Implemented |
| 16 | RibStack lexical scoping | `semantic/check` | `rib.rs` | Implemented |
| 17 | DefStore (two-phase definition storage) | `semantic/check` | `store.rs` | Implemented |
| 18 | Built-in device registration | `semantic/env` | `builtins.rs` | Implemented |
| 19 | Declaration pass | `semantic/env` | `declare.rs` | Implemented |
| 20 | Import resolution | `semantic/env` | `imports.rs` | Implemented |
| 21 | Cross-module name resolution | `semantic/check` | `resolve.rs` | Implemented |
| 22 | Type checking (bottom-up) | `semantic/check` | `typechecker.rs` | Implemented |
| 23 | TcSnapshot | `semantic/check` | `typechecker.rs` | Implemented |
| 24 | HIR builder | `semantic/check` | `builder.rs` | Implemented |
| 25 | Type system (Ty enum) | `semantic/ir` | `ty.rs` | Implemented |
| 26 | Device method system (macro-generated) | `semantic/ir` | `device_method.rs` | Implemented |
| 27 | Free intrinsic system (macro-generated) | `semantic/ir` | `free_intrinsic.rs` | Implemented |
| 28 | Value system (Value, IntrinsicCall) | `semantic/ir` | `value.rs` | Implemented |
| 29 | HirProgram, HirBlock, HirExpr | `semantic/ir` | `program.rs` | Implemented |
| 30 | Hardware config (TOML) | `codegen/hw` | `config.rs` | Implemented |
| 31 | Hardware allocator | `codegen/hw` | `allocator.rs` | Implemented |
| 32 | Allocation optimizer pass | `optimizer/passes` | `allocate.rs` | Implemented |
| 33 | Constant folding | `optimizer/passes` | `const_fold.rs` | Implemented |
| 34 | Specialization (monomorphization) | `optimizer/passes` | `specialize.rs` | Implemented |
| 35 | Inlining | `optimizer/passes` | `inline.rs` | **Stub** |
| 36 | Dead code elimination | `optimizer/passes` | `dce.rs` | Implemented |
| 37 | Shared walk utilities | `optimizer/passes` | `walk.rs` | Implemented |
| 38 | Fixed-point optimization driver | `optimizer` | `driver.rs` | Implemented |
| 39 | EXRAIL IR | `codegen` | `ir.rs` | Implemented |
| 40 | HAL lowering | `codegen/lower` | `hal.rs` | Implemented |
| 41 | Device definition lowering | `codegen/lower` | `device.rs` | Implemented |
| 42 | Event handler lowering | `codegen/lower` | `events.rs` | Implemented |
| 43 | Expression lowering (IntrinsicCall→EXRAIL) | `codegen/lower` | `expr.rs` | Implemented |
| 44 | Sequence lowering | `codegen/lower` | `sequence.rs` | Implemented |
| 45 | Lowering context (LowerCtx) | `codegen/lower` | `ctx.rs` | Implemented |
| 46 | C++ rendering (myAutomation.h) | `codegen/render` | `mod.rs` | Implemented |
| 47 | Device definition rendering | `codegen/render` | `definitions.rs` | Implemented |
| 48 | Statement rendering | `codegen/render` | `statements.rs` | Implemented |
| 49 | Event rendering | `codegen/render` | `events.rs` | Implemented |
| 50 | C string escaping | `codegen/render` | `escape.rs` | Implemented |
| 51 | Type range enforcement | `codegen` | `types.rs` | Implemented |
| 52 | CLI init command | `loco-cli/commands` | `init.rs` | Implemented |
| 53 | CLI check command | `loco-cli/commands` | `check.rs` | Implemented |
| 54 | CLI build command | `loco-cli/commands` | `build.rs` | Implemented |
| 55 | CLI config command | `loco-cli/commands` | `config.rs` | Implemented |
| 56 | CLI install command | `loco-cli/commands` | `install.rs` | Implemented |
| 57 | EX-Installer patch | `share/ex-installer-patch` | `auto-select-config.patch` | Implemented |
| 58 | Compile verification script | `share/scripts` | `verify-exrail-compiles.sh` | Implemented |
| 59 | Tree-sitter grammar | `tree-sitter-loco/` | `grammar.js` | Implemented |
| 60 | Tree-sitter queries (highlights, folds, etc.) | `tree-sitter-loco/queries` | `*.scm` | Implemented |
| 61 | VS Code extension | `loco-vscode/` | `extension.ts` | Implemented |
| 62 | Neovim plugin | `loco-neovim/` | queries + README | Implemented |
| 63 | Vim plugin | `loco-vim/` | `syntax/loco.vim` | Implemented |
| 64 | Helix config | `loco-helix/` | `languages.toml` | Implemented |
| 65 | Zed extension | `loco-zed/` | `extension.toml` | Implemented |
| 66 | Emacs integration | `loco-emacs/` | `loco-ts-mode.el` | Implemented |
| 67 | Project website | `loco-lang.github.io/` | Jekyll site | Implemented |
| 68 | Traceability system | `share/traceability/` | report-to-code.yaml etc. | Implemented |
| 69 | CI pipeline | `.github/` | `workflows/ci.yml` | Implemented |
| 70 | Test utilities | `unit.rs` | `unit.rs` | Implemented |
