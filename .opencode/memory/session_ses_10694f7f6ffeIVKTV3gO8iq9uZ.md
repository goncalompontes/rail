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
You are running a structured requirements discussion for **Phase 4** of the rail compiler project.

## Topic
**Lowering to MIR (CFG + SSA) using basic blocks, instructions, terminators, phis.**

The rail compiler currently has: Lexer → Parser → Name Resolution → Type Checker → HIR. The next stage is MIR (Mid-level IR), a control-flow-graph-based representation in SSA form, positioned between HIR and a future codegen backend. This discussion will scope and design the MIR pass.

## Project Context

- **Language**: Rust (edition 2024, nightly toolchain)
- **Project type**: DSL compiler compiling Rail language to EXRAIL for DCC-EX model railroad controllers
- **Workspace**: `rail-core` (library) + `railc` (CLI stub)
- **Allocation**: bumpalo arena for AST, owned Vec-based for HIR (no arena)
- **Key crates already available**: lasso (Spur interning), slotmap (generational indices), indexmap, itertools, ariadne (diagnostics)

## Current Pipeline (what exists)
```
Source → Lexer (logos) → Parser (chumsky) → Name Resolution (Resolver) 
  → Type Checker (TypeChecker) → HIR (HirProgram)
```

The compiler's pipeline comment at the top of session.rs describes the intended full pipeline as: `parse → resolve → type-check → monomorphize → codegen`. MIR would slot between type-check (HIR output) and monomorphize/codegen.

## What HIR Looks Like (what MIR will consume)

```
HirProgram {
    items: Vec<HirItem>,         // ProcDef or Startup
    hir_exprs: Vec<HirExpr>,      // flat expression arena
    type_table: Vec<Ty<'tcx>>,    // type index → interned type
}

HirItem::ProcDef {
    name: Spur,
    params: Vec<(Spur, TyIdx)>,
    ret_ty: Option<TyIdx>,
    body: HirBlock,
}

HirBlock { stmts: Vec<HirStmt> }

HirStmt::Expr(HirExprId) | Block(HirBlock) | Binding { name: Spur, value: HirExprId }

HirExpr { kind: HirExprKind, ty: TyIdx }

HirExprKind::Lit(Literal) | Path(Spur) | Binary { op, lhs, rhs } | Unary { op, operand }
  | If { cond, then, else_ } | Block(HirBlock) | Call { callee, args }
  | MethodCall { callee, method, args } | Field { receiver, name } | Paren(HirExprId)
```

**Key observations:**
- No `return` statement — proc return is implicit from block body type
- No loops (while/for) — only `if` for control flow
- HIR is fully owned (Vec-based, no arena)
- `slotmap` is already a dependency — ideal for stable BasicBlock IDs

## Prior Related Decisions (from Phase 2 DISCUSS.md)

D-01: TyKind variants — Int, Float, Bool, String, Unit, Unknown, FnDef, Composite(Spur) with 'tcx
D-02: Interning strategy — rustc pattern: TypeInterner with dedup + pointer equality for Ty
D-03: CompileError refactor — enum CompileError { Resolution(ResolutionError), TypeCheck(TypeError) }
D-04: Scope included HIR creation with slotmap/indexmap IDs, pipeline wiring, tests

## Guidance

Ask ONE question at a time. Cover these topics in order:

1. **Scope** — What MIR constructs need to be implemented? Basic blocks, instructions, terminators, phi nodes? Which HIR constructs must be lowered? Is this a lowering pass, an SSA construction pass, or both?

2. **MIR data structure design** — How should BasicBlock, Instruction, Terminator, and Phi be represented? Should we use slotmap keys for basic block IDs? Should values be SSA (spanned across blocks via phis) or local to each block?

3. **Lowering strategy** — How does each HIR construct map to MIR? (e.g., If → br_cond + join block, Block → flat sequence of statements, Lit → const assignment, etc.)

4. **Verification / Acceptance criteria** — How do we know this is done? Tests? Assertions? What are the key test cases?

5. **Risks** — What could go wrong? (type table lifetime, HIR ownership, etc.)

## Suppression Rules

Skip asking about:
- The project vision (no PROJECT.md exists — not available)
- Anything determinable from the codebase exploration above
- Anything already decided in prior phases (D-01 through D-04)
- "What is the tech stack?" — already Rust 2024 nightly with known dependencies

Record any suppressed questions in the output.

When done (all topics covered or user says stop), output a complete DISCUSS.md structure with D-XX numbered decisions.

---

ASSISTANT:
I need to gather context first. Let me read the existing project state and relevant files before asking questions.

---

ASSISTANT:
Now I have a thorough understanding of the project. Let me begin the structured discussion.

## Suppressed Questions

- "What is the tech stack?" — Rust 2024 nightly with known dependencies (slotmap, lasso, bumpalo, etc.)
- "What does HIR look like?" — evidence from `hir.rs` and `type_check.rs` above
- "What is the current pipeline?" — `session.rs` shows parse → resolve → type-check → HIR
- "Is slotmap available?" — yes, `slotmap = "1.1.1"` in `rail-core/Cargo.toml`
- "Are there loops in HIR?" — no, only `if` for control flow; no explicit `return`
- "What is the module structure?" — `semantic/` directory with mod.rs, can add `mir` module

---

Starting with **Topic 1: Scope**.

Question:
**Scope — what MIR constructs need to be implemented?** Specifically:
- Basic blocks with an ID type
- Instructions (the non-control-flow operations inside a block)
- Terminators (the control-flow operation at the end of each block)
- Phi nodes (for SSA at join points from if-else)
- A `MirProgram`/`MirBody` wrapper
- The lowering pass from HIR to MIR

Does the MIR need to handle all HIR constructs (Lit, Path, Binary, Unary, If, Call, MethodCall, Field, Block, Paren, Binding, nested blocks)? Or should we scope down to a subset for this phase and defer complex constructs (method calls, field access) to a later phase?

Recommendation:
**Full coverage of all HIR constructs.** HIR is already simple and well-defined. MethodCall and Field are already present in HIR but are not fully resolved — they can be lowered to MIR as opaque operations (e.g., a generic `Call` instruction or a placeholder). This avoids creating a partial pass that needs later extension.

Rationale:
- The codebase is early-stage; building an incomplete lowering would create technical debt
- HIR has no loops or explicit return — it's already minimal
- MethodCall and Field in HIR already carry their unresolved status (ty: Unknown). Lowering them as opaque is straightforward.
- All evidence confirms slotmap is available for basic block IDs

Alternatives:
- Subset only (omit MethodCall, Field, nested blocks) — simpler but would need immediate expansion
- Defer to post-monomorphize — fundamentally wrong, monomorphize needs MIR

Default if no response: Full coverage of all HIR constructs.
</conversation_update>
