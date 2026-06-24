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
Create a detailed implementation plan for Phase 4a of the rail compiler at /home/pontes/rail.

## Phase 4a: HIR Expression Lowering to MIR

### Context from Codebase

**HIR types** (rail-core/src/semantic/hir.rs):
```rust
HirProgram<'tcx> { items: Vec<HirItem>, hir_exprs: Vec<HirExpr>, type_table: Vec<Ty<'tcx>> }
HirItem::ProcDef { name: Spur, params: Vec<(Spur, TyIdx)>, ret_ty: Option<TyIdx>, body: HirBlock }
HirItem::Startup(HirBlock)
HirBlock { stmts: Vec<HirStmt> }
HirStmt::Expr(HirExprId) | Block(HirBlock) | Binding { name: Spur, value: HirExprId }
HirExpr { kind: HirExprKind, ty: TyIdx }
HirExprKind::Lit(Literal) | Path(Spur) | Binary { op, lhs, rhs } | Unary { op, operand }
  | If { cond, then, else_ } | Block(HirBlock) | Call { callee, args }
  | MethodCall { callee, method, args } | Field { receiver, name } | Paren(HirExprId)
```

**Pipeline entry** (rail-core/src/semantic/session.rs):
- `Session::compile()` returns `CompileOutput<'bump, 'tcx>` containing `hir: HirProgram<'tcx>`
- Pipeline comment: `parse → resolve → type-check → monomorphize → codegen`
- No MIR step yet

**Module structure** (rail-core/src/semantic/mod.rs):
```rust
pub mod hir;
pub mod resolution;
pub mod session;
pub mod type_check;
```

### Design Decisions (D-05 through D-09)

D-05: Multi-phase rollout — Phase 4a = expressions → MIR instructions only
D-06: MIR embeds Ty directly (not TyIdx)
D-07: MIR data structures:
  - `TempId` — typed identifier for temporaries
  - `Value` — `Const(Literal)` or `Temp(TempId)`
  - `Op` — enum of all operations
  - `Instruction { dst: TempId, op: Op }`
  - `BasicBlock` — slotmap keyed by `BlockId`, contains `Vec<Instruction> + Terminator`
  - `Terminator` — `Return`, `Jump(BlockId)`, `Branch { cond: TempId, then: BlockId, else_: BlockId }`, `Unreachable`
  - `Cfg` — entry BlockId + SlotMap<BlockId, BasicBlock>
  - Extensible design
D-08: No Phi in Phase 4a — shared-temp for if-else join
D-09: Verification — per-kind tests + smoke test + edge cases

### Available Crates (already in Cargo.toml)
- `slotmap = "1.1.1"` — for BlockId generations indices
- `lasso = "0.7.3"` — for Spur (name interning)
- `bumpalo = "3.20.3"` — type arena (Ty exists in it)
- `itertools = "0.15.0"` — iterator utilities

### What to Plan

Create a PLAN.md with the following structure. Use waves for parallelism where possible.

**Wave 1** — MIR type definitions (new file: `rail-core/src/semantic/mir.rs`)
- Define all MIR data structures per D-07
- `MirProgram<'tcx>` containing `HashMap<Spur, Cfg>` (one Cfg per proc/startup)
- `MirLower` struct with lowering entry point
- No dependencies on other files beyond what's already public

**Wave 2** — HIR→MIR lowering implementation (same file or separated)
- `MirLower::lower(&mut self, hir: &HirProgram<'tcx>) -> MirProgram<'tcx>`
- Lowering for each HirItem variant (ProcDef, Startup)
- Lowering for HirBlock → block of MIR instructions
- Lowering for HirStmt::Expr, HirStmt::Block, HirStmt::Binding
- Lowering for each HirExprKind variant:
  - Lit → Const value
  - Path → Temp(value) or resolved constant
  - Binary → Instruction with BinaryOp
  - Unary → Instruction with UnaryOp
  - If → diamond CFG with shared temp (D-08)
  - Block → inline block stmts
  - Call → Instruction with Call
  - MethodCall → Instruction with MethodCall (callee becomes receiver)
  - Field → Instruction with Field
  - Paren → pass through
- TempId allocation via simple counter
- Type embedding: resolve `TyIdx → Ty<'tcx>` via `hir.type_table`, embed `Ty<'tcx>` in MIR values

**Wave 3** — Module registration
- Add `pub mod mir;` to `rail-core/src/semantic/mod.rs`

**Wave 4** — Pipeline wiring (optional for Phase 4a, can be deferred)
- Add `mir: MirProgram<'tcx>` to `CompileOutput` or expose separate entry point
- Run MIR lowering after type checking in `Session::compile()`

**Wave 5** — Tests
- Test helper: `lower_to_mir(source: &str) -> MirProgram` following the existing `type_check_to_hir` pattern
- Per-kind tests: one per HirExprKind variant with exact MIR structure assertions
- Smoke test: trivial proc → lower → verify Cfg has expected blocks
- Edge cases: empty block, deeply nested if, unit-typed expression

### Format

For each step, specify:
- Step title
- D-XX decision trace
- File(s) to create/modify
- Task description (what exactly to implement)
- Key types/functions to define
- Verification criteria

Return the full PLAN.md content.

---

ASSISTANT:
Now I have all the context I need. Let me create the comprehensive plan.

---

ASSISTANT:
Plan written to `.planning/phases/phase-4/PLAN.md` (22,730 bytes).

## Summary

The plan covers 9 steps across 3 waves:

**Wave 1 — MIR type definitions (Step 1)**
- New file `rail-core/src/semantic/mir.rs` with all MIR types per D-07
- `TempId`, `Value<'tcx>`, `Op<'tcx>`, `Instruction<'tcx>`, `Terminator`, `BasicBlock<'tcx>`, `Cfg<'tcx>`, `MirProgram<'tcx>`
- `slotmap::new_key_type!` for `BlockId`

**Wave 2 — Lowering implementation (Steps 2–6)**
- `MirLower<'tcx>` struct with `lower(&mut self, hir) -> MirProgram`
- All `HirExprKind` variants lowered to MIR instructions
- `If` → diamond CFG with shared temp join (no Phi, per D-08)
- `Path` → look up in locals map (params and bindings)
- `Value::Const` for literals, `Value::Temp` for computed values
- `Ty<'tcx>` embedded in `Value::Temp` (per D-06)

**Wave 3 — Registration + Tests (Steps 7–8)**
- `pub mod mir` in `mod.rs`
- `lower_to_mir` test helper following the existing `type_check_to_hir` pattern
- 14 tests: per-kind smoke tests + edge cases (empty, no-else, startup, method calls, field access, nesting, multi-stmt)

**Deferred** — pipeline wiring in `session.rs` (Step 9, optional for Phase 4a). The `MirLower::lower()` entry point is callable directly from tests without touching `CompileOutput`.

No existing code is modified except `mod.rs` (one line addition). The entire change is additive.

Review the plan and say "go" when ready to implement.
</conversation_update>
