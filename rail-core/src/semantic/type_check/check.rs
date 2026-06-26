//! Type checking methods for the [`TypeChecker`].

use std::collections::HashMap;

use chumsky::span::{SimpleSpan, Span};
use lasso::Spur;

use crate::ast::{
    BinaryOp, BindingKind, Block, CompositeField, CompositeItem, Expr, ExprKind, Literal,
    PathIdent, ProcDef, Program, ProgramItem, Stmt, Type, UnaryOp,
};
use crate::{interner, parser::NodeId};
use crate::semantic::hir::{HirBlock, HirExpr, HirExprKind, HirItem, HirProgram, HirStmt};
use crate::semantic::ir::{BindingData, DefKind, ProcData};
use crate::semantic::resolution::ResolvedDef;

use super::{TypeChecker, Ty, TyKind, TypeError, TypeErrorKind};

impl<'bump, 'tcx> TypeChecker<'bump, 'tcx> {
    // ── public API ──────────────────────────────────────────────

    /// Run the type checker on `program`.
    ///
    /// Returns all errors found and the produced [`HirProgram`]. When
    /// errors is empty, the program is guaranteed to be well-typed
    /// (modulo calls into imported modules whose signatures are
    /// unavailable, which are optimistically accepted).
    #[must_use]
    pub fn check_program(
        mut self,
        program: &'bump Program<'bump>,
    ) -> (Vec<TypeError<'tcx>>, HirProgram<'tcx>) {
        // Phase 1: collect type annotations for all top-level declarations
        // so that expression references see the declared types.
        let mut decl_types: HashMap<NodeId, Ty<'tcx>> = HashMap::new();
        self.collect_declared_types(program, &mut decl_types);

        // Phase 2: walk every item and check expressions / return types,
        // building HIR in the process.
        self.check_items(program.items, &mut decl_types);

        let errors = std::mem::take(&mut self.errors);
        let hir = HirProgram {
            proc_table: std::mem::take(&mut self.proc_table),
            binding_table: std::mem::take(&mut self.binding_table),
            startup_items: std::mem::take(&mut self.startup_items),
        };
        (errors, hir)
    }

    // ── helpers ─────────────────────────────────────────────────

    // ── phase 1: type annotation collection ─────────────────────

    /// Walk all top-level items and record declared type annotations.
    ///
    /// For each parameter, composite field, and init binding, this resolves the
    /// user-written type annotation to an interned [`Ty`] and stores it in
    /// `decl_types` keyed by the definition's [`NodeId`]. Later phases look up
    /// this map to find the declared type of a name without re-resolving the
    /// annotation.
    fn collect_declared_types(
        &mut self,
        program: &'bump Program<'bump>,
        decl_types: &mut HashMap<NodeId, Ty<'tcx>>,
    ) {
        for item in program.items {
            match item {
                ProgramItem::Proc(proc) => {
                    for param in proc.params {
                        let ty = self.resolve_type_to_ty(&param.ty);
                        decl_types.insert(param.name.id, ty);
                    }
                }
                ProgramItem::Composite(comp) => {
                    for field in comp.fields {
                        let ty = self.resolve_type_to_ty(&field.ty);
                        decl_types.insert(field.name.id, ty);
                    }
                    for item in comp.items {
                        if let CompositeItem::Proc(proc) = item {
                            for param in proc.params {
                                let ty = self.resolve_type_to_ty(&param.ty);
                                decl_types.insert(param.name.id, ty);
                            }
                        }
                    }
                }
                ProgramItem::Binding(binding) => {
                    // Init bindings carry an explicit type annotation.
                    if let BindingKind::Init(init) = &binding.value {
                        let ty = self.resolve_type_to_ty(&init.ty);
                        decl_types.insert(binding.id, ty);
                    }
                }
                _ => {}
            }
        }
    }

    // ── phase 2: item checking ─────────────────────────────────

