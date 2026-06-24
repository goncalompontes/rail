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
Record the decision and continue with the final topic.

## Decision Captured

D-12: **HirExprKind::MakeComposite** — Add new HIR expression variant for composite construction. Implement via dedicated `check_init_expr` method on `TypeChecker`, producing `HirExpr { kind: HirExprKind::MakeComposite { ty, args }, ty }`. MIR lowering matches this to `Op::MakeComposite`.

### Final Topic: Verification

What tests make Phase 5 "done"? Ask about:
- Unit tests for `check_init_expr` (positional args, named args, empty composite)
- MIR lowering tests (make sure Op::MakeComposite is emitted correctly)
- Composite definition in HirItem::Composite
- Edge cases: singletons, nested inlines, zero-field composites

---

ASSISTANT:
Question:
What test coverage defines Phase 5 as complete?

Recommendation:
Add test files covering four layers:

1. **`check_init_expr` unit tests** (in `type_check.rs`'s `#[cfg(test)]` block) — positional args, named args resolved to positional, empty composite (`new EmptyStruct {}`), type mismatch in field, unknown field name, recursive inline `new Outer { inner: new Inner(1) }`

2. **MIR lowering tests** (in `optimizer/` or `tests/`) — verify `Op::MakeComposite { ty, args }` is emitted for the HIR node, with correct `ty` and positional `args` ordering, for top-level `let` bindings and block-level `let`

3. **Integration snapshot tests** (`tests/` directory, full pipeline: parse → type-check → lower → MIR dump) — small `.rail` programs with composite construction, captured as snapshot output so regressions are caught automatically

4. **Edge case tests** — zero-field composites, singletons (one field), nested inlines 3 deep, composite in `startup` block, using a composite value as a field value (`new Point(new Inner(1), 2)`)

Rationale:
- The type checker (`check_init_expr`) is new code requiring unit coverage for named→positional resolution logic
- MIR lowering is the core output of Phase 5 — tests must confirm the `Op::MakeComposite` is correctly emitted
- Integration tests catch pipeline-wide breakage (type checker changes affect downstream lowering)
- Edge cases identified during design (singletons, zero-field, nested inlines) are the most likely source of bugs

Default if no response:
Proceed with the four-layer coverage described above. Write test files, run `cargo test`, and verify all pass before marking Phase 5 complete.
</conversation_update>
