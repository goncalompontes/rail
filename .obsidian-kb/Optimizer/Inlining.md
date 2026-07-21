# Inlining (Stub)

**File:** `loco-core/src/optimizer/passes/inline.rs`

**Status:** NO-OP STUB — `pub fn apply(_program: &mut HirProgram) -> bool { false }`

The inlining pass exists as a placeholder in the [[Optimizer]] fixed-point loop but performs no actual inlining.

**This is a live correctness bug, not merely a missing optimization.** See [[KnownIssues]].

## Why Inlining Matters

Without inlining:

1. **Device-typed proc parameters may reference wrong devices.** After [[Specialization]], a parameterized proc might be called with different device bindings at different sites. Without inlining, the single remaining body uses whichever device was last assigned.

2. **Call overhead in EXRAIL.** Every `CALL` in EXRAIL consumes a sequence slot. Inlining would eliminate many of these calls.

3. **Optimization opportunities.** Inlined bodies could be further [[ConstantFolding|constant-folded]] and [[DeadCodeElimination|DCE'd]] in the context of their call site.

## What Would Be Needed

A full inlining pass would need to:

1. Identify call sites where the callee body is known (non-dynamic dispatch)
2. Clone the callee's `HirBlock` into the caller's expression pool
3. Remap `BindId` references to avoid name collisions
4. Remap `Id<HirExpr>` values (which are pool-scoped)
5. Replace the `Call` expression with the inlined body
6. Return `true` to continue the fixed-point loop

## Impact

- **Known bug:** Device-typed proc parameters may silently control the wrong device (tracked in [[KnownIssues]])
- **Missing optimization:** `if` conditions with proc calls cannot be fully folded
- **Missing optimization:** Inter-procedural constant propagation is limited
