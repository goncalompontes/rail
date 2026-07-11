# rail-core API Reference

## Top-Level Entry Point

### `compile` — Compilation session

The main entry point for compiling Rail programs.

#### `RecodeSession`

Stateless compilation session. Create one per compilation.

```rust
use rail_core::compile::{RecodeSession, RecodeOutput, RecodeError};
use rail_core::codegen::hw::config::HardwareConfig;
use bumpalo::Bump;
use std::path::Path;

let session = RecodeSession::new();
let arena = Bump::new();
let hw_config = HardwareConfig::parse(toml_str).unwrap();

match session.compile(Path::new("my-project"), &hw_config, &arena) {
    Ok(output) => { /* use output */ }
    Err(err) => { /* handle error */ }
}
```

| Item | Description |
|------|-------------|
| `RecodeSession::new() -> Self` | Create a new compilation session |
| `RecodeSession::compile(&self, source_dir: &Path, hw_config: &HardwareConfig, arena: &Bump) -> Result<RecodeOutput, RecodeError>` | Run the full compilation pipeline |

#### `RecodeOutput`

The result of a successful compilation.

| Field | Type | Description |
|-------|------|-------------|
| `env` | `Env` | Module environment with resolved definitions |
| `tc_snapshot` | `TcSnapshot` | Type checker results (node-to-type and name-to-resolution maps) |
| `hir` | `HirProgram` | Optimized HIR program |
| `allocation` | `AllocateResult` | Hardware VPIN assignments per device |
| `exrail` | `ExrailProgram` | Final EXRAIL program ready for rendering |

#### `RecodeError`

Compilation error with three variants:

| Variant | Description |
|---------|-------------|
| `Diagnostics(Vec<Diagnostic>)` | Parsing and name resolution errors |
| `CompileErrors(Vec<CompileError>)` | Type checking errors |
| `LowerErrors(Vec<LowerError>)` | EXRAIL lowering errors |

---

## Module Structure

### `core` — Foundational types

Type-safe indexed collections used throughout the compiler.

| Symbol | Description |
|--------|-------------|
| `Id<T>` | Type-safe index into an `IdVec<T>`. Zero-cost — wraps a `usize` with a phantom type parameter |
| `IdVec<T>` | Dense, indexable vector. Push returns an `Id<T>`. Used for expression pools, definition stores |
| `IdMap<K, V>` | Map indexed by `Id<K>`. Type-safe: the key type parameter prevents indexing with the wrong ID |

### `parser` — Parsing infrastructure

Tokenizes and parses Rail source into an arena-allocated AST.

| Module | Description |
|--------|-------------|
| `parser::lexer` | Logos-based tokenizer — recognizes keywords, operators, literals, identifiers |
| `parser::ast` | Arena-allocated AST types — expressions, statements, type annotations, definitions |
| `parser::combinator` | Chumsky-based parser combinators (14 submodules covering actors, automation, bindings, composites, expressions, imports, procedures, programs, routes, startup, statements, types) |
| `parser::pretty` | AST pretty printer — `decl`, `expr`, `stmt` submodules |

### `shared` — Shared utilities

| Symbol | Description |
|--------|-------------|
| `shared::interner` | Global string interner based on `lasso`. Use `Spur` (interned string handle) instead of `&str` throughout the IR |
| `shared::diagnostic` | `Diagnostic` type with severity, message, source span, and notes |

### `semantic` — Front-end analysis

Environment building, name resolution, type checking, and HIR construction.

#### Environment and IR types

| Module | Description |
|--------|-------------|
| `semantic::env::Env` | Module environment — owns the definition store, module tree, and builtin device types |
| `semantic::ir::ty` | Type system — `Ty` enum (Bool, Int, Float, Char, String, Proc, Composite, Device), `DeviceDef`, `ProcDef`, `CompDef` |
| `semantic::ir::program` | HIR program structures — `HirProgram`, `HirBlock`, `HirStmt`, `HirExpr` |
| `semantic::ir::value` | Compile-time values — `Value` enum (Int, Bool, Float, String, Char, Unit, Proc, Composite, Device), `IntrinsicCall` |

#### Type checking