    /// Check every top-level program item and build HIR for it.
    ///
    /// For each item:
    /// * `Proc` — clones the outer type environment, checks the procedure body,
    ///   and validates return type annotations.
    /// * `Composite` — iterates its member procs (methods), injecting the
    ///   composite's field types into scope so method bodies can reference them.
    /// * `Binding` — checks the initializer expression, records the binding's
    ///   type so later items see it, and inserts a [`BindingData`] entry.
    /// * `Startup` — checks the startup block and records a [`HirItem::Startup`].
    /// * `Intrinsic` — records a [`HirItem::Intrinsic`] and does NOT type-check
    ///   the body (intrinsic procs are handled directly by the codegen backend).
    /// * `Import` — no-op during type checking (already resolved).
    fn check_items(
        &mut self,
        items: &'bump [ProgramItem<'bump>],
        decl_types: &mut HashMap<NodeId, Ty<'tcx>>,
    ) {
        for item in items {
            match item {
                ProgramItem::Proc(proc) => {
                    // Check if this proc is an intrinsic — if so, record
                    // an HirItem::Intrinsic and skip body type-checking.
                    if let Some(DefKind::Intrinsic(cmd)) =
                        self.typed_defs.get(&proc.id)
                    {
                        let params: Vec<Spur> =
                            proc.params.iter().map(|p| p.name.name).collect();
                        self.startup_items.push(HirItem::Intrinsic {
                            name: proc.name.name,
                            cmd: *cmd,
                            params,
                        });
                        continue;
                    }
                    // Clone the outer environment into the proc scope.
                    // The proc body sees the types that are visible at
                    // module level plus its own parameters.
                    let mut local_types = decl_types.clone();
                    self.check_proc(proc, &mut local_types);
                }
                ProgramItem::Composite(comp) => {
                    for item in comp.items {
                        if let CompositeItem::Proc(proc) = item {
                            let mut local_types = decl_types.clone();
                            // Composite fields are in scope for method bodies.
                            for field in comp.fields {
                                let ty = self.resolve_type_to_ty(&field.ty);
                                local_types.insert(field.name.id, ty);
                            }
                            self.check_proc(proc, &mut local_types);
                        }
                    }
                }
                ProgramItem::Binding(binding) => {
                    match &binding.value {
                        BindingKind::Const(expr) => {
                            let val_hir = self.infer_expr(expr, decl_types);
                            let ty = val_hir.ty;
                            // Record the binding's type so later items
                            // can reference this binding.
                            decl_types.insert(binding.id, ty);
                            // Insert into binding_table.
                            self.binding_table.insert(
                                binding.name.name,
                                BindingData {
                                    name: binding.name.name,
                                    value: val_hir,
                                    ty,
                                },
                            );
                        }
                        BindingKind::Init(init) => {
                            let hir_expr = self.check_init_expr(init, decl_types);
                            let ty = hir_expr.ty;
                            decl_types.insert(binding.id, ty);
                            // Insert into binding_table.
                            self.binding_table.insert(
                                binding.name.name,
                                BindingData {
                                    name: binding.name.name,
                                    value: hir_expr,
                                    ty,
                                },
                            );
                        }
                    }
                }
                ProgramItem::Startup(block) => {
                    let mut local_types = decl_types.clone();
                    let (_, hir_block) = self.infer_block(block, &mut local_types);
                    self.startup_items.push(HirItem::Startup(hir_block));
                }
                ProgramItem::Import(_) => {}
            }
        }
    }

    // ── procedure checking ─────────────────────────────────────

    /// Type-check a single procedure definition.
    ///
    /// Infers the body's block type, then checks it against any explicit return
    /// type annotation. Produces a [`ReturnTypeMismatch`] or
    /// [`MissingReturnAnnotation`] error on mismatch.
    ///
    /// Also builds the HIR [`ProcData`] record (parameters, return type, body)
    /// and inserts it into the checker's [`proc_table`](TypeChecker::proc_table).
    fn check_proc(
        &mut self,
        proc: &'bump ProcDef<'bump>,
        decl_types: &mut HashMap<NodeId, Ty<'tcx>>,
    ) {
        let (body_ty, body) = self.infer_block(proc.body, decl_types);

        match &proc.ret_ty {
            Some(ret_ty) => {
                let expected = self.resolve_type_annotation(ret_ty);
                if body_ty != expected {
                    self.errors.push(TypeError {
                        kind: TypeErrorKind::ReturnTypeMismatch {
                            proc_name: proc.name.name,
                            expected,
                            found: body_ty,
                        },
                        span: SimpleSpan::new((), 0..0),
                    });
                }
            }
            None => {
                if body_ty != self.unit_ty {
                    self.errors.push(TypeError {
                        kind: TypeErrorKind::MissingReturnAnnotation {
                            proc_name: proc.name.name,
                            found: body_ty,
                        },
                        span: SimpleSpan::new((), 0..0),
                    });
                }
            }
        }

        // Build HIR for the proc definition and insert into proc_table.
        let params: Vec<(Spur, Ty<'tcx>)> = proc
            .params
            .iter()
            .map(|p| {
                let param_ty = decl_types
                    .get(&p.name.id)
                    .copied()
                    .unwrap_or(self.unknown_ty);
                (p.name.name, param_ty)
            })
            .collect();

        let ret_ty: Option<Ty<'tcx>> = proc
            .ret_ty
            .as_ref()
            .map(|rt| self.resolve_type_annotation(rt));

        self.proc_table.insert(
            proc.name.name,
            ProcData {
                name: proc.name.name,
                params,
                ret_ty,
                body,
            },
        );
    }

    // ── type name resolution ───────────────────────────────────

    /// Convert a [`Type`] annotation to its interned [`Ty`], mapping
    /// well-known type names (Int, Float, Bool, String, Unit) to the
    /// corresponding [`TyKind`] variants and everything else to a
    /// [`TyKind::Composite`].
    pub(super) fn resolve_type_to_ty(&mut self, ty: &Type<'bump>) -> Ty<'tcx> {
        let name = ty.path.segments[0].name;
        let name_str = interner::resolve(name);
        let kind = match name_str {
            "Int" => TyKind::Int,
            "Float" => TyKind::Float,
            "Bool" => TyKind::Bool,
            "String" => TyKind::String,
            "Void" => TyKind::Unit,
            _ => TyKind::Composite(name),
        };
        self.interner.intern(kind)
    }

    /// Resolve a type annotation, returning its interned [`Ty`].
    /// Produces [`UnknownTypeName`] error if the type was not resolved.
    fn resolve_type_annotation(&mut self, ty: &Type<'bump>) -> Ty<'tcx> {
        let name = ty.path.segments[0].name;
        let name_id = ty.path.segments[0].id;

        // Verify the type was resolved during name resolution.
        if self.resolutions.get(&name_id).is_none() {
            self.errors.push(TypeError {
                kind: TypeErrorKind::UnknownTypeName { name },
                span: SimpleSpan::new((), 0..0),
            });
        }

        self.resolve_type_to_ty(ty)
    }

    // ── block/statement inference ──────────────────────────────

    /// Infer the type of a braced block, producing its HIR.
    ///
    /// The type of a block is the type of its last statement expression,
    /// or `Unit` if the block is empty or ends with a binding.
    fn infer_block(
        &mut self,
        block: &'bump Block<'bump>,
        decl_types: &mut HashMap<NodeId, Ty<'tcx>>,
    ) -> (Ty<'tcx>, HirBlock<'tcx>) {
        let mut last_ty = self.unit_ty;
        let mut stmts = Vec::new();
        for stmt in block.stmts {
            let (ty, hir_stmt) = self.check_stmt(stmt, decl_types);
            last_ty = ty;
            stmts.push(hir_stmt);
        }
        (last_ty, HirBlock { stmts })
    }

    /// Check a single statement, returning its type and HIR.
    ///
    /// For `Expr` statements, infers the expression type. For nested `Block`,
    /// recurses into [`infer_block`]. For `Binding` (block-level `let`),
    /// infers the initializer, records the binding's type in `decl_types`,
    /// and returns [`Unit`](TyKind::Unit) (bindings are not value-producing).
    fn check_stmt(
        &mut self,
        stmt: &'bump Stmt<'bump>,
        decl_types: &mut HashMap<NodeId, Ty<'tcx>>,
    ) -> (Ty<'tcx>, HirStmt<'tcx>) {
        match stmt {
            Stmt::Expr(expr) => {
                let hir_expr = self.infer_expr(expr, decl_types);
                (hir_expr.ty, HirStmt::Expr(hir_expr))
            }
            Stmt::Block(inner_block) => {
                let (ty, hir_block) = self.infer_block(inner_block, decl_types);
                (ty, HirStmt::Block(hir_block))
            }
            Stmt::Binding { name, value, .. } => {
                let val_hir = self.infer_expr(value, decl_types);
                // Record so subsequent statements can reference this binding.
                decl_types.insert(name.id, val_hir.ty);
                (
                    self.unit_ty,
                    HirStmt::Binding {
                        name: name.name,
                        value: val_hir,
                    },
                )
            }
        }
    }

    // ── expression inference ───────────────────────────────────

    /// Infer the type of an expression, pushing errors for any
    /// type violations found, and producing the corresponding HIR node.
    ///
    /// Returns the inferred [`HirExpr`] with its type embedded directly.
    pub(super) fn infer_expr(
        &mut self,
        expr: &'bump Expr<'bump>,
        decl_types: &HashMap<NodeId, Ty<'tcx>>,
    ) -> HirExpr<'tcx> {
        match expr.kind {
            ExprKind::Lit(lit) => {
                let ty = match lit {
                    Literal::Int(_) => self.int_ty,
                    Literal::Float(_) => self.float_ty,
                    Literal::Bool(_) => self.bool_ty,
                    Literal::String(_) => self.string_ty,
                    Literal::Unit => self.unit_ty,
                };
                HirExpr {
                    kind: HirExprKind::Lit(lit.clone()),
                    ty,
                }
            }
            ExprKind::Path(path) => {
                let (ty, def_kind) = self.infer_path(path, decl_types);
                let name = path.segments[0].name;
                HirExpr {
                    kind: HirExprKind::Path(def_kind.unwrap_or(DefKind::Builtin), name),
                    ty,
                }
            }
            ExprKind::Block(block) => {
                let mut local_types = decl_types.clone();
                let (ty, hir_block) = self.infer_block(block, &mut local_types);
                HirExpr {
                    kind: HirExprKind::Block(hir_block),
                    ty,
                }
            }
            ExprKind::Binary { lhs, rhs, op } => {
                let lhs_expr = self.infer_expr(lhs, decl_types);
                let rhs_expr = self.infer_expr(rhs, decl_types);

                let expr_ty = match op {
                    BinaryOp::Eq | BinaryOp::Ne => {
                        if lhs_expr.ty != rhs_expr.ty {
                            self.errors.push(TypeError {
                                kind: TypeErrorKind::BinaryOpType {
                                    op: *op,
                                    lhs: lhs_expr.ty,
                                    rhs: rhs_expr.ty,
                                },
                                span: SimpleSpan::new((), 0..0),
                            });
                        }
                        self.bool_ty
                    }

                    BinaryOp::Lt | BinaryOp::Gt | BinaryOp::Le | BinaryOp::Ge => {
                        if (lhs_expr.ty != self.int_ty && lhs_expr.ty != self.float_ty)
                            || lhs_expr.ty != rhs_expr.ty
                        {
                            self.errors.push(TypeError {
                                kind: TypeErrorKind::BinaryOpType {
                                    op: *op,
                                    lhs: lhs_expr.ty,
                                    rhs: rhs_expr.ty,
                                },
                                span: SimpleSpan::new((), 0..0),
                            });
                        }
                        self.bool_ty
                    }

                    BinaryOp::Add | BinaryOp::Sub => {
                        if lhs_expr.ty != rhs_expr.ty
                            || (lhs_expr.ty != self.int_ty && lhs_expr.ty != self.float_ty)
                        {
                            self.errors.push(TypeError {
                                kind: TypeErrorKind::BinaryOpType {
                                    op: *op,
                                    lhs: lhs_expr.ty,
                                    rhs: rhs_expr.ty,
                                },
                                span: SimpleSpan::new((), 0..0),
                            });
                        }
                        lhs_expr.ty
                    }

                    BinaryOp::Or | BinaryOp::And => {
                        if lhs_expr.ty != self.bool_ty || rhs_expr.ty != self.bool_ty {
                            self.errors.push(TypeError {
                                kind: TypeErrorKind::BinaryOpType {
                                    op: *op,
                                    lhs: lhs_expr.ty,
                                    rhs: rhs_expr.ty,
                                },
                                span: SimpleSpan::new((), 0..0),
                            });
                        }
                        self.bool_ty
                    }
                };

                HirExpr {
                    kind: HirExprKind::Binary {
                        op: *op,
                        lhs: Box::new(lhs_expr),
                        rhs: Box::new(rhs_expr),
                    },
                    ty: expr_ty,
                }
            }
            ExprKind::Unary { op, expr: inner } => {
                let operand = self.infer_expr(inner, decl_types);

                let expr_ty = match op {
                    UnaryOp::Not => {
                        if operand.ty != self.bool_ty {
                            self.errors.push(TypeError {
                                kind: TypeErrorKind::UnaryOpType {
                                    op: *op,
                                    found: operand.ty,
                                },
                                span: SimpleSpan::new((), 0..0),
                            });
                        }
                        self.bool_ty
                    }
                    UnaryOp::Neg => {
                        if operand.ty != self.int_ty && operand.ty != self.float_ty {
                            self.errors.push(TypeError {
                                kind: TypeErrorKind::UnaryOpType {
                                    op: *op,
                                    found: operand.ty,
                                },
                                span: SimpleSpan::new((), 0..0),
                            });
                        }
                        operand.ty
                    }
                };

                HirExpr {
                    kind: HirExprKind::Unary {
                        op: *op,
                        operand: Box::new(operand),
                    },
                    ty: expr_ty,
                }
            }
            ExprKind::If { cond, then, else_ } => {
                let cond_expr = self.infer_expr(cond, decl_types);
                if cond_expr.ty != self.bool_ty {
                    self.errors.push(TypeError {
                        kind: TypeErrorKind::IfCondNotBool {
                            found: cond_expr.ty,
                        },
                        span: SimpleSpan::new((), 0..0),
                    });
                }

                let then_expr = self.infer_expr(then, decl_types);

                let (ty, else_expr) = match else_ {
                    Some(else_expr) => {
                        let else_hir = self.infer_expr(else_expr, decl_types);
                        if then_expr.ty != else_hir.ty {
                            self.errors.push(TypeError {
                                kind: TypeErrorKind::IfBranchMismatch {
                                    then_ty: then_expr.ty,
                                    else_ty: else_hir.ty,
                                },
                                span: SimpleSpan::new((), 0..0),
                            });
                        }
                        (then_expr.ty, Some(Box::new(else_hir)))
                    }
                    None => (self.unit_ty, None),
                };

                HirExpr {
                    kind: HirExprKind::If {
                        cond: Box::new(cond_expr),
                        then: Box::new(then_expr),
                        else_: else_expr,
                    },
                    ty,
                }
            }
            ExprKind::Call { callee, args } => {
                let callee_expr = self.infer_expr(callee, decl_types);

                let mut arg_exprs = Vec::with_capacity(args.len());
                // Fast path: when the callee is a direct path to a known
                // Proc definition, we can validate argument count and types
                // against the procedure's parameter list.
                if let ExprKind::Path(path) = callee.kind {
                    let use_id = path.segments[0].id;
                    if let Some(ResolvedDef::Proc(proc_id)) = self.resolutions.get(&use_id)
                        && let Some(proc_def) = self.find_proc(*proc_id)
                    {
                        let expected = proc_def.params.len();
                        let found = args.len();
                        if expected != found {
                            self.errors.push(TypeError {
                                kind: TypeErrorKind::CallArgCount {
                                    name: proc_def.name.name,
                                    expected,
                                    found,
                                },
                                span: SimpleSpan::new((), 0..0),
                            });
                        }

                        for (i, arg) in args.iter().enumerate() {
                            if i < proc_def.params.len() {
                                let expected_ty =
                                    self.resolve_type_to_ty(&proc_def.params[i].ty);
                                let arg_expr = self.infer_expr(arg, decl_types);
                                if arg_expr.ty != expected_ty {
                                    self.errors.push(TypeError {
                                        kind: TypeErrorKind::CallArgType {
                                            index: i,
                                            expected: expected_ty,
                                            found: arg_expr.ty,
                                        },
                                        span: SimpleSpan::new((), 0..0),
                                    });
                                }
                                arg_exprs.push(arg_expr);
                            } else {
                                let arg_expr = self.infer_expr(arg, decl_types);
                                arg_exprs.push(arg_expr);
                            }
                        }

                        let ty = match &proc_def.ret_ty {
                            Some(ret_ty) => self.resolve_type_to_ty(ret_ty),
                            None => self.unit_ty,
                        };
                        return HirExpr {
                            kind: HirExprKind::Call {
                                callee: Box::new(callee_expr),
                                args: arg_exprs,
                            },
                            ty,
                        };
                    }
                }

                // Fallback: callee is not a known proc (it might be an
                // unresolved name, a method, or a non-callable expression).
                // Only emit NotCallable if the type isn't already Unknown
                // (which would indicate an earlier resolution failure and
                // produce a redundant error).
                if callee_expr.ty != self.unknown_ty {
                    self.errors.push(TypeError {
                        kind: TypeErrorKind::NotCallable {
                            found: callee_expr.ty,
                        },
                        span: SimpleSpan::new((), 0..0),
                    });
                }

                for arg in *args {
                    arg_exprs.push(self.infer_expr(arg, decl_types));
                }

                HirExpr {
                    kind: HirExprKind::Call {
                        callee: Box::new(callee_expr),
                        args: arg_exprs,
                    },
                    ty: self.unknown_ty,
                }
            }
            ExprKind::MethodCall {
                callee,
                method,
                args,
            } => {
                let callee_expr = self.infer_expr(callee, decl_types);
                let mut arg_exprs = Vec::new();
                for arg in *args {
                    arg_exprs.push(self.infer_expr(arg, decl_types));
                }
                HirExpr {
                    kind: HirExprKind::MethodCall {
                        callee: Box::new(callee_expr),
                        method: *method,
                        args: arg_exprs,
                    },
                    ty: self.unknown_ty,
                }
            }
            ExprKind::Field { receiver, name } => {
                let receiver_expr = self.infer_expr(receiver, decl_types);

                let is_primitive = matches!(
                    *receiver_expr.ty,
                    TyKind::Int
                        | TyKind::Float
                        | TyKind::Bool
                        | TyKind::String
                        | TyKind::Unit
                        | TyKind::Unknown
                        | TyKind::Never
                );
                if is_primitive {
                    self.errors.push(TypeError {
                        kind: TypeErrorKind::FieldAccessOnNonComposite {
                            found: receiver_expr.ty,
                            field_name: *name,
                        },
                        span: SimpleSpan::new((), 0..0),
                    });
                }

                HirExpr {
                    kind: HirExprKind::Field {
                        receiver: Box::new(receiver_expr),
                        name: *name,
                    },
                    ty: self.unknown_ty,
                }
            }
            ExprKind::Paren(inner) => {
                let inner_expr = self.infer_expr(inner, decl_types);
                let ty = inner_expr.ty;
                HirExpr {
                    kind: HirExprKind::Paren(Box::new(inner_expr)),
                    ty,
                }
            }
        }
    }

    /// Check that an expression has an expected type, pushing a
    /// [`TypeMismatch`] error if it doesn't.
    #[allow(dead_code)]
    fn check_expr(
        &mut self,
        expr: &'bump Expr<'bump>,
        expected: Ty<'tcx>,
        decl_types: &HashMap<NodeId, Ty<'tcx>>,
    ) -> Result<HirExpr<'tcx>, ()> {
        let hir_expr = self.infer_expr(expr, decl_types);
        if hir_expr.ty == expected {
            Ok(hir_expr)
        } else {
            self.errors.push(TypeError {
                kind: TypeErrorKind::TypeMismatch {
                    expected,
                    found: hir_expr.ty,
                },
                span: SimpleSpan::new((), 0..0),
            });
            Err(())
        }
    }

    /// Infer the type of a path expression (a name reference).
    ///
    /// Consults the resolution map to determine what the name refers to:
    /// * **Proc / Composite / State** — returns [`Unknown`](TyKind::Unknown) because
    ///   these names are not directly value-typed in expression position.
    /// * **Binding / Param / `CompositeField`** — looks up the declared type from
    ///   `decl_types` using the definition's [`NodeId`].
    /// * **Builtin** (Int, Bool, etc.) — emits [`NameNotAnExpression`] and returns
    ///   [`Unknown`](TyKind::Unknown), as built-in type names cannot be used as values.
    ///
    /// Also returns the typed [`DefKind`] from the resolver's `typed_defs` map
    /// (if available) so the caller can embed it in the HIR path node.
    fn infer_path(
        &mut self,
        path: &PathIdent<'bump>,
        decl_types: &HashMap<NodeId, Ty<'tcx>>,
    ) -> (Ty<'tcx>, Option<DefKind>) {
        // The resolver stores resolutions keyed by the *first segment's*
        // NodeId (path.segments[0].id), NOT path.id (which is a separate
        // NodeId for the PathIdent wrapper).
        let use_id = path.segments[0].id;
        // Look up the typed DefKind from the resolver's typed_defs map.
        let def_kind = self.typed_defs.get(&use_id).copied();
        let ty = match self.resolutions.get(&use_id) {
            Some(def) => match def {
                ResolvedDef::Proc(_) | ResolvedDef::Composite(_) | ResolvedDef::State(_) => {
                    self.unknown_ty
                }
                ResolvedDef::Binding(def_id)
                | ResolvedDef::Param(def_id)
                | ResolvedDef::CompositeField(def_id) => {
                    decl_types.get(def_id).copied().unwrap_or(self.unknown_ty)
                }
                ResolvedDef::Builtin => {
                    self.errors.push(TypeError {
                        kind: TypeErrorKind::NameNotAnExpression { def: *def },
                        span: SimpleSpan::new((), 0..0),
                    });
                    self.unknown_ty
                }
            },
            None => self.unknown_ty,
        };
        (ty, def_kind)
    }

    // ── helpers ────────────────────────────────────────────────

    /// Search all modules (including composites inside them) for a
    /// `ProcDef` whose `id` matches `proc_id`.
    fn find_proc(&self, proc_id: NodeId) -> Option<&'bump ProcDef<'bump>> {
        for module in self.modules.values() {
            for item in module.program.items {
                match item {
                    ProgramItem::Proc(proc) => {
                        if proc.id == proc_id {
                            return Some(proc);
                        }
                    }
                    ProgramItem::Composite(comp) => {
                        for item in comp.items {
                            if let CompositeItem::Proc(proc) = item
                                && proc.id == proc_id
                            {
                                return Some(proc);
                            }
                        }
                    }
                    ProgramItem::Import(_)
                    | ProgramItem::Binding(_)
                    | ProgramItem::Startup(_) => {}
                }
            }
        }
        None
    }

    /// Find the field list for a composite type by resolving the type annotation.
    pub(super) fn find_composite_fields(
        &self,
        ty: &Type<'bump>,
    ) -> Option<&'bump [CompositeField<'bump>]> {
        let name = ty.path.segments[0].name;
        // Search all modules for a composite with this name.
        for module in self.modules.values() {
            for item in module.program.items {
                if let ProgramItem::Composite(comp) = item
                    && comp.name.name == name
                {
                    return Some(comp.fields);
                }
            }
        }
        None
    }
}
