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
Audit the optimizer module of the rail compiler at /home/pontes/rail for architecture and code quality.

Thoroughness: very thorough

## Modules to audit

### rail-core/src/optimizer/mir.rs (900+ lines)
- MIR type definitions (TempId, Value, Op, Instruction, Terminator, BlockId, BasicBlock, Cfg, MirProgram)
- MirLower (HIR → MIR lowering)
- MirVerify (MIR type checking)

**Audit for:**
1. TempId: simple u32 counter — should it be a slotmap key? Any overflow concerns?
2. Value::Const(Literal) — should Const carry a Ty like Temp does?
3. Terminator::Return — should it carry the return value's TempId for return type checking?
4. BlockId is a slotmap key — good fit? SlotMap vs Vec for dense block allocation?
5. Cfg.ret_ty added in Phase 6a — is this the right approach? Should Cfg track more metadata?
6. MirLower: returns Value (infallible) but panics on invariants — should be Result (HIGH)
7. MirLower::new() — needs Default impl (clippy warning)
8. MirVerify::new() — needs Default impl (clippy warning)
9. MirVerify verify() returns Vec<String> — should use a proper error type?
10. Explicit auto deref at line 451
11. collapsible_if at lines 627, 634, 647, 699
12. ensure_temp helper — good pattern?
13. lower_if returning (Value, &mut BlockId) — is the mutable reference pattern clean?
14. 900+ lines — should it be split into separate files?

### rail-core/src/optimizer/passes.rs
- Empty placeholder for future optimization passes

**Audit for:**
- Is an empty placeholder useful or should it be created when needed?

For each finding, return:
- Severity: HIGH / MEDIUM / LOW / INFO
- Category: data-structures / type-safety / invariants / best-practices / compiler-patterns / dead-code
- Description
- Recommendation
- Effort: small / medium / large

---

ASSISTANT:
Let me check a few more things before compiling the audit.

---

ASSISTANT:
Now I have all the data I need. Let me compile the full audit.

---

ASSISTANT:
## Audit Report: `rail-core/src/optimizer/` Module

---

### Finding 1: `TempId` is a plain `u32` counter — overflow is academic, but purity concern remains

- **Severity:** INFO
- **Category:** data-structures
- **File:** `mir.rs:17-18`, `mir.rs:136-137`

`TempId(u32)` with `next_temp: u32` increments per lowering session. Overflow at 2³² temps is unreachable for any real Rail program (parser limits, memory constraints). A slotmap key would be wrong here — temps are not stored in a slotmap; they're referenced by value in instruction operands.

**Recommendation:** Leave as-is. If you ever want to detect stale TempIds after transformations, wrap in a `new_key_type!` without a backing slotmap (just for the type safety / no-implicit-cast benefit).

**Effort:** small (three-line key type + rename `TempId(u32)` → `TempId`)

---

### Finding 2: `Value::Const(Literal)` carries no type — lossy representation

- **Severity:** MEDIUM
- **Category:** type-safety
- **File:** `mir.rs:22-27`

```rust
pub enum Value<'tcx> {
    Const(Literal),       // ← no type info
    Temp(TempId, Ty<'tcx>),
}
```

`Value::Const` drops the type that was available at the HIR level (`expr.ty`). This means `MirVerify::get_type()` returns `None` for all Const values (line 574-578), making verification of binary/unary ops on constants impossible without an extra side table.

**Impact:** A buggy lowering pass could emit `Op::Binary { op: And, lhs: Const(Int(42)), rhs: Const(Bool(true)) }` and MirVerify would not catch it because both operands return `None` from `get_type`.

**Recommendation:** Add a `Ty<'tcx>` field to `Value::Const`:

```rust
pub enum Value<'tcx> {
    Const(Literal, Ty<'tcx>),
    Temp(TempId, Ty<'tcx>),
}
```

The lowerer already has `expr.ty` available at every Const emission site. This change would:
1. Let `get_type` always return `Some` for any value
2. Remove the `None` special-casing throughout MirVerify
3. Enable full type checking of all operations

**Effort:** medium (add type at each Const construction site in `lower_expr` + remove `None` branches in MirVerify)

---

### Finding 3: `Terminator::Return` carries no return value reference

- **Severity:** MEDIUM
- **Category:** invariants
- **File:** `mir.rs:80-82`

```rust
pub enum Terminator {
    Return,
    Jump(BlockId),
    Branch { cond: TempId, then_block: BlockId, else_block: BlockId },
}
```

`Return` does not name the TempId holding the return value. The MIR representation of a procedure has no explicit edge from the terminator to the result value. This means:
- MirVerify can only check `ret_ty != Unknown` (line 634-638), not that the *actual returned value* matches the declared return type
- Any downstream pass (codegen, inlining) must guess which temp is the return value by looking at the last instruction's `dst`
- The Cfg currently solves this with `ret_ty` metadata, but there's no data-flow connection

**Recommendation:** Change to `Return(TempId)`:

