# Gap Register — Rail Compiler

**Last updated:** 2026-07-11
**Scope:** MVP + full project (as currently defined)

## Legend

| Priority | Meaning |
|----------|---------|
| P0 | Blocking MVP — must have |
| P1 | Important — should have for MVP |
| P2 | Post-MVP — enhances usability |
| P3 | Deferred — not scoped yet |

---

## 1. Parser

### P0: `if`/`else` expression parsing (F-01)
- **What:** `if cond { then } else { else }` is not parsed despite full downstream support (AST, type checker, HIR, EXRAIL).
- **Where:** `rail-core/src/parser/expr.rs`
- **Impact:** Any user code using `if` fails at parse time. 7 ignored tests depend on this.
- **Dependencies:** None — self-contained change (~20 lines)
- **ETA:** ~1 hour

### P2: Named field init syntax for `new Type { field: val }`
- **What:** Only positional init works (`new Type(a, b)`). Named init `new Type { red: 1, green: 2 }` is not parsed.
- **Where:** `rail-core/src/parser/expr.rs`
- **Impact:** 1 ignored test. Named init is more readable for complex devices.
- **Dependencies:** None
- **ETA:** ~2 hours

---

## 2. Name Resolution

### P2: Actor/state namespace (F-05)
- **What:** No `walk_actor()` or state rib stack — actor state transitions fail to resolve.
- **Where:** `recode/check/resolve.rs`
- **Impact:** Actor state machines produce "cannot find state" errors.
- **Dependencies:** None
- **ETA:** ~2 days

---

## 3. Type Checker

### P0: HW allocation pass wiring
- **What:** `passes/allocate.rs` exists on disk but references `DeviceDef::pin_requirements` which doesn't exist. The allocate pass needs `pin_requirements` and `param_ids` fields added to `DeviceDef`, and the env's device-type tables need to populate them.
- **Where:** `recode/ty.rs` (ir/ty.rs), `recode/env.rs`, `recode/passes/allocate.rs`
- **Impact:** Programs with device definitions don't get VPIN assignments — EXRAIL output lacks pin mapping.
- **Dependencies:** Type system change (DeviceDef fields)
- **ETA:** ~4 hours

---

## 4. HIR

### P2: Named field ref fallback (F-24)
- **What:** `FieldValue::Ref` that fails to resolve silently falls back to `Value::Unit` instead of producing an error.
- **Where:** `recode/check/builder.rs`
- **Impact:** Mis-wired field references produce wrong EXRAIL output silently.
- **Dependencies:** None
- **ETA:** ~1 hour

---

## 5. Optimization Passes

### P3: Monomorphization specialization completeness
- **What:** The specialize pass works but the `MonoCtx` cache uses a Vec with O(n) linear scan. The generated specialized procs may not be reachable from the call graph.
- **Where:** `recode/passes/specialize.rs`
- **Impact:** Theoretical correctness concern for const-generic procs. Not blocking for MVP.
- **Dependencies:** None
- **ETA:** ~3 hours

---

## 6. EXRAIL Codegen

### P1: HIR→EXRAIL bridge completeness
- **What:** Only 12 IntrinsicCall variants map to EXRAIL commands. The EXRAIL IR supports 60+ commands but ~80% have no HIR → EXRAIL lowering path.
- **Where:** `recode/exrail/lower.rs`
- **Impact:** Many EXRAIL features (sound, DCC, LCC, output, stash, timer, etc.) cannot be generated.
- **Dependencies:** Language feature definitions (how users express these in Rail)
- **ETA:** Per-command basis (1-2 hours each)

---

## 7. CLI

### P1: Init integration tests
- **What:** No test coverage for `init` and `config` commands (they use interactive dialoguer prompts).
- **Where:** `railc-recode/tests/cli_tests.rs`
- **Dependencies:** Non-interactive mode for init/config
- **ETA:** ~2 hours

### P2: Wiring report format refinement
- **What:** The wiring report should optionally include connector/ribbon cable groupings.
- **Where:** `railc-recode/src/commands/build.rs`
- **Impact:** Cosmetic — report is functional but could be more useful.
- **ETA:** ~1 hour

---

## 8. Full Pipeline Integration

### P1: End-to-end recode integration tests
- **What:** No integration test exercises the full recode pipeline from parsing through EXRAIL output. Existing tests exercise individual components.
- **Where:** `rail-core/tests/recode_compile.rs` (doesn't exist yet)
- **Impact:** Refactoring risk — no regression guard for the full pipeline.
- **Dependencies:** RecodeSession (exists, Phase 23)
- **ETA:** ~3 hours

---

## 9. Documentation

### P1: Language reference consolidation
- **What:** `docs/RAIL_SYNTAX.md` and `docs/grammar.md` have overlapping content.
- **Where:** `docs/`
- **Impact:** Confusing for new contributors.
- **ETA:** ~2 hours

### P2: Architecture documentation update
- **What:** The architecture diagram shows the old pipeline. Recode pipeline is not documented.
- **Where:** `.codebase/ARCHITECTURE.md`
- **Impact:** Outdated onboarding.

---

## Summary Table

| Priority | Count | Items |
|----------|-------|-------|
| P0 | 2 | if/else parsing, HW allocation wiring |
| P1 | 4 | EXRAIL bridge, init tests, e2e tests, docs |
| P2 | 4 | Named field init, actor namespace, named field ref, report format |
| P3 | 1 | Specialize optimization |
| **Total** | **11** | |

## Deferred (not MVP, not scoped)

- Actor/state namespace (F-05) — P2
- `super`/relative path handling — P3
- Scope-based type name resolution — P3
- SignalH EXRAIL definition variant — P3
- `railc-recode` CLI binary creation — DONE (Phase 24)
- RecodeSession compile entry point — DONE (Phase 23)
