# Plan: inline pass

**Phase:** 25
**Date:** 2026-07-10
**Status:** drafted
**Workflow:** standard (plan → execute → verify)

## Decision Trace

| Decision | Topic | Value |
|----------|-------|-------|
| D-01 | Inline heuristic | Single call site, ≤10 exprs, non-recursive, const args only |
| D-02 | Expression rebasing | Add `caller.exprs.len()` offset to all callee expression IDs |
| D-03 | Parameter substitution | Follow specialize::block_subst_binds pattern |
| D-04 | Integration | Returns `bool`, already in fixpoint loop |
| D-05 | Scope | Proc bodies only, not InitBody or Route/Automation |

## Wave Structure

```
Wave 1 (Rebase infrastructure)
  inline.rs: rebase_block(), rebase_stmt(), rebase_expr(), rebase_id()
  These are the core helpers for shifting expression IDs
       │
       ▼
Wave 2 (Inline decision + parameter substitution)
  inline.rs: should_inline() heuristic
  inline.rs: subst_params_with_consts() — BindRef→Const for params
       │
       ▼
Wave 3 (Inline execution)
  inline.rs: inline_call() — clone, rebase, substitute, merge pools, replace call site
       │
       ▼
Wave 4 (apply() + integration)
  inline.rs: apply() — build call graph, collect inlinable sites, perform inlining
  Already wired into run_all() — no mod.rs changes needed
       │
       ▼
Wave 5 (Tests)
  inline.rs tests: inline_no_op, inline_const_args, inline_single_call_site,
  inline_skipped_self_recursive, inline_skipped_large_body
```

---

## Wave 1: Rebase Infrastructure

**Files:** `recode/passes/inline.rs`
**D-XX trace:** D-02
**Estimated effort:** ~60 lines

### Step 1.1 — rebase_id()

```rust
/// Add `offset` to an `Id<T>` index.
fn rebase_id<T>(id: Id<T>, offset: usize) -> Id<T> {
    Id::new(id.index() + offset)
}
```

### Step 1.2 — rebase_expr()

Walk all HirExprKind variants and add `offset` to every stored `Id<HirExpr>`:

```rust
fn rebase_expr(kind: &mut HirExprKind, offset: usize) {
    match kind {
        HirExprKind::Call { args, .. } | HirExprKind::MakeComposite { args, .. } => {
            // Arc::make_mut to get mutable access, rebase each arg
        }
        HirExprKind::Binary { lhs, rhs, .. } => { *lhs = rebase_id(*lhs, offset); *rhs = rebase_id(*rhs, offset); }
        HirExprKind::Unary { operand, .. } => { *operand = rebase_id(*operand, offset); }
        HirExprKind::If { cond, then, else_, .. } => { /* rebase cond, then, else_ */ }
        HirExprKind::FieldAccess { receiver, .. } => { *receiver = rebase_id(*receiver, offset); }
        HirExprKind::Block(block) => { rebase_block(block, offset); }
        HirExprKind::IntrinsicCall(ic) => match ic {
            // Rebase device, speed, n for each variant
            IntrinsicCall::TurnoutThrow { device } | ... => { *device = rebase_id(*device, offset); }
            IntrinsicCall::LocoForward { device, speed } | ... => {
                *device = rebase_id(*device, offset);
                *speed = rebase_id(*speed, offset);
            }
        }
        HirExprKind::Const(_) | HirExprKind::BindRef { .. } => {} // leaf nodes
    }
}
```

### Step 1.3 — rebase_stmt() and rebase_block()

```rust
fn rebase_block(block: &mut HirBlock, offset: usize) {
    for stmt in &mut block.stmts {
        rebase_stmt(stmt, offset);
    }
    if let HirTerminator::Expr(id) = &mut block.terminator {
        *id = rebase_id(*id, offset);
    }
}

fn rebase_stmt(stmt: &mut HirStmt, offset: usize) {
    match stmt {
        HirStmt::Expr(id) | HirStmt::Binding { value: id, .. }
        | HirStmt::Launch { call: id } | HirStmt::Fork { call: id } => {
            *id = rebase_id(*id, offset);
        }
        HirStmt::Block(block) => rebase_block(block, offset),
        HirStmt::Send { loco, call } => {
            *loco = rebase_id(*loco, offset);
            *call = rebase_id(*call, offset);
        }
    }
}
```

### Verification

- `cargo build -p rail-core` passes
- Rebase functions are called but not yet wired — no behavioral change

---

## Wave 2: Inline Decision + Parameter Substitution

**Files:** `recode/passes/inline.rs`
**D-XX trace:** D-01, D-03
**Estimated effort:** ~40 lines

### Step 2.1 — should_inline()

```rust
const INLINE_THRESHOLD: usize = 10;

fn should_inline(program: &HirProgram, caller: Id<ProcDef>, site: &CallSite) -> bool {
    // 1. Not self-recursive: caller != site.target
    // 2. Callee exists in proc_bodies
    // 3. Callee body is small: callee.body.exprs.len() <= INLINE_THRESHOLD
    // 4. Callee has no params: callee.params.is_empty()
    //    OR all args at the call site are Const values
}
```

For the const-args check:
```rust
// Get the call expression from the caller's block
// Check that every arg is HirExprKind::Const(_)
```

### Step 2.2 — subst_params_with_consts()

Follow specialize's pattern (specialize.rs: `block_subst_binds`, `expr_subst_binds`):