| Module | Description |
|--------|-------------|
| `semantic::check::resolve` | Two-phase name resolution — walks modules, resolves names to `DefId`s |
| `semantic::check::typechecker` | `TypeChecker` — type inference engine that produces `TcSnapshot` |
| `semantic::check::builder` | `HirBuilder` — constructs HIR from the typed AST using `TcSnapshot` |
| `semantic::check::store` | `DefStore` — stores all definitions (procedures, composites, bindings, parameters) |
| `semantic::check::namespace` | Namespace management — `Namespace` and `DefId` types for organizing definitions |
| `semantic::check::rib` | `RibStack` — scope management with per-namespace rib structures for lexical scoping |
| `semantic::check::module_tree` | Module tree — `FileModule`, `FolderModule` for organizing source files |

### `optimizer` — Middle-end optimization

Fixpoint optimization loop that runs passes until no further changes occur.

#### Driver

| Symbol | Description |
|--------|-------------|
| `optimizer::driver::Optimizer` | Owns the `HirProgram` and drives the fixpoint loop. `Optimizer::new(program)`, `optimizer.optimize()`, `optimizer.into_program()` |

#### Passes

| Pass | Description |
|------|-------------|
| `passes::const_fold` | Constant folding — evaluates constant expressions at compile time |
| `passes::dce` | Dead code elimination — removes unused bindings and unreachable code |
| `passes::inline` | Procedure inlining — placeholder pass (identity, returns `false`) |
| `passes::specialize` | Monomorphization specialization — specializes generic procedures with concrete type arguments |
| `passes::allocate` | HW allocation — replaces device MakeComposite pin arguments with concrete VPIN constants |

### `codegen` — Back-end code generation

EXRAIL lowering, C++ rendering, and hardware configuration.

#### EXRAIL IR

| Symbol | Description |
|--------|-------------|
| `codegen::ir` | EXRAIL IR types — `ExrailProgram`, `ExrailItem`, `ExrailDefinition`, `ExrailSequence`, `ExrailStmt` (30+ statement variants covering turnouts, signals, locos, pins, timing, control flow, DCC, sound, LCC, and more) |
| `codegen::types` | Checked newtypes — `SequenceId` (1–32767), `VPin`, `TurnoutId`, `SignalId`, `SensorId`, `DccAddress`, `ServoAngle`, `DelayMs`, `RandomPct` (1–100) |

#### Lowering and rendering

| Symbol | Description |
|--------|-------------|
| `codegen::lower` | `HirProgram::lower_to_exrail()` — lowers optimized HIR to EXRAIL instructions. Returns `Result<ExrailProgram, Vec<LowerError>>` |
| `codegen::render` | `ExrailProgram::write_to_file(path)` and `ExrailProgram::write(&mut impl Write)` — render EXRAIL to C++ header with `#ifndef` guard, HAL declarations, definitions, sequences, and event handlers |

#### Hardware configuration

| Module | Description |
|--------|-------------|
| `codegen::hw::config` | TOML-based hardware configuration — `HardwareConfig`, `BoardType`, `BoardInstance`, `PinKind`, `PinCapabilities`, `AddressRange` |
| `codegen::hw::allocator` | VPIN allocation — `allocate(&HardwareConfig) -> AllocationResult`. Assigns board instances to I2C addresses and manages VPIN offsets |

### `error` — Error types

| Symbol | Description |
|--------|-------------|
| `CompileError` | Type error with `CompileErrorKind` (28 variants), `SimpleSpan`, and notes |
| `LowerError` | Lowering error with `LowerErrorKind` (7 variants), `SimpleSpan`, and notes |
| `SpurPath` | A resolved path — `Vec<Spur>` with `Display` implementation for error messages |
| `ResolvedKind` | What a path/method/field expression resolved to — `ProcRef`, `BindRef`, `FieldAccess`, `MethodCall`, `DeviceMethodCall` |

### `stdlib` — Standard library

Embedded Rail source files that define the language's built-in types and devices.

| File | Contents |
|------|----------|
| `prelude.rail` | Built-in procedures (pin I/O, timing, track power, control flow, DCC) |
| `turnout.rail` | Turnout device type definition |
| `signal.rail` | Signal device type definition |
| `sensor.rail` | Sensor device type definition |
| `loco.rail` | Locomotive device type definition |

### `compile` — see [Top-Level Entry Point](#top-level-entry-point)
