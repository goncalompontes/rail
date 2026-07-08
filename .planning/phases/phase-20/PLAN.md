# Plan: Loco and Call Semantics

**Phase:** 20
**Date:** 2026-07-07
**Status:** confirmed
**D-XX Decisions Traced:** D-01 through D-09

## Task Overview

### Task 1: Update `RouteDef`/`AutomationDef` AST structs and parser [D-01]

**Files:** `ast.rs`, `lexer.rs`, `parser/route.rs`, `parser/automation.rs`, `parser/program.rs`

- Add `RouteDef.name: Ident<S>` and `AutomationDef.name: Ident<S>` alongside existing `description: Spur`
- Update parser syntax from `route "desc" { }` to `route name = "desc" { }`
- Same for automation: `automation name = "desc" { }`
- Update all match arms on RouteDef/AutomationDef across the pipeline

### Task 2: Add `Stmt::Fork` and `Stmt::Send` to AST and parser [D-06, D-07]

**Files:** `ast.rs`, `lexer.rs` (add `Fork` keyword), `parser/stmt.rs`

- `fork expr(args)` → `Stmt::Fork { callee, args, span }` — async call sharing loco
- `send expr name(args)` → `Stmt::Send { loco, callee, args, span }` — async call with explicit loco
- `send loco name()` — special case: `loco` keyword in expression position transfers current loco
- Add parser combinators and tests

### Task 3: Wire `Stmt::Fork`/`Stmt::Send` through semantic pipeline [D-05, D-06, D-07]

**Files:** `semantic/hir.rs`, `semantic/resolver.rs`, `semantic/checker.rs`, `pretty/`, `optimizer/mir.rs`

- Add `HirStmt::Fork`, `HirStmt::Send` variants
- Add resolver arms (walk callee + args)
- Add checker arms (type-check callee + args)
- Add pretty-print arms
- Add MIR lowering (Fork → Op::Launch with shared flag, Send → SENDLOCO)

### Task 4: Wire Route/Automation and Fork/Send through recode pipeline [D-02, D-04, D-09]

**Files:** `recode/resolve.rs`, `recode/env.rs`

- Add declare arms for Route/Automation (register in proc namespace — same as Proc)
- Add define arms for Route/Automation (build `ProcDef { kind: Route/Automation, params: [], ret: Some(Unit) }`)
- Inject `loco` binding into rib stack when walking any sequence body (proc/route/automation)
- Add `Stmt::Fork`/`Stmt::Send` arms in `walk_stmt`

### Task 5: Add `ProcKind` to `ProcDef` [D-09]

**Files:** `recode/ty.rs`, `recode/store.rs`, `recode/env.rs`

- Add `pub enum ProcKind { Proc, Route, Automation }`
- Add `kind: ProcKind` field to `ProcDef`
- Set during `define()` based on `ProgramItem` variant
- No namespace change needed — all go in same `procs` map

## Decision Trace

| Decision | Task(s) |
|----------|---------|
| D-01 Route/automation name = "desc" | Task 1 |
| D-02 Implicit loco binding | Task 4 |
| D-03 Explicit loco calls | (deferred — requires Loco type) |
| D-04 Sync calls = CALL | Already works via existing call syntax |
| D-05 launch = START | Already implemented |
| D-06 fork = START_SHARED | Task 2, 3 |
| D-07 send = SENDLOCO/START_SEND | Task 2, 3 |
| D-08 No auto SETLOCO | Task 4 (don't inject SETLOCO) |
| D-09 ProcKind metadata | Task 5 |

## File Dependency Graph

```
Task 1 (route/automation name) ──→ Task 4 (recode declare/define)
                                        ↓
Task 5 (ProcKind) ←─────────────────────┘
                                        ↓
Task 2 (fork/send parser) ──→ Task 3 (semantic pipeline)
                                        ↓
                               Task 4 (recode walk_stmt)
```

## Verification

- `cargo build -p rail-core` — must compile with 0 errors, no new warnings
- `cargo test -p rail-core` — all tests must pass (baseline: 437)
- New tests for route `name = "desc"` syntax
- New tests for `fork` and `send` parsing