```rust
pub enum Terminator {
    Return(TempId),
    // ...
}
```

Update the lowerer to thread the result temp through to `Terminator::Return`. This also enables dead-code elimination (if a temp is computed but never returned or branched on, it's dead).

**Effort:** medium (lowering changes in `lower_item` to track last result temp + update MirVerify + test updates)

---

### Finding 4: `BlockId` as slotmap key — good fit

- **Severity:** INFO
- **Category:** data-structures
- **File:** `mir.rs:93-96`

`new_key_type!` generates a strongly-typed handle. SlotMap provides stable references under insertion/deletion, which matters for transformation passes that may add/remove blocks. `Vec` would invalidate indices on insertion and make removal O(n). The slotmap is the right choice.

**Note:** The `SlotMap` is used as `slotmap::SlotMap` (fully qualified at line 109) rather than imported at the top. Consistent with the rest of the file.

---

### Finding 5: `Cfg.ret_ty` — minimal approach, but misses param types and result data-flow

- **Severity:** INFO (for now)
- **Category:** compiler-patterns
- **File:** `mir.rs:106-111`

```rust
pub struct Cfg<'tcx> {
    pub entry_block: BlockId,
    pub blocks: slotmap::SlotMap<BlockId, BasicBlock<'tcx>>,
    pub ret_ty: Option<Ty<'tcx>>,
}
```

`ret_ty` is sufficient for return-type verification (alongside Finding 3's `Return(TempId)`). What's missing:
- **Param types**: not stored on Cfg, only used ephemerally during lowering. Inlining or inter-procedural passes will need them.
- **Block ordering**: SlotMap iteration order is insertion order, not control-flow order. A `dominator_tree` or `post_order` cache would accelerate future passes.

**Recommendation:** Add `params: Vec<(Spur, Ty<'tcx>)>` to Cfg now (it's cheap and prevents a refactor later). Defer dominator structures.

**Effort:** small (add field + populate during lowering)

---

### Finding 6: `MirLower::lower()` panics on invariants instead of returning `Result` — **HIGH**

- **Severity:** HIGH
- **Category:** invariants
- **File:** `mir.rs:325-329`, line 387

```rust
// line 325-329
let src = self.locals.get(name).copied()
    .expect("all names resolved in type-checked HIR; qed");
// line 387
_ => panic!("all calls have direct callees in type-checked HIR; qed"),
```

Two `panic!`/`expect` calls in the lowering hot path. While both invariants are guaranteed by the type checker, a compiler must not crash on internal bugs — it should produce a diagnostic and abort gracefully. This violates the principle that every pass is a `Result`.

**Recommendation:** Change `lower` and all internal methods to return `Result<_, MirLowerError>`. Replace `expect`/`panic` with `Err(MirLowerError::UnresolvedName(name))` etc.

```rust
pub fn lower(&mut self, hir: &HirProgram<'tcx>) -> Result<MirProgram<'tcx>, LowerError>;
```

**Effort:** medium (define error enum + propagate through ~5 internal methods + adjust tests)

---

### Finding 7: `MirLower::new()` needs `Default` impl

- **Severity:** LOW
- **Category:** best-practices
- **File:** `mir.rs:144-152`

Clippy: `new_without_default`. Fix:

```rust
impl<'tcx> Default for MirLower<'tcx> {
    fn default() -> Self { Self::new() }
}
```

**Effort:** small

---

### Finding 8: `MirVerify::new()` needs `Default` impl

- **Severity:** LOW
- **Category:** best-practices
- **File:** `mir.rs:565-568`

Same as Finding 7 for MirVerify.

**Effort:** small

---

### Finding 9: `MirVerify::verify()` returns `Vec<String>` — fragile error reporting

- **Severity:** MEDIUM
- **Category:** type-safety
- **File:** `mir.rs:607`

```
pub fn verify(&self, _cfg: &Cfg<'tcx>) -> Vec<String>
```

String-based errors cannot be matched on, machine-parsed, or associated with source locations. The format leaks implementation details to callers. The type checker uses `Vec<TypeError>` with structured variants — MIR verification should follow the same pattern.

**Recommendation:** Define:

```rust
#[derive(Debug)]
pub enum MirVerifyError {
    UndefinedTemp { block: BlockId, instr: TempId, used: TempId },
    TypeMismatch { block: BlockId, dst: TempId, details: String },
    UnknownReturnType { block: BlockId },
    // ...
}

pub fn verify(&self, cfg: &Cfg<'tcx>) -> Vec<MirVerifyError>;
```

**Effort:** medium (define enum + refactor ~12 `errors.push(format!(...))` sites + update tests)

---

### Finding 10: `explicit_auto_deref` at line 451

- **Severity:** LOW
- **Category:** best-practices
- **File:** `mir.rs:451`

```rust
op: Op::MakeComposite { ty: *ty, args: arg_vals },
```

Clippy: the `*` deref is unnecessary — `ty` is `Ty<'tcx>` which matches the field type directly. Remove `*`.
