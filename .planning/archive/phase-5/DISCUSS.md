# Phase 5 Discussion: Composite Instantiation Lowering

**Phase:** 5  
**Date:** 2026-06-24  
**Topic:** Lowering `new Type(...)` and `new Type { ... }` from AST through HIR to MIR

## Preflight Evidence Used

- Prior decisions: D-05 (multi-phase MIR: composites in Phase 5), D-07 (MIR Op enum), D-08 (no-Phi)
- AST has `BindingKind::Init(InitExpr { ty, kind: Positional(args) | Named(fields) })` at `ast.rs:582-610`
- HIR has NO MakeComposite — `HirExprKind` has Lit, Path, Binary, Unary, If, Block, Call, MethodCall, Field, Paren at `hir.rs:68-109`
- MIR Op has Binary, Unary, Call, MethodCall, Field, Copy — NO MakeComposite at `optimizer/mir.rs:31-61`
- Type checker handles `BindingKind::Init` at `type_check.rs:443-473` — validates args, records type, but produces NO HIR node
- Top-level bindings are NOT represented in HIR currently — `HirItem` only has `ProcDef` and `Startup`
- Top-level `const` bindings live only in `decl_types` map, are NOT lowered to MIR
- EXRAIL is data-only: no runtime composite construction

## Decisions

D-11: **Op::MakeComposite** — One MIR variant for composite construction: `Op::MakeComposite { ty: Ty<'tcx>, args: Vec<Value<'tcx>> }`. Named construction (`new Type { field1: val1 }`) is resolved to positional order during lowering. The MIR sees only positional args.

D-12: **HirExprKind::MakeComposite** — Composite construction gets its own expression kind in HIR: `HirExprKind::MakeComposite { ty: Ty<'tcx>, args: Vec<HirExpr<'tcx>> }`. This mirrors the MIR Op directly and keeps the representation uniform across the HIR to MIR lowering step.

D-13: **Named-to-positional resolution in type checker** — Named field initialization is resolved to positional order during HIR production (in the type checker), not deferred to MIR lowering. The type checker has access to the composite definition and its field order. This avoids carrying field-name information through MIR.

D-14: **HirItem::Binding for top-level init bindings** — Top-level `let c = new Point(1, 2)` must produce a HIR item. Add `HirItem::Binding { name: Spur, value: HirExpr<'tcx> }` so the init expression's `HirExprKind::MakeComposite` is carried through HIR and can be lowered to MIR.

## Constraints

C-01: **EXRAIL const-eval requirement** — Since EXRAIL doesn't support runtime composite values, MakeComposite operations must be compile-time evaluable. All args to MakeComposite must be `Value::Const`. The MIR lowering should verify this (or the optimizer pass should fold them). This is a heads-up for future phases: composite construction will need constant propagation before codegen.

## Answered Recommendations

RQ-01: MakeComposite MIR representation — a single `Op::MakeComposite { ty, args }` variant with positional args (D-11)
RQ-02: HIR representation — `HirExprKind::MakeComposite` as a dedicated expression kind (D-12)
RQ-03: Named resolution timing — resolved to positional during type checking / HIR production (D-13)
RQ-04: Top-level binding representation — `HirItem::Binding` added to HIR enum (D-14)

## Suppressed Questions

- "Does MIR already have composite operations?" → answered by: `optimizer/mir.rs` Op enum — no MakeComposite
- "Does HIR already have composite construction?" → answered by: `semantic/hir.rs` HirExprKind — no MakeComposite
- "Does EXRAIL support runtime composite values?" → answered by: EXRAIL spec knowledge (data-only format)
- "How are top-level bindings handled in HIR currently?" → answered by: `type_check.rs` — only `decl_types` map, not in HIR items
- "How is `BindingKind::Const` handled in the type checker?" → answered by: `type_check.rs:437-441` — `infer_expr` + `decl_types.insert`, no HIR item

## Open Questions

### Topic 3: Field value expression lowering

How do field value expressions inside `new Type { field1: ident, field2: new Other(...) }` map to HIR?

The AST has two `FieldValue` variants:
- `FieldValue::Ref(Ident)` — references an existing binding by name
- `FieldValue::Inline(InitExpr)` — inline nested instantiation

These map naturally to HIR:
- `Ref(ident)` → `HirExprKind::Path(ident)` (name reference resolved to the binding)
- `Inline(init)` → recursive `HirExprKind::MakeComposite`

The design question is about the **integration point** in the type checker.

Currently, `BindingKind::Init` handling happens in `check_items` (top-level items, line 443) where there's no HIR return path — the handler only validates and records types. Block-level bindings go through `check_stmt` (line 606) which calls `Stmt::Binding => self.infer_expr(value, decl_types)`, but `infer_expr` can't handle InitExpr because AST has no `ExprKind::Init`.

**Proposed approach:** Create a dedicated `check_init_expr` method on `TypeChecker` that:
1. Takes an `InitExpr` and the current `decl_types`
2. Resolves named fields to positional order using the composite definition
3. Recursively type-checks field values as HIR expressions
4. Returns `HirExpr<'tcx>` with `kind: HirExprKind::MakeComposite`

This method would be called from:
- The top-level `BindingKind::Init` handler, which would then produce `HirItem::Binding { name, value }` and push it to `hir_items`
- A new arm for init bindings in `check_stmt`

---

Question:
