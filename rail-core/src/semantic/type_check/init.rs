//! Init-expression checking methods for the [`TypeChecker`].

use std::collections::HashMap;

use chumsky::span::SimpleSpan;
use lasso::Spur;

use crate::ast::{CompositeField, Expr, FieldInit, FieldValue, InitExpr, InitKind};
use crate::parser::NodeId;
use crate::semantic::hir::{HirExpr, HirExprKind};
use crate::semantic::ir::DefKind;
use crate::semantic::resolution::ResolvedDef;

use super::{TypeChecker, Ty, TypeError, TypeErrorKind};

impl<'bump, 'tcx> TypeChecker<'bump, 'tcx> {
    /// Type-check an `InitExpr` and produce the corresponding HIR.
    ///
    /// Handles both positional and named field initialization.
    /// Named fields are resolved to positional order using the
    /// composite's field declaration order.
    pub(super) fn check_init_expr(
        &mut self,
        init: &'bump InitExpr<'bump>,
        decl_types: &mut HashMap<NodeId, Ty<'tcx>>,
    ) -> HirExpr<'tcx> {
        let ty = self.resolve_type_to_ty(&init.ty);
        let fields = self.find_composite_fields(&init.ty);
        let hir_args = self.check_init_expr_field_args(init, fields, decl_types);
        HirExpr {
            kind: HirExprKind::MakeComposite { ty, args: hir_args },
            ty,
        }
    }

    /// Type-check a single field/value pair against the expected composite field type.
    ///
    /// Handles both positional (`InitKind::Positional`) and named
    /// (`InitKind::Named`) field initialization.
    fn check_init_expr_field_args(
        &mut self,
        init: &'bump InitExpr<'bump>,
        fields: Option<&'bump [CompositeField<'bump>]>,
        decl_types: &mut HashMap<NodeId, Ty<'tcx>>,
    ) -> Vec<HirExpr<'tcx>> {
        let name = init.ty.path.segments[0].name;
        let span = init.span;
        match &init.kind {
            InitKind::Positional(args) => {
                self.check_init_positional_args(args, fields, name, span, decl_types)
            }
            InitKind::Named(init_fields) => {
                self.check_init_named_fields(init_fields, fields, span, decl_types)
            }
        }
    }

    /// Type-check positional init args against composite field types.
    fn check_init_positional_args(
        &mut self,
        args: &'bump [Expr<'bump>],
        fields: Option<&'bump [CompositeField<'bump>]>,
        name: Spur,
        span: SimpleSpan,
        decl_types: &mut HashMap<NodeId, Ty<'tcx>>,
    ) -> Vec<HirExpr<'tcx>> {
        // Check arg count matches field count.
        if let Some(expected_fields) = fields
            && args.len() != expected_fields.len()
        {
            self.errors.push(TypeError {
                kind: TypeErrorKind::InitArgCount {
                    name,
                    expected: expected_fields.len(),
                    found: args.len(),
                },
                span,
            });
        }

        // Type-check each arg against the corresponding field type.
        args.iter()
            .enumerate()
            .map(|(i, arg)| {
                let hir_expr = self.infer_expr(arg, decl_types);
                if let Some(expected_fields) = fields
                    && i < expected_fields.len()
                {
                    let field_ty = self.resolve_type_to_ty(&expected_fields[i].ty);
                    if hir_expr.ty != field_ty {
                        self.errors.push(TypeError {
                            kind: TypeErrorKind::InitArgType {
                                index: i,
                                expected: field_ty,
                                found: hir_expr.ty,
                            },
                            span: arg.span,
                        });
                    }
                }
                hir_expr
            })
            .collect()
    }

    /// Type-check named fields against composite field types.
    fn check_init_named_fields(
        &mut self,
        init_fields: &'bump [FieldInit<'bump>],
        fields: Option<&'bump [CompositeField<'bump>]>,
        span: SimpleSpan,
        decl_types: &mut HashMap<NodeId, Ty<'tcx>>,
    ) -> Vec<HirExpr<'tcx>> {
        // Build a map: field_name -> field_value
        let mut field_map: HashMap<Spur, &FieldInit<'bump>> = HashMap::new();
        for field in init_fields {
            field_map.insert(field.name.name, field);
        }

        // Reorder according to composite declaration order.
        if let Some(expected_fields) = fields {
            expected_fields
                .iter()
                .enumerate()
                .map(|(i, expected_field)| {
                    let field_name = expected_field.name.name;
                    if let Some(field_init) = field_map.get(&field_name) {
                        match &field_init.value {
                            FieldValue::Ref(ident) => {
                                // Resolve the name reference through the resolution map.
                                // `ident.id` is the NodeId of the *reference occurrence*,
                                // but `decl_types` is keyed by the *definition's* NodeId.
                                // The resolution map bridges this gap.
                                let val_ty = self
                                    .resolutions
                                    .get(&ident.id)
                                    .and_then(|def| match def {
                                        ResolvedDef::Binding(def_id)
                                        | ResolvedDef::Param(def_id)
                                        | ResolvedDef::CompositeField(def_id) => {
                                            decl_types.get(def_id).copied()
                                        }
                                        _ => None,
                                    })
                                    .unwrap_or(self.unknown_ty);
                                // Check type matches field type.
                                let field_ty = self.resolve_type_to_ty(&expected_field.ty);
                                if val_ty != field_ty {
                                    self.errors.push(TypeError {
                                        kind: TypeErrorKind::InitArgType {
                                            index: i,
                                            expected: field_ty,
                                            found: val_ty,
                                        },
                                        span: field_init.span,
                                    });
                                }
                                let field_def_kind = self
                                    .typed_defs
                                    .get(&ident.id)
                                    .copied()
                                    .unwrap_or(DefKind::Builtin);
                                HirExpr {
                                    kind: HirExprKind::Path(field_def_kind, ident.name),
                                    ty: val_ty,
                                }
                            }
                            FieldValue::Inline(inner_init) => {
                                // Recursive inline construction.
                                self.check_init_expr(inner_init, decl_types)
                            }
                        }
                    } else {
                        // Field not provided — error.
                        self.errors.push(TypeError {
                            kind: TypeErrorKind::InitUnknownField { name: field_name },
                            span,
                        });
                        // Return unknown-typed expression as placeholder.
                        HirExpr {
                            kind: HirExprKind::Path(DefKind::Builtin, field_name),
                            ty: self.unknown_ty,
                        }
                    }
                })
                .collect()
        } else {
            vec![]
        }
    }
}
