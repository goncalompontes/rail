# Research Log

## Phase 0 — Deep Research

### Tools Used
- fdx-tree, fdx-ls — project structure mapping
- fdx-read (prototype/deep mode) — source code analysis for all recode pipeline files
- fdx-git log -n 30 — recent change history
- codebase-state — tech stack snapshot (STACK.md, ARCHITECTURE.md)
- repo-memory — prior lessons search (no recode-related entries found)
- load-rules — governance rules (rules directory not found)
- sequentialThinking — problem analysis

Notes:
- fdx-outline returned empty (no src/ directory — it's a workspace with rail-core/ and railc/)
- websearch not used (not needed for codebase internal audit)
- context7 not used (not needed for codebase internal audit)

### Project Structure

rail-core/src/ — compiler library (89 source files)
├── ast.rs (811 lines) — arena-allocated AST (bumpalo)
├── lexer.rs (582 lines) — logos-based tokenizer
├── parser/ (14 files) — chumsky combinator parsers
├── semantic/ (13 files) — OLD pipeline: resolution, type checking, HIR, MIR
├── optimizer/ (10+6 passes) — OLD MIR optimizer
├── codegen/ (7 files) — OLD EXRAIL codegen
├── recode/ (29 files) — NEW recode pipeline
│   ├── env.rs (996 lines) — Env, DEVICE_TYPES, diagnostic helpers
│   ├── hir.rs (1348 lines) — HIR definitions (HirProgram, HirProc, HirBlock, HirExpr, Value)
│   ├── resolve.rs (340 lines) — Name resolution with RibStack
│   ├── typechecker.rs (684 lines) — Type checker with TcSnapshot
│   ├── ty.rs (195 lines) — Types, device definitions
│   ├── store.rs (201 lines) — DefStore (central definition storage)
│   ├── error.rs (228 lines) — CompileError, LowerError, ResolvedKind
│   ├── ctx.rs (196 lines) — ModuleCtx for per-module type checking
│   ├── module_tree.rs (33 lines) — ModuleKind (File/Folder)
│   ├── namespace.rs (249 lines) — Namespace with types, procs, imports
│   ├── rib.rs (92 lines) — Rib/RibStack scope management
│   ├── optimizer.rs (149 lines) — HIR optimizer fixpoint loop
│   ├── const_fold.rs (745 lines, OLD) — Old const_fold implementation
│   ├── id_vec.rs (265 lines) — Type-safe IdVec
│   ├── passes/
│   │   ├── dce.rs (264 lines) — Dead code elimination
│   │   ├── const_fold.rs (214 lines, NEW) — New const_fold pass
│   │   ├── inline.rs (818 lines) — Inlining pass
│   │   ├── specialize.rs (326 lines) — Monomorphization specialization
│   │   └── allocate.rs (413 lines) — HW pin allocation
│   └── exrail/
│       ├── ir.rs (467 lines) — ExrailProgram IR types
│       ├── lower.rs (1030 lines) — HIR→EXRAIL lowering
│       ├── render.rs (802 lines) — EXRAIL→C++ rendering
│       └── types.rs (137 lines) — Checked newtypes
├── diagnostic.rs (65 lines) — Bridge diagnostic types
├── lib.rs (60 lines) — Crate root
└── tests/ — Integration tests

railc/src/ — CLI binary (3 files)
├── main.rs — Uses old semantic::Session::compile()
├── lib.rs — Stub
└── render.rs — Diagnostic rendering via ariadne

### Finding 1: Parser Completeness & Error Recovery

Status: Partial — needs closer review of individual parsers.

- 14 parser files covering: actor, automation, binding, composite, expr, import, proc, program, route, startup, stmt, types, util, mod
- Lexer uses `Token::Error` for unrecognized characters — recovery at token level
- `lex_with_errors()` returns errors for Token::Error
- Chumsky supports `recover(...)` combinator for parser recovery — need to check if individual parsers use it
- No parser self-tests visible (integration tests in tests/ directory)

### Finding 2: Name Resolution Bugs & Coverage

Status: CONCERNING — limited tests, potentially incomplete.

- recode/resolve.rs: 340 lines with just Resolve struct definition
- Uses RibStack with 3 namespaces (type/value/state)
- No `impl Resolve` methods visible on Resolve struct
- Old semantic/resolution.rs has the working resolution — recode version may be incomplete
- No dedicated resolve tests in recode/
- namespace.rs (249 lines) defines Namespace with types, procs, imports maps
- Import resolution uses resolve_imports with visibility checks

### Finding 3: Type Checker Bugs & Coverage

Status: Moderate — good error coverage but integration untested.

- TypeChecker (684 lines) with 19 CompileErrorKind variants
- TcSnapshot produces (NodeId→Ty) and (NodeId→ResolvedKind) maps
- CompileError: TypeMismatch, BinaryOpType, UnaryOpType, IfCondNotBool, IfBranchMismatch, CallArgCount, CallArgType, NotCallable, UnknownTypeName, UnresolvedName, FieldAccessOnNonComposite, FieldNotFound, InitArgCount, InitArgType, MethodNotFound, BindingTypeAnnotationMismatch, ReturnTypeMismatch, DuplicateFieldName
- Missing error variants: possible missing range check errors, missing overflow errors

### Finding 4: Diagnostic Completeness & Coverage

Status: Moderate — bridge exists but error path may lose information.

- error.rs: CompileError + LowerError
- Reuses crate::diagnostic::Diagnostic for display (span + message + notes)
- LowerError has 6 variants: UnloweredDevice, UnresolvedDevice, UnlowerableExpression, SequenceIdOverflow, FieldError, NotYetSupported
- Resolution errors not separated into their own RecodeError type — uses generic approach
- No structured error codes or error severity levels

### Finding 5: HIR Lowering Bugs & Coverage

Status: Good — HirBuilder produces complete HirProgram. Some gaps.

- HirBuilder (hir.rs, 1348 lines) constructs HirProgram from TcSnapshot
- HIR uses flat expression pool per block pattern (self-contained blocks)
- HirExprKind: Const, BindRef, Call, IntrinsicCall, FieldAccess, MakeComposite, Binary, Unary, If, Block
- CallGraph construction with roots for externally-reachable procs
- InitBody handling for top-level device instantiation
- No tests for HirBuilder itself (tests exist for passes and store)

### Finding 6: Optimization Passes

Status: INCOMPLETE — specialize pass has TODO comments for missing functionality.

- Fixpoint loop: allocate → const_fold → specialize → inline → dce
- All passes return bool (changed flag) for fixpoint detection
- **CRITICAL**: specialize.rs contains explicit TODO comments:
  > "What's missing: 1) specialization of the proc body works but we don't actually save it in the proc storage 2) we need to create an Id for it 3) add it to the HirProgram storage 4) create a ProcDef (clone and modify original) in the DefStore 5) lookup MonoKey in the cache so we don't do duplicate work 6) create substitute_proc_* functions that handle the substitution of the calls with the specialized version"
  This means monomorphization specialization is NOT yet functional.
- **DUPLICATION**: Two const_fold implementations exist:
  1. recode/const_fold.rs (745 lines) — old style, standalone entry point
  2. recode/passes/const_fold.rs (214 lines) — new pass style, returns `changed: bool`
  Both target the same HirProgram type. This is dead code duplication.
- DCE tests exist (3 test functions in dce.rs)
- Inline tests exist (7 test functions in inline.rs)
- Allocate tests exist (4 test functions in allocate.rs)
- No integration tests that run the full pass pipeline

### Finding 7: EXRAIL Lowering Bugs & Coverage

Status: Good structure, limited test coverage.

- lower.rs (1030 lines): Multi-pass lowering (HAL → init bodies → procs → startup)
- LowerCtx with ID maps for turnouts, signals, locos, sequences
- `lower_to_exrail()` returns Result<ExrailProgram, Vec<LowerError>>
- Field extraction functions: extract_vpin, extract_dcc_addr, extract_dcc_subaddr, extract_angle, extract_loco_id, extract_string, parse_profile, eval_int_i64
- Proper error handling for each extraction
- No dedicated lower tests visible

### Finding 8: EXRAIL IR Coverage

Status: Good — comprehensive IR coverage.

- ExrailProgram with items: HalIgnoreDefaults, Hal, Definition, Sequence, EventHandler
- ExrailDefinition: 12 variants (Turnout, PinTurnout, ServoTurnout, VirtualTurnout, Signal, DccSignal, ServoSignal, Roster, DccTurntable, ExtTurntable, AddTurntablePosition)
- ExrailSequence: Sequence, Route, Automation
- ExrailStmt: 18 variant groups (Turnout, Signal, Loco, ExplicitLoco, Function, RemoteLoco, Pin, Timing, Wait, ControlFlow, TrackPower, BlockManagement, Stash, Route, Consist, Output, Dcc, Sound, Lcc, If)
- IfCondition: 24 condition variants
- EventTrigger: 23 trigger variants
- render.rs (802 lines): Full C++ header rendering
- Newtypes with range checking: SequenceId (1-32767), VPin, DccAddress, DccSubaddr, ServoAngle, LocoId, etc.
- RandomPct with 1-100 validation

### Finding 9: Recoded Pipeline Full Data Flow

Status: COMPONENTS EXIST BUT NO INTEGRATION — critical gap.

Pipeline components in recode/:
1. Parsing → uses existing parser/ (old parser, reused)
2. Name resolution → recode/resolve.rs (possibly incomplete)
3. Type checking → recode/typechecker.rs → TcSnapshot
4. HIR construction → recode/hir.rs → HirProgram
5. Optimization → recode/optimizer.rs → passes loop
6. EXRAIL lowering → recode/exrail/lower.rs → ExrailProgram
7. Rendering → recode/exrail/render.rs → C++ header

**CRITICAL FINDING**: There is NO orchestration entry point or `pub fn compile()` that runs the full recode pipeline end-to-end. The old pipeline is driven by `semantic::Session::compile()` in `railc/src/main.rs`. The recode pipeline modules are all defined but there is no equivalent `RecodeSession::compile()` or similar orchestrator.

The CLI (railc) only uses the old pipeline. The recode pipeline is structurally complete at the module level but not wired together.

### Finding 10: Additional Issues

1. **Two const_fold implementations** — `recode/const_fold.rs` (745 lines, standalone) and `recode/passes/const_fold.rs` (214 lines, pass-style). The standalone version is likely dead code since optimizer.rs calls `passes::const_fold::apply()`.

2. **specialize pass not functional** — The TODO comments explicitly state the specialization body is computed but not saved.

3. **No end-to-end tests for recode** — Tests exist for individual passes (DCE, inline, allocate) and the store, but no integration tests compile a Rail program through the full recode pipeline.

4. **defensive debug assertions** — IdVec uses `#[cfg(debug_assertions)] pub assigned: bool` — slot-usage guards only active in debug builds.

5. **Pipeline gap between old and new** — The old pipeline (semantic/) works end-to-end and is used by the CLI. The recode pipeline is a parallel implementation that is structurally richer (flat expression pools, proper intrinsic calls, better error types) but not integrated.

6. **Compiler warnings from recode** — There may be dead code warnings from the old const_fold.rs and unused imports.

7. **HW allocation error handling** — AllocateResult carries a `Vec<String>` for errors — string-based errors instead of structured error types.

8. **No MIR in recode** — The recode pipeline goes directly from HIR to EXRAIL, skipping the MIR intermediate representation that the old pipeline uses. This is a design choice but means optimization that depends on CFG structure (e.g., MIR-level analyses) is not available in recode.

## Research Summary

### Findings
- The recode pipeline has all structural components but NO end-to-end orchestration
- The specialize/monomorphization pass has explicit TODO comments indicating it is NOT functional
- Two const_fold implementations exist — one is likely dead code
- Good error type coverage for type checking (19 CompileErrorKind variants) and lowering (6 LowerError variants)
- Limited test coverage: individual pass tests exist, no integration tests for the full pipeline
- The EXRAIL IR is comprehensive (50+ command variants, 24 condition variants, 23 event triggers)

### Risks
- HIGH: specialize pass does not actually save specialized procedures — monomorphization is broken
- HIGH: No end-to-end pipeline integration — recode components can't be run as a complete compiler pipeline
- MEDIUM: Dead code from duplicated const_fold may cause confusion or maintenance issues
- MEDIUM: Limited test coverage for type checker, resolver, and HIR builder
- LOW: String-based errors in HW allocation (AllocateResult::errors: Vec<String>)
- LOW: Debug-only guards for IdVec slot validation

### Constraints
- The recode pipeline must match or improve on the old pipeline's output quality
- Existing test suite (252+ tests) must continue to pass
- CLion/IDE must be usable for Rust analysis
- The compiler targets DCC-EX EXRAIL semantics — no divergence from DCC-EX behavior
