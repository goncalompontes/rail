# Phase 2 Step 6: Produce HIR output from the TypeChecker

## Files to modify/create
1. Create `rail-core/src/semantic/hir.rs` — HIR types (HirProgram, HirItem, HirProcDef, HirBlock, HirStmt, HirExpr, HirExprKind)
2. Modify `rail-core/src/semantic/type_check.rs` — add HIR-building state, change signatures, produce HirProgram
3. Modify `rail-core/src/semantic/mod.rs` — add `pub mod hir`
4. Modify `rail-core/src/semantic/session.rs` — update compile() for new return type

## Implementation
1. Define HIR types in hir.rs (HirExprId, TyIdx, HirProgram, HirItem, HirProcDef, HirBlock, HirStmt, HirExpr, HirExprKind)
2. Add hir_exprs, hir_items, type_table fields to TypeChecker struct
3. Add record_type() helper
4. Change infer_expr to return (Ty, HirExprId), construct HirExpr per variant
5. Change infer_block to return (Ty, HirBlock), extract check_stmt method
6. Change check_proc to push HirItem::ProcDef to hir_items
7. Change check_program to return (Vec<TypeError>, HirProgram)
8. Update check_items to collect Startup HirItems
9. Update session.rs to destructure new return type
10. Update tests to destructure the tuple

## Verification
- cargo build -p rail-core should succeed
- cargo test -p rail-core should pass
