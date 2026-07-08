# Recode Module Roadmap

## What is recode?

The `recode/` module at `rail-core/src/recode/` is a parallel rewrite of
`rail-core/src/semantic/`. Both modules occupy the same layer in the compiler
pipeline — name resolution, type checking, and HIR production — but recode
uses a different internal architecture. It is currently incomplete and
completely disconnected from the rest of the compiler.

---

## Current State (July 2026)

### What Works

These files are implemented and have passing inline tests:

**`env.rs`** (~815 lines) — The most complete file. It does:
- Directory walk + parsing of `.rail` files, building a module tree
- Two-pass declaration/definition (Pass 1 = declare names, Pass 2 = define
  signatures)
- Import resolution (wildcard and selected imports)
- Built-in device type registration (Turnout, Signal, Sensor, Loco, Roster)
- Diagnostic collection
- 7 inline tests (device type table sanity checks + register_builtins smoke tests)

**`ty.rs`** (~104 lines) — Type definitions:
- `Ty` enum: Int, Float, Bool, String, Char, Composite(id), Proc(id),
  Device(id), Error, Unit
- `ProcDef`, `CompDef`, `DeviceDef`, `DeviceKind`, `Param`, `Field`, `BindDef`
- 5 inline tests (device kind variants, default check, construction)

**`store.rs`** (~174 lines) — Definition storage:
- `DefStore` with per-category `IdVec` for comps, procs, binds, devices
- allocate/define/insert/get pattern for each category
- `try_bind()` safe read for partially-inferred types
- 4 inline tests (device round-trip, methods, insert, etc.)

**`namespace.rs`** (~249 lines) — Per-module namespace:
- Type name → `Ty` map, proc name → `(Id<ProcDef>, Visibility)` map,
  import table
- Builtins (float/bool/int/string/char/unit)
- Path resolution with import fallback (`lookup_type_path`,
  `lookup_proc_path`, etc.)
- No tests.

**`id_vec.rs`** (~253 lines) — Indexed vector:
- `IdVec<T>` with `allocate`/`assign`/`insert`/`get`/`get_mut`/`try_get`
- `Id<T>` type-safe index with `Copy`, `Clone`, `PartialEq`, `Hash`
- Debug-build double-assignment checking
- `iter()` and `iter_mut()` that skip unassigned slots
- No tests.

**`rib.rs`** (~79 lines) — Name resolution scoping:
- `Rib<T>` — a single scope frame (HashMap<Spur, (T, Ident)>)
- `RibStack<T>` — a stack of scopes with push/pop/insert/lookup
- Generic over the binding type
- No tests.

**`resolve.rs`** (~264 lines) — Name resolution:
- Walks the AST and maps `NodeId → BindId` for all binding references
- Uses `RibStack<BindId>` — one unified stack for value bindings only
- Handles proc params, block-level let bindings, composite inits,
  route/automation implicit `loco` binding
- Does NOT produce `ResolvedDef` or `DefKind` — only `BindId` mappings
- No tests.

**`ctx.rs`** (~101 lines) — Per-module type checker context:
- Wraps DefStore, module tree, namespace, binds map, root_id
- Provides `try_bind(node_id)`, `define_bind(node_id, ty)`, and
  name resolution helpers
- Properly structured for borrow-splitting across `Env`
- No tests.

### What is Stubs / Empty

**`typechecker.rs`** (~125 lines) — The type checker:
- `TypeChecker` struct with `new()` and `check()` methods defined
- `check_module()` iterates modules but every individual handler is
  `// TODO: ...`
- `TypeError`/`TypeErrorKind` types exist but are minimal (4 variants vs
  16+ in production)
- `TypedNode` enum exists as a placeholder (will be replaced by HIR types)
- No tests.

**`hir.rs`** (~8 lines) — HIR program types:
- `HirProgram` struct with no fields
- `HirItem` enum with no variants
- Not even included in `mod.rs` — this file is dead code
- No tests.

### What is Missing Entirely

Compared to the production `semantic/` module, these are completely absent:

- **No typed IR types** — no `ProcId`, `BindingId`, `DefId`, `ProcTable`,
  `BindingTable`, `DefKind`. The production module uses slotmap-based keys
  for cross-phase identity. Recode has nothing equivalent.
- **No error module** — no `ResolutionError`/`ResolutionErrorKind` variants
  (beyond the inline `TypeError` stub), no `CompileError` enumeration.
- **No session orchestrator** — nothing like `Session::compile()` that
  chains the phases together.
