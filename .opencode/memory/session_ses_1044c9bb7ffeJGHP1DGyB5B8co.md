<!-- stm:v1 -->
## Session Memory

### User Instructions
- …

### Long Horizon Context
- …

### Decisions
- …

### Conclusions
- …

### Active References
- …

<existing_memory>
## Session Memory

### User Instructions
- None captured yet.

### Long Horizon Context
- None captured yet.

### Decisions
- None captured yet.

### Conclusions
- None captured yet.

### Active References
- None captured yet.

</existing_memory>

<conversation_update>
USER:
Run a structured discussion for replacing Spur IDs with typed unique IDs in the rail compiler at /home/pontes/rail.

## Context

Currently, `Spur` (the global string interner handle) is used as a universal identifier across resolution, type checking, HIR, and MIR. For example:

- `resolution.rs`: `HashMap<Spur, ResolvedDef>` for rib stacks, `HashSet<Spur>` for exports
- `type_check.rs`: `Vec<(Spur, Ty)>` for proc params, `HashMap<Spur, FieldInit>` for field lookup
- `hir.rs`: `HirItem::ProcDef { name: Spur }`, `HirExprKind::Path(Spur)`
- `mir.rs`: `MirProgram { procs: HashMap<Spur, Cfg> }`, `Op::Call { callee: Spur }`
- `passes/`: `CallGraph { calls: HashMap<Spur, HashSet<Spur>> }`, `dce_program` entry points

### Proposed design

New ID types:
- `ProcId` — slotmap key for procedure definitions
- `BindingId` — slotmap key for top-level bindings
- `DefId` — enum covering Proc, Binding, Composite, Field, Param, Builtin

New data structures:
- `ProcTable` — `SlotMap<ProcId, ProcData>` + `by_name: HashMap<Spur, ProcId>`
- HIR: `HirExprKind::Path(Spur)` → `HirExprKind::Path(DefId)`
- MIR: `Op::Call { callee: Spur }` → `Op::Call { callee: ProcId }`
- `MirProgram.procs`: `HashMap<Spur, Cfg>` → `SlotMap<ProcId, Cfg>`

### Questions to ask ONE at a time:

1. **Which namespaces need IDs?** — Proc, Binding, Composite, CompositeField, ActorState? All of them, or just the ones used after name resolution?
2. **DefId as enum vs separate expression variants?** — Do all paths become `DefId` (enum), or should we have `HirExprKind::PathProc(ProcId)`, `HirExprKind::PathBinding(BindingId)`, etc.? The enum is more compact. Separate variants are more explicit.
3. **SlotMap vs IndexMap vs Vec for tables?** — SlotMap gives stable IDs on deletion. IndexMap preserves insertion order. Vec is simplest. Which for ProcTable? Which for BindingTable?
4. **Scope of this phase** — Should we replace ALL Spur usages (every HashMap<Spur, X>) or just the critical ones (paths, calls, MIR keys)?

## Suppression rules
Don't ask about:
- What Spur is (global string interner)
- The current architecture (known from preflight)
- The Rust edition (2024)

---

ASSISTANT:
Let me load the relevant project context first.

---

ASSISTANT:
Let me examine the key files to ground my recommendations.

---

ASSISTANT:
Let me read the key source files to ground my first question with concrete evidence.

---

ASSISTANT:
I've read enough to ground my recommendations. Here's the first question.

---

## Question 1: Which namespaces need typed IDs?

**Currently**, `ResolvedDef` enum has 7 variants, each wrapping a `NodeId`:

| Variant | Used after name resolution? | Appears in HIR/MIR? |
|---------|---------------------------|---------------------|
| `Proc(NodeId)` | Yes — paths, calls, MIR keys | Everywhere |
| `Binding(NodeId)` | Yes — let-binding references | HIR only (MIR lowers to temps) |
| `Composite(NodeId)` | Yes — type references | Type-level only |
| `CompositeField(NodeId)` | Yes — field access | HIR `Field { name: Spur }`, MIR `Field { name: Spur }` |
| `Param(NodeId)` | Local to proc scope | HIR params list only |
| `State(NodeId)` | Yes — state machine refs | Not yet in HIR/MIR (phase 8) |
| `Builtin` | Yes — no NodeId needed | Type-level only |

The core question: which of these get their own `ProcId`, `BindingId`, `CompositeId`, etc., and which can stay as `Spur` (or go away)?

Question:
**Which namespaces should get typed IDs in this phase?**

Recommendation:
**ProcId only.** Add `ProcId` + `ProcTable` now. Leave bindings, composites, fields, params, and state as `Spur` for now. They can be upgraded later without breaking changes.

Rationale:
- `Proc` is the only namespace that survives all the way to MIR and drives inter-procedural analysis (CallGraph, DCE, topological sort). Every other namespace is used primarily during name resolution and type checking — replacing them adds churn without immediate benefit.
- `MirProgram.procs` is currently `HashMap<Spur, Cfg>` — a SlotMap<ProcId, Cfg> with a `by_name` index solves the "stringly-typed key" problem for the optimizer passes where it matters most.
- `Op::Call { callee: Spur }` → `Op::Call { callee: ProcId }` gives the MIR verifier a typed guarantee that callee refers to a real proc, not an arbitrary interned string.
- The DCE pass and CallGraph both iterate proc maps by identity, not by name, so SlotMap iteration + ProcId comparison would be more efficient and type-safe.
- Keep `HirExprKind::Path(Spur)` as-is for now — it's still resolved at the source level where names matter. Only upgrade it when MIR lowering needs to map paths to `ProcId`.

Alternatives:
- **All of them** (ProcId, BindingId, CompositeId, CompositeFieldId, ParamId, StateId) — complete type safety everywhere, but massive churn across resolution, type_check, HIR, and MIR for uncertain benefit in this phase.
- **None of them** — leave everything as Spur, defer the entire refactor.

Default if no response:
Proceed with **ProcId only**. This is the minimal viable upgrade that gives the most benefit (type-safe MIR keys, verified call targets).
</conversation_update>
