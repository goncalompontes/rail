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
Implement the `check_init_expr` method on TypeChecker in the rail compiler at /home/pontes/rail.

## Context

**File**: `rail-core/src/semantic/type_check.rs`

The type checker currently handles `BindingKind::Init(init)` at lines 396-400 (phase 1, type recording) and lines 443-473 (phase 2, arg validation). Phase 2 currently validates args but produces NO HIR — it doesn't push any HirItem or HirExpr.

The new `HirItem::Binding` and `HirExprKind::MakeComposite` variants were added to `hir.rs` in Step 1. The MIR already has `Op::MakeComposite` from Step 3.

## What to implement

### 1. Add error variants to TypeErrorKind

Add these new error variants to `TypeErrorKind`:
```rust
/// Wrong number of arguments to a composite constructor.
InitArgCount {
    name: Spur,
    expected: usize,
    found: usize,
},
/// Argument type mismatch in a composite constructor.
InitArgType {
    index: usize,
    expected: Ty<'tcx>,
    found: Ty<'tcx>,
},
/// Unknown field name in named initialization.
InitUnknownField {
    name: Spur,
},
```

Add match arms to the `Display for TypeError` impl for each new variant.

### 2. Add `check_init_expr` method

```rust
/// Type-check an `InitExpr` and produce the corresponding HIR.
///
/// Handles both positional and named field initialization.
/// Named fields are resolved to positional order using the
/// composite's field declaration order.
fn check_init_expr(
    &mut self,
    init: &'bump InitExpr<'bump>,
    decl_types: &mut HashMap<NodeId, Ty<'tcx>>,
) -> HirExpr<'tcx> {
    let ty = self.resolve_type_to_ty(&init.ty);
    
    // Look up the composite definition to get field order and types.
    // The composite's field list is available through the AST modules.
    // We need to find the composite definition by its Spur name.
    // 
    // Strategy: search self.modules for the composite definition
    // matching init.ty's name. Resolve the Type to a Spur, then
    // find the CompositeDef in any module.
    let fields = self.find_composite_fields(&init.ty);
    
    match &init.kind {
        InitKind::Positional(args) => {
            // Check arg count matches field count
            if let Some(expected_fields) = &fields {
                if args.len() != expected_fields.len() {
                    // Get composite name from init.ty
                    let name = match &init.ty {
                        // init.ty is a Type — resolve to name
                        ...
                    };
                    self.errors.push(TypeError {
                        kind: TypeErrorKind::InitArgCount {
                            name,
                            expected: expected_fields.len(),
                            found: args.len(),
                        },
                        span: init.span,
                    });
                }
            }
            
            // Type-check each arg against the corresponding field type
            let hir_args: Vec<HirExpr<'tcx>> = args.iter().enumerate().map(|(i, arg)| {
                let hir_expr = self.infer_expr(arg, decl_types);
                if let Some(expected_fields) = &fields {
                    if i < expected_fields.len() {
                        let field_ty = self.resolve_type_to_ty(&expected_fields[i].ty);
                        if hir_expr.ty != field_ty {
                            self.errors.push(TypeError {
                                kind: TypeErrorKind::InitArgType {
                                    index: i,
                                    expected: field_ty,
                                    found: hir_expr.ty,
                                },
                                span: ...,
                            });
                        }
                    }
                }
                hir_expr
            }).collect();
            
            HirExpr {
                kind: HirExprKind::MakeComposite { ty, args: hir_args },
                ty,
            }
        }
        InitKind::Named(fields) => {
            // Resolve named fields to positional order
            // Build a map: field_name → field_value
            let mut field_map: HashMap<Spur, &FieldValue> = HashMap::new();
            for field in *fields {
                field_map.insert(field.name.name, &field.value);
            }
            
            // Reorder according to composite declaration order
            let hir_args: Vec<HirExpr<'tcx>> = if let Some(expected_fields) = &fields {
                expected_fields.iter().enumerate().map(|(i, expected_field)| {
                    let field_name = expected_field.name.name;
                    match field_map.get(&field_name) {
                        Some(field_value) => {
                            match field_value {
                                FieldValue::Ref(ident) => {
                                    // Reference to an existing binding
                                    let ty = decl_types.get(&ident.id)
                                        .copied()
                                        .unwrap_or(self.unknown_ty);
                                    // Check type matches field type
                                    let field_ty = self.resolve_type_to_ty(&expected_field.ty);
                                    if ty != field_ty {
                                        self.errors.push(TypeError {
                                            kind: TypeErrorKind::InitArgType {
                                                index: i,
                                                expected: field_ty,
                                                found: ty,
                                            },
                                            span: ...,
                                        });
                                    }
                                    HirExpr {
                                        kind: HirExprKind::Path(ident.name),
                                        ty,
                                    }
                                }
                                FieldValue::Inline(inner_init) => {
                                    // Recursive inline construction
                                    self.check_init_expr(inner_init, decl_types)
                                }
                            }
                        }
                        None => {
                            // Field not provided — error
                            self.errors.push(TypeError {
                                kind: TypeErrorKind::InitUnknownField {
                                    name: field_name,
                                },
                                span: ...,
                            });
                            // Return unknown-typed expression as placeholder
                            HirExpr {
                                kind: HirExprKind::Path(field_name),
                                ty: self.unknown_ty,
                            }
                        }
                    }
                }).collect()
            } else {
                vec![]
            };
            
            HirExpr {
                kind: HirExprKind::MakeComposite { ty, args: hir_args },
                ty,
            }
        }
    }
}
```

### 3. Add `find_composite_fields` helper

This method looks up the composite definition across all modules.

```rust
/// Find the field list for a composite type by resolving the type annotation.
fn find_composite_fields(&self, ty: &Type<'bump>) -> Option<&'bump [CompositeField<'bump>]> {
    match ty {
        Type::Path(path) => {
            let name = path.segments[0].name;
            // Search all modules for a composite with this name
            for module in self.modules.values() {
                for item in module.program.items {
                    if let ProgramItem::Composite(comp) = item {
                        if comp.name.name == name {
                            return Some(comp.fields);
                        }
                    }
                }
            }
            None
        }
        _ => None,
    }
}
```

### 4. Wire into check_items phase 2

In `check_items`, replace the `BindingKind::Init` handler (lines 443-473) with:

```rust
BindingKind::Init(init) => {
    let hir_expr = self.check_init_expr(init, decl_types);
    self.hir_items.push(HirItem::Binding {
        name: binding.name.name,
        value: hir_expr,
    });
    decl_types.insert(binding.id, hir_expr.ty);
}
```

### 5. Wire into check_stmt

In `check_stmt`, the `Stmt::Binding` arm currently calls `self.infer_expr(value, decl_types)`. This won't work for `InitExpr` values since there's no AST `ExprKind::Init`. 

The AST `Stmt::Binding` has `value: Expr<'bump>`, but `BindingKind::Init` wraps an `InitExpr` which is a different type from `Expr`. Looking at the AST structure more carefully:

Actually, looking at ast.rs, `Stmt::Binding` contains `value: Expr<'bump, S>` and `BindingKind` is only used at the `ProgramItem` level. Block-level `let` bindings use `Stmt::Binding { name, value: Expr }` where the value is always an `Expr`.

So `check_stmt` doesn't need changes for InitExpr — `InitExpr` only appears at the top level (ProgramItem). The block-level `let name = expr` is always a regular expression.

**This simplifies things**: only `check_items` needs the InitExpr wiring.

### Verify

```bash
cargo build -p rail-core 2>&1
```

Build should succeed. There may be unused import warnings.
