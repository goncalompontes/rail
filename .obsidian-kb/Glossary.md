# Glossary

## A

**Actor**
A state machine definition inside a [[RailLanguage#Composite Definitions|composite]]. Parsed but not yet type-checked or lowered. See [[KnownIssues]].

**Arena**
A bump allocator (`bumpalo::Bump`) that allocates all [[AST]] nodes. See [[MemoryManagement]].

**AST (Abstract Syntax Tree)**
The tree representation of parsed Rail source code. Arena-allocated, generic over span type. See [[AST]].

**Automation**
A named sequence that runs continuously (loops) in EXRAIL. Represented as `ProcKind::Automation` in Rail. See [[EXRAIL]].

## B

**BindDef**
A wrapper around `Ty` representing a binding definition in the [[DefStore]]. Created during name resolution for every `let` binding and proc parameter.

**Block**
A sequence of statements with an optional tail expression. Fundamental scoping unit in both [[AST]] and [[HIR]].

**Board Type**
Hardware configuration model for an I/O board (e.g., MCP23017). Defined in [[HardwareConfig#Data Model]].

## C

**CommandStation (DCC-EX)**
The open-source DCC command station firmware that hosts the EXRAIL bytecode VM. See [[RuntimeBehaviour]].

**CompDef**
A user-defined composite type definition stored in [[DefStore]].

**CompileError**
Type-checking error with 16 variants. See [[ErrorModel#CompileError]].

**Composite**
A user-defined struct type with named fields and methods. See [[RailLanguage#Composite Definitions]].

**Condition**
A boolean-returning device method (e.g., `is_closed()`, `is_active()`). Has type `Ty::Condition` in the type system.

## D

**DCC (Digital Command Control)**
The industry-standard digital protocol for model railroad control. DCC-EX generates DCC signals on the track.

**DCE (Dead Code Elimination)**
An optimization pass that removes unused expressions and unreachable code. See [[DeadCodeElimination]].

**DefStore**
The central registry for all typed definitions (comps, procs, binds, devices). See [[DefStore]].

**Device**
A built-in type (turnout, signal, sensor, loco, roster) with predefined methods and pin requirements. See [[NameResolution#Built-in Device Types]].

**DeviceDef**
A device type definition stored in [[DefStore]]. Includes kind, fields, methods, and pin requirements.

**Diagnostic**
A lightweight error type carrying span, message, and notes. Used during parsing and name resolution. See [[ErrorModel#Diagnostic]].

## E

**Env**
The resolved module environment produced by [[NameResolution|Env::build()]]. Contains the module tree, [[DefStore]], and arena reference.

**EXRAIL**
The DCC-EX CommandStation macro language and bytecode VM that serves as Rail's compilation target. See [[EXRAIL]].

**ExprKind**
[[AST]] enum variant for expression types: literal, path, block, field access, call, method call, binary, unary, if, paren.

## H

**HardwareConfig**
TOML-based configuration for board types and instances. Drives [[HardwareAllocation]].

**HIR (High-Level Intermediate Representation)**
The typed IR produced by [[HirBuilder]]. Uses [[IdSystem]]-based pools. See [[HirBuilder#HirProgram]].

**HirBuilder**
The pipeline stage that transforms type-checked AST into HIR. See [[HirBuilder]].

## I

**Id\<T\>**
A `PhantomData<fn() -> T>`-tagged `usize` providing type-safe handles. See [[IdSystem]].

**IdMap\<K,V\>**
A `Vec<Option<V>>` indexed by `Id<K>`. See [[IdSystem]].

**IdVec\<T\>**
A two-phase slot vector for typed ID-based storage. See [[IdSystem]].

**Import Resolution**
The sub-pass within [[NameResolution]] that resolves module import paths. See `imports.rs`.

**InitBody**
A tree of `MakeComposite` expressions representing device constructor calls. Walked by [[HardwareAllocation]].

**IntrinsicCall**
An enum of device-specific operations (turnout throw/close, signal red/green/amber, loco forward/reverse, etc.) that map directly to EXRAIL commands. See [[Semantic/IntrinsicCall]].

## L

**LowerError**
EXRAIL lowering error with 7 variants. See [[ErrorModel#LowerError]].

**Lowering**
The pipeline stage that translates HIR to EXRAIL IR. See [[Codegen/Lowering]].

## M

**Module**
A `.rail` file. Each file is parsed into a `Program` and resolved independently, then linked via imports.

**ModuleTree**
The tree of modules discovered during [[NameResolution]]. Each module is either a `File` or `Folder`.

## N

**NodeId**
A unique `u32` identifier assigned to every AST node. Used as a key in side tables during [[NameResolution]] and [[TypeChecker|type checking]].

**Namespace**
Per-module registry for types, procs, and imports. Each module has its own namespace — no global namespace.

## P

**PipelineError**
Sum type of all three pipeline error kinds: `Diagnostics`, `CompileErrors`, `LowerErrors`. See [[ErrorModel]].

**PinKind**
Enum of hardware pin capabilities: `DigitalIn`, `DigitalOut`, `PWM`, `AnalogIn`, `AnalogOut`.

## S-Z

**Specialization**
An optimization pass that creates monomorphized copies of procs called with constant arguments. See [[Optimizer/Specialization]].

**Spur**
An interned string handle from the `lasso` crate. O(1) comparison, 8 bytes. See [[Core/StringInterner]].

**Startup**
A top-level block that runs once at boot. Lowered to `SEQUENCE(0)` in EXRAIL.

**TcSnapshot**
The [[Semantic/TypeChecker]] output: `HashMap<NodeId, Ty>` + `HashMap<NodeId, ResolvedKind>`. Records inferred types and resolutions for every expression.

**TypeChecker**
The bottom-up type inference engine. See [[Semantic/TypeChecker]].

**UnallocatedPin**
A sentinel value (`Value::UnallocatedPin`) placed during HIR construction for device `pin` fields. Replaced with `Value::Int(vpin)` during [[HardwareAllocation]].

**Visibility**
Access control for module items: `Public` or `Private`. Currently, `Private` is not enforced for wildcard imports or qualified paths — see [[KnownIssues]].

**VPin (Virtual Pin)**
A 16-bit unsigned integer (0–65535) representing a hardware pin in EXRAIL. Assigned by [[HardwareAllocation]].

**Wiring Report**
A human-readable text file (`wiring_report.txt`) generated during `build` that summarizes device-to-pin assignments.

**Workspace**
The Cargo workspace containing `loco-core` and `loco-cli`. See [[BuildSystem]].

## R

**ResolvedKind**
An enum stored in [[Semantic/TypeChecker|TcSnapshot.resolved]] recording what each name resolved to: `ProcRef`, `BindRef`, `FieldAccess`, `MethodCall`, `DeviceMethodCall`. See [[ErrorModel]].

**RibStack**
A scope management data structure: `Vec<Rib<T>>`. Each `Rib` is a `HashMap<Spur, T>`. Lookup walks from innermost to outermost. See [[Semantic/RibStack]].

**Route**
A named EXRAIL sequence with a description, visible in WiThrottle menus. Represented as `ProcKind::Route`.

## S

**Session**
The stateless compilation orchestrator. Created per compilation. See [[Pipeline#Session::compile|Session::compile()]].

**SimpleSpan**
A `{ start: usize, end: usize }` byte-offset pair representing a source region. Used pervasively for error reporting.




