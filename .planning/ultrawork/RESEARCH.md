# Research Log

## Phase 0 — Deep Research

### Tools Used
- fdx-tree — project structure mapping
- glob — all .md files inventory
- fdx-git log -n 10 — recent change history
- codebase-state — tech stack snapshot
- fdx-read — source code analysis

Notes:
- websearch skipped: not needed for internal codebase audit
- context7 skipped: not needed for internal codebase audit

### Project Root Files (clutter to clean up)

| File | Status | Action |
|------|--------|--------|
| session_ses_12a920c7affeo2pwRuS0XVUn2Y_FULL.md | Temporary session dump | DELETE |
| session_ses_12a920c7affeo2pwRuS0XVUn2Y_SUMMARY.md | Temporary session dump | DELETE |
| semantics_original_exact.md | Superseded by docs/ | DELETE or merge |
| semantics_original_final.md | Superseded by docs/ | DELETE or merge |
| STATE.md | Duplicate of .planning/STATE.md | DELETE |
| fix_pretty2.py | Temporary script | DELETE |
| CLAUDE.md | Config file | KEEP |
| AGENTS.md | Config file | KEEP |
| .mise.toml | Config file | KEEP |
| opencode.json | Config file | KEEP |
| rust-toolchain.toml | Config file | KEEP |
| clippy.toml | Config file | KEEP |
| Cargo.toml | Build file | KEEP |
| Cargo.lock | Build file | KEEP |
| .gitignore | Config file | KEEP |
| .cartog.toml | Config file | KEEP |
| .obsidian-kb.toml | Config file | KEEP |

### Documentation Files Inventory

| Path | Description | Status |
|------|-------------|--------|
| README.md | Project overview | KEEP (top-level) |
| CONTRIBUTING.md | Contributing guide | KEEP |
| SECURITY.md | Security policy | KEEP |
| LICENSE-APACHE / LICENSE-MIT | Licenses | KEEP |
| docs/RAIL_SYNTAX.md | Language grammar | KEEP |
| docs/grammar.md | Grammar (possibly duplicate) | CONSOLIDATE with RAIL_SYNTAX.md |
| docs/RECODE_NAME_RESOLUTION_GAPS.md | Research artifact | MERGE into architecture or DELETE |
| docs/hw-allocation-plan.md | Research artifact | MERGE into docs or DELETE |
| research/cs-structure-map.md | Research | MOVE to docs/ or DELETE |
| research/ex-controller-integration.md | Research | MOVE to docs/ or DELETE |
| research/exrail-quirks.md | Research | MOVE to docs/ or DELETE |
| research/exrail-runtime.md | Research | MOVE to docs/ or DELETE |
| research/exrail-spec.md | EXRAIL spec | KEEP, move to docs/ |
| research/exrail-syntax-notes.md | Research | MERGE with exrail-spec.md |
| proposals/loco-context-design.md | Design proposal | KEEP, move to docs/ |
| .open-memory/semantics.md | Memory vault | KEEP |
| tools/fuzz/README.md | Tool doc | KEEP |

### Recode Module Current Structure (30 files)

```
recode/
├── compile.rs          (~300 lines) — RecodeSession orchestrator
├── env.rs              (~996 lines) — Env, DEVICE_TYPES, builtins, diagnostics, tests
├── error.rs            (~228 lines) — CompileError, LowerError, ResolvedKind, SpurPath
├── hir.rs              (~1348 lines) — IdMap, HirProgram, HirProc, HirBlock, HirExpr, 
│                                        Value, IntrinsicCall, InitBody, CallGraph, HirBuilder
├── resolve.rs          (~340 lines) — Name resolution (Resolve struct)
├── typechecker.rs      (~684 lines) — Type checking (TypeChecker, TcSnapshot, ModuleCtx)
├── optimizer.rs        (~37 lines) — Optimizer struct + fixpoint loop
├── ctx.rs              (~196 lines) — ModuleCtx
├── module_tree.rs      (~33 lines) — ModuleKind (File/Folder)
├── namespace.rs        (~249 lines) — Namespace (types, procs, imports)
├── rib.rs              (~92 lines) — Rib, RibStack
├── store.rs            (~201 lines) — DefStore
├── ty.rs               (~195 lines) — Ty, DeviceDef, ProcDef, CompDef, etc.
├── id_vec.rs           (~265 lines) — Id<T>, IdVec<T>, Slot<T> (IdMap also in hir.rs!)
├── mod.rs              (~18 lines) — Module declarations
├── passes/             (folder, 6 files) — Optimization passes
│   ├── mod.rs
│   ├── allocate.rs
│   ├── const_fold.rs
│   ├── dce.rs
│   ├── inline.rs
│   └── specialize.rs
├── exrail/             (folder, 5 files) — EXRAIL codegen
│   ├── mod.rs
│   ├── ir.rs
│   ├── lower.rs
│   ├── render.rs
│   └── types.rs
└── hw/                 (folder, 3 files) — Hardware config
    ├── mod.rs
    ├── allocator.rs
    └── config.rs
```