- **No test files** — zero test files in the module. The only tests are the
  inline `#[cfg(test)] mod tests` blocks in env.rs, ty.rs, and store.rs.
- **No integration with the rest of the compiler** — `lib.rs` declares
  `pub mod recode;` but nothing imports from it. It is a dead module.

### Design Differences vs Production `semantic/`

This is important — recode isn't just "semantic but unfinished." It makes
different architectural choices. Whether these are intentional improvements
or just unfinished refactoring is not entirely clear from the code.

| Aspect | Production `semantic/` | Recode |
|--------|----------------------|--------|
| **ID system** | `SlotMap<ProcId>`, `SlotMap<BindingId>`, `SlotMap<DefId>` — slotmap-based with typed newtype keys | `IdVec<T>` with `Id<T>` — custom indexed vector with type-safe wrappers |
| **Name resolution** | Three separate rib stacks: types, values, states. `ResolvedDef` maps `NodeId` to a 7-variant enum (Proc, Composite, Binding, Param, CompositeField, State, Builtin) | Single `RibStack<BindId>` — only tracks value bindings. No type-name resolution, no `ResolvedDef` |
| **Type system** | Arena-interned `Ty<'tcx> = &'tcx TyKind<'tcx>` with hash-consing via `TypeInterner`. Has `FnDef`, `Never`, `Unknown`, `Composite(Spur)` | Non-interned `Ty` enum (Copy). Has `Proc(Id<ProcDef>)`, `Device(Id<DeviceDef>)`, `Error`. No `FnDef`, no `Never`, no arena |
| **Builtin types** | Via `std::*` source files parsed as virtual modules | Hardcoded `DEVICE_TYPES` table in env.rs — builtins are Rust constants, not Rail source |
| **Error handling** | Comprehensive: `ResolutionError` (5 variants), `TypeError` (16+ variants), `CompileError` (3-phase enum) | Minimal: `Diagnostics = Vec<Diagnostic>` for env, 4-variant `TypeErrorKind` stub, no phase-level error enum |
| **HIR/IR** | Full `HirProgram` with proc_table, binding_table, startup_items. `ProcData` owns params, ret_ty, body (HirBlock). `BindingData` owns name, value, ty | Empty `HirProgram` stub. No IR types at all |
| **Pipeline integration** | `Session::compile()` → Resolver → TypeChecker → MirLower → ExrailProgram | Completely disconnected. `Env::build()` is the only entry point, returns `Env` but nothing calls it |

---

## Gaps vs the Production Pipeline

The production pipeline in `Session::compile()` (semantic/session.rs) does:

```
Phase 1: Parse main.rail          → Program
Phase 2: Register virtual modules → Resolver gets prelude/stdlib
Phase 3: Name resolution          → resolutions + typed_defs
Phase 4: Type checking            → HirProgram
Phase 5: MIR lowering             → MirProgram  (optimizer crate)
Phase 6: EXRAIL codegen           → ExrailProgram  (codegen crate)
```

### Gap 1: No Pipeline Entry Point

Recode has no equivalent of `Session::compile()`. The closest thing is
`Env::build()` which does parsing + declaration + definition + import
resolution + name resolution, but:
- It returns `Env`, not a `CompileOutput`
- It doesn't chain into type checking
- It doesn't produce HIR, MIR, or EXRAIL
- It doesn't connect to the optimizer or codegen crates

### Gap 2: Name Resolution is Incomplete

Recode's `resolve.rs` only tracks `BindId` for value references. It does
NOT produce a `ResolvedDef`-style map that the type checker needs. The
production resolver maps every name-use `NodeId` to a `ResolvedDef`
(Proc, Composite, Binding, Param, CompositeField, State, Builtin) AND a
corresponding `DefKind` (Proc(ProcId), Binding(BindingId), etc.).

Without this, the type checker has no way to know what kind of thing a
name refers to — "is `foo` a proc, a binding, a composite type, or a
param?"  

Specifically missing in recode's resolve.rs:
- No type-name resolution (only value names)
- No state-name resolution (no actor/state machine support at all)
- No per-namespace rib stacks (single unified stack conflates everything)
- No `ResolvedDef` or `DefKind` output
- No circular import detection
- No virtual module support (prelude, stdlib)

### Gap 3: Type Checker is All Stubs

The entire `typechecker.rs` is TODO comments. The production checker
(`semantic/checker.rs`) is **2040 lines** of working type inference. The
checker handles:

