# Optimizer

**File:** `loco-core/src/optimizer/driver.rs`

The optimizer runs as a **fixed-point loop** on the [[Semantic/HirBuilder|HirProgram]] after [[HardwareAllocation]].

## Control Flow

```mermaid
stateDiagram-v2
    [*] --> ConstantFolding: iteration start
    ConstantFolding --> Specialization
    Specialization --> Inlining
    Inlining --> DeadCodeElimination
    DeadCodeElimination --> CheckChanged

    state CheckChanged <<choice>>
    CheckChanged --> ConstantFolding: any pass changed (max 20)
    CheckChanged --> [*]: no change

    note right of Inlining: Returns false<br/>Live correctness bug

    state ConstantFolding {
        [*] --> Eval_bodies: walk init_bodies + proc_bodies
        Eval_bodies --> Fold_const: const node found
        Fold_const --> Eval_bodies
        Eval_bodies --> [*]
    }

    state DeadCodeElimination {
        [*] --> Mark_live: always-live constructs
        Mark_live --> Sweep: propagate liveness
        Sweep --> Remove_dead: delete dead statements
        Remove_dead --> [*]
    }
```

Each iteration runs all four passes in sequence. The loop terminates when no pass reports a change or after 20 iterations.

## Passes

### [[Optimizer/ConstantFolding]]
Bottom-up constant evaluation over `init_bodies` and `proc_bodies`. Folds arithmetic, comparison, logical ops, `if` conditions. Preserves device-typed nodes.

### [[Optimizer/Specialization]] (Monomorphization)
Creates specialized copies of procedures called with all-constant arguments. Keyed by `(proc_id, constant_args_tuple)`. Only fires when every argument is a literal `Const` — device-typed arguments (always `BindRef`) never trigger specialization.

### [[Optimizer/Inlining]] (Stub)
**NO-OP.** Always returns `false`. This is a **live correctness bug**: device-typed proc parameters are never substituted with the caller's actual device binding. The lowerer falls back to default device ID 1 with zero diagnostic. See [[KnownIssues]].

### [[Optimizer/DeadCodeElimination]]
Liveness-based pass. Marks all `IntrinsicCall`, `Call`, and `Launch` as live. Removes dead bindings and unreachable specialized procs. Liveness is computed in **forward order** (use-after-define), which means early bindings may be incorrectly marked dead if their use comes later in the block.

## Ordering

```
Iteration:
   1. ConstantFolding — exposes more constant args
   2. Specialize — creates copies for constant calls
   3. Inline (stub) — would inline remaining calls
   4. DCE — removes dead code from previous passes
   → Repeat if any pass changed the program
```

**Note on convergence:** The cap prevents infinite loops but emits no warning if the fixed point isn't reached. With inline being a permanent no-op and specialize/DCE interacting, a pass loop that oscillates runs silently to cap and stops.

**Note on dead code:** A second driver entry point exists at `optimizer::passes::run_all()` with an unbounded `loop` (no iteration cap). It is never called from production code — dead code. See [[KnownIssues]].