### Key Observations for Recode Restructure

1. **hir.rs (1348 lines)** is the largest file — contains IdMap, program-level HIR types, expression-level HIR types, HirBuilder, and CallGraph construction. Should be split.
2. **id_vec.rs** contains both `Id<T>` and `IdVec<T>` — user wants these separated into their own module folder.
3. **IdMap** is defined in `hir.rs` (lines 32-106) — should move to core/ with IdVec.
4. **env.rs (996 lines)** is the second largest — contains Env struct, built-in DEVICE_TYPES table, two-pass declare/define system, import resolution, and diagnostic helpers. Could be split.
5. **error.rs** has CompileError + LowerError + ResolvedKind — these are semantically separate error categories.
6. **ctx.rs** is ModuleCtx — tightly coupled to typechecker.rs, could be grouped with it.
7. **const_fold.rs** at root level was deleted (commented out module). The active one is passes/const_fold.rs.

### Proposed Recode Structure

```
recode/
├── mod.rs                    — Module declarations
├── compile.rs                — RecodeSession orchestrator (stays)
├── env.rs                    — Env, builtins (stays)
├── error.rs                  — Unified error types (stays)
├── optimizer.rs              — Optimizer fixpoint loop (stays)
├── core/                     — NEW: foundational types
│   ├── mod.rs
│   ├── id.rs                 — Id<T> type (from id_vec.rs)
│   ├── id_vec.rs             — IdVec<T> (from id_vec.rs)
│   └── id_map.rs             — IdMap<K,V> (from hir.rs)
├── ir/                       — NEW: IR definitions
│   ├── mod.rs
│   ├── hir.rs                — HirProgram, HirProc, HirBlock, HirExpr, Value
│   ├── intrinsic.rs          — IntrinsicCall
│   └── ty.rs                 — Ty, DeviceDef, ProcDef, CompDef, BindDef (from ty.rs)
├── check/                    — NEW: semantic analysis
│   ├── mod.rs
│   ├── resolve.rs            — Name resolution (stays)
│   ├── typechecker.rs        — Type checking (stays)
│   ├── ctx.rs                — ModuleCtx (stays)
│   ├── module_tree.rs        — ModuleKind (stays)
│   ├── namespace.rs          — Namespace (stays)
│   ├── rib.rs                — RibStack (stays)
│   └── store.rs              — DefStore (stays)
├── passes/                   — Optimization passes (stays as-is)
├── exrail/                   — EXRAIL codegen (stays as-is)
└── hw/                       — Hardware config (stays as-is)
```

Total files: ~30 → ~36 (splits add files, but each file is more focused)

### MVP Gap Analysis (from previous ultrawork + current state)

Items already completed:
- RecodeSession::compile() orchestrator ✅
- Error types with Display + Diagnostic From impls ✅
- const_fold BindRef panic fix ✅
- Float literals, arithmetic operators ✅
- Error recovery in parser ✅
- Wildcard import visibility ✅
- Import conflict detection ✅
- Return type validation ✅
- Notes at error sites ✅
- Dead code removal ✅
- railc-recode CLI (init, check, build, config) ✅

Items still missing for MVP:
1. `if`/`else` parsing (F-01 — deferred)
2. HW allocation pass wiring (pin_requirements on DeviceDef)
3. Actor/state namespace (F-05 — deferred)
4. End-to-end integration tests for recode pipeline
5. Launch/fork/send concurrency in EXRAIL lowering (F-35 — partially done)

## Research Summary

### Findings
- 14 root-level files that are temporary/obsolete and should be cleaned up
- ~100 planning phase files across 27 phases — most can be archived
- recode module has 30 files with some multi-concern files (hir.rs 1348 lines, env.rs 996 lines)
- IdVec and IdMap need to be separated into a core/ module folder
- MVP gaps are well-understood from previous ultrawork

### Risks
- Moving files in recode/ will break imports across the project — needs careful handling
- Planning phase files contain historical context that might be valuable
- Document consolidation needs human review for accuracy

### Constraints
- All existing tests must pass after restructure
- Public API surface should not break
- Planning artifacts can be archived but not deleted without confirmation
- README, CONTRIBUTING, SECURITY, and license files must remain at root