- Literal type inference (Int → TyKind::Int, etc.)
- Path expression resolution (lookup resolved name, get its type)
- Binary/unary operator type checking
- If-expression type checking (condition must be Bool, branches must match)
- Function call argument count and type checking
- Method call resolution (receiver type → method lookup)
- Field access on composites
- Composite construction (`new`) — positional and named init
- Block-level let bindings
- Proc body checking + return type matching
- `launch`/`fork`/`send` statement checking
- Type annotation resolution (Int, Float, etc. → interned Ty)
- Comprehensive error reporting (16+ error variants)
- HIR building alongside type inference

### Gap 4: No HIR Types

Recode's `hir.rs` is an empty stub not even connected to `mod.rs`. The
production HIR has:

- `HirProgram { proc_table, binding_table, startup_items }`
- `HirItem::Startup(HirBlock)`
- `HirBlock { stmts, span }`
- `HirStmt::Expr | Block | Binding | Launch | Fork | Send`
- `HirExpr { kind: HirExprKind, ty, span }`
- `HirExprKind::Lit | Path | Binary | Unary | If | Block | Call |
   MethodCall | Field | Paren | MakeComposite`

### Gap 5: No IR Types (ProcId, BindingId, DefId, ProcTable, BindingTable)

The production `semantic/ir.rs` defines the typed identity system that
connects name resolution → HIR → MIR → codegen:

- `DefId`, `ProcId`, `BindingId` — slotmap key types
- `LocalId(u32)` — per-procedure local index
- `DefKind::Proc(ProcId) | Binding(BindingId) | Composite(DefId) |
   Field(DefId) | Builtin`
- `ProcData { name, params, ret_ty, intrinsic, body }`
- `ProcTable { procs: SlotMap<ProcId, ProcData>, by_name }`
- `BindingData { name, value, ty }`
- `BindingTable { bindings: SlotMap<BindingId, BindingData>, by_name }`

Recode has nothing equivalent. The `Id<T>` system from `id_vec` is a
parallel universe that doesn't connect to the optimizer/codegen crates.

### Gap 6: No Pipeline Integration

The optimizer (`optimizer/`) and codegen (`codegen/`) consume the
production HIR/IR types:

- `MirLower::lower(&HirProgram)` → `MirProgram`
- `lower_program(&MirProgram)` → `ExrailProgram`

For recode to be usable, it would need to either:
(a) Produce the same HIR/IR types that the optimizer/codegen expect, or
(b) Have its own lowering/codegen path

Option (a) is vastly simpler — it makes recode a drop-in replacement
for the semantic module.

### Gap 7: No Integration Tests

The production module has:
- `semantic/session.rs` — no inline tests, but exercised via `cargo test`
- `semantic/resolver.rs` — 10 inline tests (resolve_let_binding,
  resolve_proc_call, resolve_unresolved_name, resolve_proc_params,
  resolve_missing_import, etc.)
- `semantic/resolution_error.rs` — 6 inline tests

Recode has:
- 7 tests in env.rs (all for the DEVICE_TYPES constant)
- 5 tests in ty.rs (device kind variants)
- 4 tests in store.rs (device round-trips)
- Zero tests for resolve.rs, namespace.rs, id_vec.rs, rib.rs, ctx.rs
- Zero integration tests

### Gap 8: No Virtual Module Support

The production pipeline registers prelude and stdlib as virtual modules
(parsed from string, not from disk). Recode has no equivalent — it
hardcodes device types in a constant table. This means:
- Stdlib source files can't be edited independently
- Adding new builtins requires Rust code changes
- The prelude (utility functions) has no recode equivalent

### Gap 9: No Actor/State Support

Recode has no concept of actors or state machines. The `resolve.rs` walker
doesn't handle `CompositeItem::Actor`. The production pipeline supports
full actor resolution with a dedicated state rib stack and state reference
resolution.

### Gap 10: No Import Visibility Checking

Recode's import resolution checks proc visibility for `Selected` imports
but doesn't check wildcard imports. The production resolver properly
checks that `Selected` imports only pull in `pub` names.

---

## Implementation Priorities

Ordered by dependency: each step assumes the previous ones are done.

### Priority 1: Define IR Types (DefId, ProcId, ProcTable, etc.)

**Why first?** Everything depends on having a typed identity system.
The type checker, HIR, MIR, and codegen all need ProcIds, BindingIds,
and DefKinds.

**Where to put it:** Either reuse `semantic/ir.rs` types (easiest) or
create `recode/ir.rs` that defines the same types. If the goal is
drop-in replacement, just make recode depend on `semantic::ir`.