```rust
/// Replace BindRef references to callee params with Const values from args.
fn subst_params_with_consts(block: &mut HirBlock, params: &[BindId], args: &[Value]) {
    // Build a mapping: param BindId → Const Value
    // Walk all expressions in block
    // When finding HirExprKind::BindRef { id: bind_id, .. }:
    //   If bind_id matches a param, replace with HirExprKind::Const(value)
}
```

### Verification

- `cargo build -p rail-core` passes
- Functions are called but inlining not yet performed — no behavioral change

---

## Wave 3: Inline Execution

**Files:** `recode/passes/inline.rs`
**D-XX trace:** D-01, D-02, D-03
**Estimated effort:** ~50 lines

### Step 3.1 — inline_call()

```rust
fn inline_call(program: &mut HirProgram, caller_id: Id<ProcDef>, site: &CallSite) -> bool {
    // 1. Get caller and callee from program
    // 2. Clone the callee's HirBlock
    // 3. Rebase all expression IDs in the clone by caller.body.exprs.len()
    // 4. If callee has params, substitute BindRefs with const values
    //    (extract values from the Call's args in caller's pool)
    // 5. Append rebased callee expressions to caller's pool
    //    for (_, expr) in callee_block.exprs.iter() {
    //        caller.body.exprs.insert(expr.clone());
    //    }
    // 6. Find the Call stmt position in caller's stmts
    // 7. Replace it with callee's stmts (using splice)
    // 8. Handle terminator: append callee's terminator expr as trailing stmt
    // 9. Return true
}
```

Key detail: The `Arc<[Id<HirExpr>]>` in `Call` and `MakeComposite` needs `make_mut()` for mutable access when rebasing. Or we rebuild the Arc after rebasing individual elements.

### Verification

- `cargo build -p rail-core` passes
- Inlining is wired but not yet triggered (need apply())

---

## Wave 4: apply() Integration

**Files:** `recode/passes/inline.rs`
**D-XX trace:** D-04, D-05
**Estimated effort:** ~35 lines

### Step 4.1 — apply()

```rust
pub fn apply(program: &mut HirProgram) -> bool {
    let cg = program.build_call_graph();
    let mut inlinable: Vec<(Id<ProcDef>, CallSite)> = Vec::new();

    // Collect inlinable call sites
    // For each callee with exactly one call site:
    for callee_id in cg.callers.keys() {
        let Some(sites) = cg.callers.get(callee_id) else { continue };
        if sites.len() != 1 { continue; }
        let site = sites[0];

        // Find which caller contains this site
        for caller_id in cg.callees.keys() {
            let Some(caller_sites) = cg.callees.get(caller_id) else { continue };
            if caller_sites.iter().any(|s| s.call_id == site.call_id) {
                if should_inline(program, caller_id, &site) {
                    inlinable.push((caller_id, site));
                }
                break;
            }
        }
    }

    // Execute inlining (stable iteration — collected first)
    let mut changed = false;
    for (caller_id, site) in &inlinable {
        if inline_call(program, *caller_id, site) {
            changed = true;
        }
    }
    changed
}
```

No changes needed to `passes/mod.rs` — `inline::apply()` is already called in the fixpoint loop.

### Verification

- `cargo build -p rail-core` passes
- Full integration: const_fold → specialize → inline → dce loop works

---

## Wave 5: Tests

**Files:** `recode/passes/inline.rs` (in-mod tests)
**D-XX trace:** D-01, D-05
**Estimated effort:** ~80 lines

### Step 5.1 inline_no_op

Program with no calls → apply() returns false, nothing changes.

### Step 5.2 inline_const_args

Caller calls callee with const args. Callee has 1 param, small body, 1 call site. After inline, call is replaced with callee body, BindRef substituted.

### Step 5.3 inline_single_call_site

Callee with no params, called once from caller. After inline, caller has callee's statements.

### Step 5.4 inline_skipped_self_recursive

Proc that calls itself → not inlined.

### Step 5.5 inline_skipped_large_body

Callee with >10 expressions → not inlined.

### Step 5.6 inline_skipped_multi_call_site

Callee called from two different procs → not inlined.

### Verification

```
cargo test -p rail-core    # zero errors
```

---

## Acceptance Criteria Checklist

- [ ] D-01: `should_inline()` checks single call site, small body, non-recursive
- [ ] D-01: Const-args-only restriction for procs with params
- [ ] D-02: `rebase_block()` correctly shifts all expression IDs by offset
- [ ] D-03: `subst_params_with_consts()` replaces BindRef with Const values
- [ ] D-04: `apply()` returns `true` when inlining performed, `false` otherwise
- [ ] D-04: Fixpoint loop in `run_all()` converges (inline stops after 1 iteration)
- [ ] D-05: Only Proc bodies inlined (not InitBody, Route, Automation)
- [ ] 6 tests covering: no-op, const args, single-site, self-recursive, large, multi-site
- [ ] `cargo build -p rail-core` clean
- [ ] `cargo test -p rail-core` passes

---

## File Summary

| # | File | Change | Est. Lines | D-XX |
|---|------|--------|-----------|------|
| 1 | `recode/passes/inline.rs` | Full implementation: rebase, should_inline, subst, inline_call, apply | ~220 | D-01–D-05 |
| **Total** | | | **~220 lines** | |

No changes needed to `hir.rs`, `id_vec.rs`, or `mod.rs` — the CallGraph is already on HirProgram, and `inline::apply()` is already wired.