**Concrete steps:**
1. Decide: reuse `semantic::ir` types or define parallel ones.
2. If parallel: define `ProcId`, `BindingId`, `DefId` (slotmap keys),
   `DefKind`, `ProcData`, `ProcTable`, `BindingData`, `BindingTable`.
3. If reuse: add `pub use` re-exports from recode.

**Dependency:** None (no recode types depend on IR).

**Discussion point:** Should recode produce the same `semantic::ir` types
or different ones? If different, the optimizer/codegen need adaptation
too. This is the single biggest design decision.

### Priority 2: Define HIR Types

**Why this order?** HIR types reference `ProcId`, `BindingId`, `DefKind`
from the IR layer. They define the type checker's output format.

**What to do:**
1. Define `HirProgram`, `HirItem`, `HirBlock`, `HirStmt`, `HirExpr`,
   `HirExprKind` matching the production module (semantic/hir.rs).
2. Decide on the type representation for HIR nodes (interned `Ty` or
   recode's `Ty` enum).

**Concrete steps:**
1. Copy/adapt `semantic/hir.rs` into `recode/hir.rs`.
2. Add `pub mod hir;` to `recode/mod.rs` (it's currently missing).
3. Make HIR types generic or parameterized over the Ty representation.

**Discussion point:** Recode's `Ty` enum is Copy and non-interned, while
production uses `&'tcx TyKind<'tcx>` (arena-interned). If the goal is to
eventually replace semantic, recode should use the same interned approach
for compatibility. But the current recode Ty is simpler. This affects
whether recode can be a drop-in replacement.

### Priority 3: Implement the Type System

**Why this order?** The type checker needs interned types with proper
`FnDef` support (for proc signatures). Recode's current `Ty` enum is too
simple — it lacks `FnDef`, `Never`, and arena-based interning.

**What to do:**
1. Define a `TypeInterner` (hash-consing arena-backed).
2. Define `TyKind` with all variants (Int, Float, Bool, String, Char,
   Unit, Never, Unknown, FnDef, Composite, Device).
3. Update `Param`, `ProcDef`, `CompDef` to use interned types.

**Concrete steps:**
1. Add `ty_builder.rs` or expand `ty.rs` with interned types.
2. Decide: keep recode's `Ty` as a parallel type to `TyKind`?
   (Production does `type Ty<'tcx> = &'tcx TyKind<'tcx>`.)
3. Update `store.rs` to store interned types.

### Priority 4: Complete Name Resolution

**Why this order?** The type checker needs the resolver's output
(resolution map + typed_defs). The current `resolve.rs` only provides
`BindId` mappings, which is insufficient.

**What to do:**
1. Split into per-namespace rib stacks (types, values, states).
2. Produce `ResolvedDef` and `DefKind` outputs.
3. Add circular import detection.
4. Add virtual module support (prelude, stdlib).
5. Handle actor/state resolution.
6. Generate proper resolution errors.

**Concrete steps:**
1. Change `RibStack<BindId>` to three `Vec<Rib>` stacks, each mapping
   `Spur → ResolvedDef`.
2. Create a `ResolvedDef` enum (or reuse `semantic::resolution_error::ResolvedDef`).
3. Add a `ResolutionError` type (or reuse `semantic::resolution_error::ResolutionError`).
4. Implement `resolve_type_path` and `resolve_proc_path` in the resolver.
5. Add import handling (wildcard/selected merge into ribs).

**Key design decision:** Recode currently does name resolution as part of
`Env::build()`, not as a separate pass like the production resolver. This
matters — keeping it integrated means the type checker gets a pre-built
resolution map. Separating it makes the phases more independent but
requires passing the resolution map between passes.

### Priority 5: Implement the Type Checker

**Why this order?** The type checker depends on the type system (P3)
and the resolver's output (P4). This is the big one — ~2000 lines of code.

**What to do:**
Fill in every `// TODO` in `typechecker.rs`:
1. `check_proc` — infer body type, compare with return annotation, build
   ProcData, insert into ProcTable.
2. `check_binding` — infer const/init expression, build BindingData,
   insert into BindingTable.
3. `check_composite` — register methods, check method bodies with fields
   in scope.
4. `check_startup` — infer startup block body, add to startup_items.
5. Expression inference (`infer_expr`):
   - Literals → known types
   - Paths → look up resolved definition, return its type
   - Binary/unary → check operand types, return result type
   - If → check condition is Bool, branches match
   - Call → check callee is callable, arg count and types match
   - MethodCall → resolve method on receiver type, check args
   - Field → check receiver is composite, field exists
   - MakeComposite → check arg count and types match composite fields
6. Statement checking:
   - `let` → infer init, record type
   - `launch`/`fork`/`send` → check args, type is Unit
7. Error recovery: continue checking after errors (don't stop at first).

**Concrete steps:**
1. Follow the structure of `semantic/checker.rs` line by line.
2. Use `ModuleCtx` (already defined in `ctx.rs`) for per-module state.
3. Build `HirProgram` incrementally during checking.

### Priority 6: Wire Into the Pipeline

**Why this order?** The pipeline needs all the phases to work first.

**What to do:**
1. Create a `RecodeSession` or similar orchestrator.
2. Call `Env::build()` → produce the module tree.
3. Run name resolution (from P4) → get resolution map + typed_defs.
4. Run type checker (from P5) → get HirProgram.
5. Lower HIR to MIR (reuse `MirLower::lower` or create recode path).
6. Codegen EXRAIL (reuse `lower_program` or create recode path).

**The critical question:** Does recode produce the same `HirProgram` type
that `MirLower::lower()` expects? If yes, this is trivial. If no, either
(a) adapt recode's output to match, or (b) write a parallel MIR lowering.

### Priority 7: Write Tests

**What to do:**
1. Unit tests for each resolver function (follow `semantic/resolver.rs` tests).
2. Unit tests for each type checker function.
3. Integration tests: parse a `.rail` file, run the full recode pipeline,
   verify HIR output.
4. Error case tests: malformed imports, type mismatches, undefined names,
   wrong argument counts.
5. Regression tests: compare recode's output against semantic's output
   for the same input.

### Priority 8: Remove or Deprecate the Production Module

This is the finish line — once recode passes all the same tests as
semantic, the old module can be removed.

---

## Key Design Discussion Points

These need human input before serious implementation work starts.

### 1. Identity Strategy: IdVec vs SlotMap

Recode uses `IdVec<T>` with `Id<T>`. Production uses
`slotmap::SlotMap<ProcId, ProcData>`. Both are dense-indexed containers
with type-safe keys. The question is: why the difference?

- `IdVec` is recode's own code (no dependency on `slotmap` crate).
- `SlotMap` has a larger ecosystem (generation counters for dangling key
  detection, iteration, removal).

If recode wants to be a drop-in replacement, it needs to produce the
SAME `ProcId`/`BindingId` types that the optimizer/codegen expect.
That means using `slotmap::new_key_type!` or adapting the boundary.

**Suggestion:** Keep recode using `IdVec` internally, but produce
slotmap-based `ProcTable`/`BindingTable` at the pipeline boundary.
This way the optimizer/codegen don't need to change.

### 2. Type System: Interned vs Non-Interned

Recode's `Ty` enum is a Copy type — no arena, no interning. Production's
`Ty<'tcx> = &'tcx TyKind<'tcx>` is arena-interned with hash-consing.

The interned approach is more complex but:
- Enables structural equality comparison (TyKind derives PartialEq)
- Enables `FnDef` types (which contain `&'tcx [Ty<'tcx>]` — slices)
- Is what the optimizer/codegen expect

**Suggestion:** Use interned types. The current recode `Ty` enum can
become `TyKind` (matching production), and a `TypeInterner` can be added
to `recode/ty_builder.rs`. The existing `ty.rs` types need updating.

### 3. Pipeline Architecture: Integrated vs Separate Passes

Recode's `Env::build()` is a monolith that chains multiple passes
internally. Production splits them into separate structs
(Resolver → TypeChecker → MirLower → lower_program).

**Suggestion:** Keep `Env::build()` as the environment setup (parsing,
declaration, definition), but make name resolution and type checking
separate structs. This matches the production architecture and makes
the phases independently testable. The `Env` should be consumed by the
resolver, not contain the resolver.

### 4. Error Architecture

Production has a `CompileError` enum with per-phase variants:
`Resolution(Vec<ResolutionError>)`, `TypeCheck(Vec<TypeError>)`,
`Lower(Vec<LowerError>)`.

Recode currently uses `Diagnostics = Vec<Diagnostic>` everywhere, which
is lossy — every error is just a string + span with no structured
information.

**Suggestion:** Define proper error types for each phase in recode.
At minimum: `ResolutionError` (matching production's 5 variants) and
`TypeError` (matching production's 16+ variants). Keep `Diagnostic` for
the env/parse phase only.

### 5. Relationship to Production Module

Is recode meant to:
(a) **Replace** semantic entirely — recode is the future, semantic is
    the past? Then recode must implement the same interfaces that the
    optimizer/codegen consume.
(b) **Supplement** semantic — for experimentation, benchmarking, or
    specific sub-features? Then it can have its own interface and types.
(c) **Be an alternative** — selectable at compile time? Then there needs
    to be a trait or enum abstracting over both.

**The code suggests (a)** — it's called "recode" (recode = re-code,
rewrite the code). But the current state is far from that goal.

### 6. Device Types: Hardcoded vs Rail Source

Recode hardcodes device types in `DEVICE_TYPES`. Production uses
separate `.rail` source files (`stdlib/turnout.rail`, etc.).

**Suggestion:** The hardcoded approach is a short-term simplification.
Long-term, recode should support virtual modules like production does.
But for now, the hardcoded table works and passes tests. Keep it until
the pipeline is functional, then migrate to source files.

### 7. Actor/State Machine Support

Recode has zero actor support. Production has full actor resolution
with a dedicated state rib stack.

**Suggestion:** Defer actors to a follow-up phase. Get procs, composites,
bindings, routes, automations, and startup blocks working first. Then
add actors as Phase 2 of the type checker.

---

## Testing Strategy

### Test Pyramid

```
        ╱╲
       ╱  ╲        1-2 full-program compilation tests
      ╱    ╲       (parse recode output → compare with semantic output)
     ╱──────╲
    ╱        ╲    10-15 integration tests
   ╱          ╲   (compile specific Rail programs, verify HIR)
  ╱────────────╲
 ╱              ╲ 30-50 unit tests
╱                ╲ (per-function: resolver, type checker, store)
```

### What to Test, In Order

**Phase 1: Unit tests for existing code (add immediately)**
- `id_vec`: allocate/assign/insert/get/get_mut/try_get patterns. Test
  that double-assign panics in debug. Test iteration over assigned slots.
- `rib`: push/pop/insert/lookup. Test shadowing. Test lookup order.
- `namespace`: builtins exist. Insert types/procs. Path resolution with
  imports. Test import fallback behavior.

**Phase 2: Name resolution tests (alongside P4 implementation)**
- Follow `semantic/resolver.rs` tests: resolve let bindings, proc calls,
  unresolved names, param resolution, shadowing, missing imports.
- Add recode-specific tests for the two-pass declare/define pattern.

**Phase 3: Type checker tests (alongside P5 implementation)**
- Follow the implicit patterns in `semantic/checker.rs` (which has no
  inline tests but is exercised through integration).
- Test each expression type in isolation.
- Test error recovery (does the checker continue after finding an error?).

**Phase 4: Integration tests**
- Full compilation of small Rail programs through the recode pipeline.
- Compare output types with expected values.
- Test all statement types: launch, fork, send, let.

**Phase 5: Regression tests**
- Same input → same HIR output as production semantic module.
- This is the "seal of approval" — once these pass, recode is ready.

---

## Summary

| Priority | Area | Files to Create/Modify | Effort |
|----------|------|----------------------|--------|
| 1 | IR types (ProcId, ProcTable, etc.) | `recode/ir.rs` (new) | Small — copy from semantic |
| 2 | HIR types | `recode/hir.rs` (rewrite), `recode/mod.rs` | Small — copy from semantic |
| 3 | Type system (interned) | `recode/ty.rs` (rewrite), `recode/ty_builder.rs` (maybe) | Medium |
| 4 | Name resolution | `recode/resolve.rs` (rewrite), `recode/resolution_error.rs` (new) | Large — needs per-namespace ribs, ResolvedDef, error types |
| 5 | Type checker | `recode/typechecker.rs` (rewrite), `recode/ctx.rs` (expand) | Very large — ~2000 lines of inference logic |
| 6 | Pipeline wiring | `recode/session.rs` (new), `lib.rs` (update) | Medium |
| 7 | Tests | Many files | Ongoing |
| 8 | Deprecate semantic | `lib.rs`, `Cargo.toml` | Small |

The two heaviest items are (4) name resolution and (5) type checker.
Together they represent ~90% of the work. Everything else is plumbing
and types.

A reasonable plan: start with P1-P3 (types), which are well-understood
and closely follow existing code. Then tackle the resolver, then the
checker. Get a single "hello world" Rail program compiling through
recode before adding more features.
