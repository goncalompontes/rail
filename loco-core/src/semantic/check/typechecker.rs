//! Type checker — type inference and validation using TcSnapshot.
use std::collections::HashMap;

use crate::shared::span::Span as SimpleSpan;

use lasso::Spur;

use crate::parser::ast::{
    self, BinaryOp, BindingKind, Expr, ExprKind, InitKind, Literal, PathIdent, ProgramItem, Stmt, UnaryOp,
};
use crate::shared::interner;
use crate::parser::NodeId;
use crate::semantic::check::ctx::ModuleCtx;
use crate::semantic::check::module_tree::{ModuleId, ModuleKind};
use crate::core::id::Id;
use crate::semantic::env::Env;
use crate::error::{CompileError, CompileErrorKind, ResolvedKind, SpurPath};
use crate::semantic::ir::ty::{DeviceMethod, ProcDef, Ty};

// ── TcResult ─────────────────────────────────────────────

pub type TcResult<T> = Result<T, ()>;

// ── TcSnapshot ───────────────────────────────────────────

#[derive(Debug)]
pub struct TcSnapshot {
    pub nodes: HashMap<NodeId, Ty>,
    pub resolved: HashMap<NodeId, ResolvedKind>,
}

// ── TypeChecker ──────────────────────────────────────────

pub struct TypeChecker<'env, 'prog> {
    env: &'env mut Env<'prog>,
}

impl<'env, 'prog> TypeChecker<'env, 'prog> {
    pub fn new(env: &'env mut Env<'prog>) -> Self {
        Self { env }
    }

    pub fn check(mut self) -> (Vec<CompileError>, Option<TcSnapshot>) {
        let mut nodes = HashMap::new();
        let mut resolved = HashMap::new();
        let mut errors = Vec::new();

        let file_ids: Vec<ModuleId<'prog>> = self.env.modules.ids()
            .filter(|&id| matches!(self.env.modules[id], ModuleKind::File(_)))
            .collect();

        for module_id in file_ids {
            Self::check_module(&mut self.env, &mut nodes, &mut resolved, &mut errors, module_id);
        }

        if errors.is_empty() {
            (errors, Some(TcSnapshot { nodes, resolved }))
        } else {
            (errors, None)
        }
    }

    // ── Module-level checking ───────────────────────────

    fn check_module(
        env: &mut Env<'prog>,
        nodes: &mut HashMap<NodeId, Ty>,
        resolved: &mut HashMap<NodeId, ResolvedKind>,
        errors: &mut Vec<CompileError>,
        module_id: ModuleId<'prog>,
    ) {
        let modules = &env.modules;
        let ModuleKind::File(ref file) = modules[module_id] else { return };
        let mut ctx = ModuleCtx::new(
            &mut env.store,
            modules,
            &file.namespace,
            &file.binds,
            &file.proc_refs,
            env.root_id,
            &file.rel_path,
            nodes,
            resolved,
            errors,
        );

        // Top-level bindings are checked first, in their own pass, so their
        // types are already defined by the time any proc body (which may
        // reference a binding declared later in the file) is checked —
        // matches the forward visibility procs/composites already get via
        // declare()/define() running before typechecking starts.
        for item in file.program.items {
            if let ProgramItem::Binding(def) = item {
                Self::check_binding(&mut ctx, def);
            }
        }

        for item in file.program.items {
            match item {
                ProgramItem::Proc(def) => Self::check_proc(&mut ctx, def),
                ProgramItem::Binding(_) => {} // already checked above
                ProgramItem::Route(def) => Self::check_body_with_loco(&mut ctx, def.body),
                ProgramItem::Automation(def) => Self::check_body_with_loco(&mut ctx, def.body),
                ProgramItem::Startup(block) => Self::check_startup(&mut ctx, block),
                ProgramItem::EventHandler(decl) => Self::check_event_handler(&mut ctx, decl),
                ProgramItem::Composite(def) => {
                    for item in def.items {
                        if let ast::CompositeItem::Proc(method_def) = item {
                            Self::check_proc(&mut ctx, method_def);
                        }
                    }
                }
                _ => {}
            }
        }
    }

    // ── Proc / Startup / Binding checking ───────────────

    fn check_proc(ctx: &mut ModuleCtx<'_, 'prog>, def: &ast::ProcDef<'prog>) {
        for param in def.params {
            let resolved = ctx.resolve_type(&param.ty.path);
            if resolved.is_error() {
                ctx.errors.push(CompileError::new(
                    CompileErrorKind::UnknownTypeName { path: SpurPath::from(&param.ty.path) },
                    param.ty.path.span,
                ));
            } else {
                ctx.define_bind(param.name.id, resolved);
            }
        }
        let inferred_ret = Self::infer_block(ctx, def.body);

        // F-11: Compare inferred return type against declared return type annotation.
        if let Some(ret_ty) = &def.ret_ty {
            let resolved_ret = ctx.resolve_type(&ret_ty.path);
            if !resolved_ret.is_error() && !inferred_ret.is_error() && inferred_ret != resolved_ret {
                ctx.errors.push(CompileError::new(
                    CompileErrorKind::ReturnTypeMismatch {
                        proc_name: SpurPath::from(&def.name),
                        annotated: resolved_ret,
                        inferred: inferred_ret,
                    },
                    def.name.span,
                ));
            }
        }
    }

    fn check_body_with_loco(ctx: &mut ModuleCtx<'_, 'prog>, body: &ast::Block<'prog>) {
        Self::infer_block(ctx, body);
    }

    fn check_startup(ctx: &mut ModuleCtx<'_, 'prog>, block: &ast::Block<'prog>) {
        Self::infer_block(ctx, block);
    }

    /// An event handler's trigger must be exactly one of the six
    /// condition-returning device methods (`signal.is_red()`,
    /// `sensor.is_active()`, etc.) — deliberately stricter than `if`'s
    /// gate (which also accepts `Bool`), matching real EXRAIL's
    /// single-fixed-identity-opcode constraint: every `ON*` trigger macro
    /// is bound to one specific vpin/id, never a compound expression.
    fn check_event_handler(ctx: &mut ModuleCtx<'_, 'prog>, decl: &ast::EventHandlerDecl<'prog>) {
        let cond_ty = Self::infer_expr(ctx, &decl.condition);
        if cond_ty != Ty::Condition && !cond_ty.is_error() {
            ctx.errors.push(CompileError::new(
                CompileErrorKind::EventTriggerNotCondition { found: cond_ty },
                decl.condition.span,
            ));
        }
        Self::infer_block(ctx, decl.body);
    }

    fn check_binding(ctx: &mut ModuleCtx<'_, 'prog>, def: &ast::BindingDecl<'prog>) {
        let mut ty = match &def.value {
            BindingKind::Const(expr) => Self::infer_expr(ctx, expr),
            BindingKind::Init(init) => Self::infer_init_expr(ctx, init),
        };
        if ty == Ty::Condition {
            ctx.errors.push(CompileError::new(CompileErrorKind::ConditionOutsideIf, def.span));
            ty = Ty::Error;
        }
        // Always define the bind, even on error — an empty slot causes a
        // later reference to this name to panic instead of propagating
        // Ty::Error (the error was already reported here).
        ctx.define_bind(def.name.id, ty);
    }

    // ── Block / Stmt checking ───────────────────────────

    // ── Expression inference ────────────────────────────

    fn infer_expr(ctx: &mut ModuleCtx<'_, 'prog>, expr: &Expr<'prog>) -> Ty {
        let ty = Self::infer_expr_inner(ctx, expr);
        ctx.nodes.insert(expr.id, ty);
        ty
    }

    fn infer_expr_inner(ctx: &mut ModuleCtx<'_, 'prog>, expr: &Expr<'prog>) -> Ty {
        match &expr.kind {
            ExprKind::Lit(lit) => Self::infer_lit(lit),
            ExprKind::Path(path) => Self::infer_path(ctx, expr, path),
            ExprKind::Field { receiver, name } => Self::infer_field_access(ctx, expr, receiver, *name),
            ExprKind::Call { callee, args } => Self::infer_call(ctx, expr, callee, args),
            ExprKind::MethodCall { proc, method, args } => Self::infer_method_call(ctx, expr, proc, *method, args),
            ExprKind::Binary { lhs, rhs, op } => Self::infer_binary(ctx, lhs, rhs, *op),
            ExprKind::Unary { expr: sub, op } => Self::infer_unary(ctx, sub, *op),
            ExprKind::If { cond, then, else_ } => Self::infer_if(ctx, cond, then, else_.as_ref()),
            ExprKind::Block(block) => Self::infer_block(ctx, block),
            ExprKind::Paren(inner) => Self::infer_expr(ctx, inner),
        }
    }

    fn infer_lit(_lit: &Literal) -> Ty {
        match _lit {
            Literal::Int(_) => Ty::Int,
            Literal::Float(_) => Ty::Float,
            Literal::Bool(_) => Ty::Bool,
            Literal::String(_) => Ty::String,
            Literal::Char(_) => Ty::Char,
            Literal::Unit => Ty::Unit,
        }
    }

    fn infer_path(ctx: &mut ModuleCtx<'_, 'prog>, expr: &Expr<'prog>, _path: &PathIdent<'prog>) -> Ty {
        // Resolver guarantees all paths are resolved to either a binding or a proc.
        if let Some(ty) = ctx.try_bind(expr.id) {
            if let Some(bind_id) = ctx.try_bind_id(expr.id) {
                ctx.resolved.insert(expr.id, ResolvedKind::BindRef(bind_id));
            }
            return ty;
        }
        if let Some(proc_id) = ctx.try_proc(expr.id) {
            ctx.resolved.insert(expr.id, ResolvedKind::ProcRef(proc_id));
            return Ty::Proc(proc_id);
        }
        panic!("resolver should have resolved every path expression");
    }

    fn infer_field_access(ctx: &mut ModuleCtx<'_, 'prog>, expr: &Expr<'prog>, receiver: &Expr<'prog>, name: Spur) -> Ty {
        let receiver_ty = Self::infer_expr(ctx, receiver);
        if receiver_ty.is_error() {
            return Ty::Error;
        }
        let comp_id = match receiver_ty {
            Ty::Composite(id) => id,
            _ => {
                ctx.errors.push(CompileError::new(
                    CompileErrorKind::FieldAccessOnNonComposite { found: receiver_ty, field_name: SpurPath::from(name) },
                    expr.span,
                ));
                return Ty::Error;
            }
        };
        let idx = match ctx.field_index(comp_id, name) {
            Some(i) => i,
            None => {
                ctx.errors.push(CompileError::new(
                    CompileErrorKind::FieldNotFound { field_name: SpurPath::from(name) },
                    expr.span,
                ));
                return Ty::Error;
            }
        };
        ctx.resolved.insert(expr.id, ResolvedKind::FieldAccess(comp_id, idx));
        ctx.field_ty(comp_id, idx)
    }

    fn infer_call(ctx: &mut ModuleCtx<'_, 'prog>, expr: &Expr<'prog>, callee: &Expr<'prog>, args: &[Expr<'prog>]) -> Ty {
        let callee_ty = Self::infer_expr(ctx, callee);
        if callee_ty.is_error() {
            for a in args { Self::infer_expr(ctx, a); }
            return Ty::Unit;
        }
        let proc_id = match callee_ty {
            Ty::Proc(id) => id,
            _ => {
                ctx.errors.push(CompileError::new(
                    CompileErrorKind::NotCallable { found: callee_ty },
                    expr.span,
                ));
                for a in args { Self::infer_expr(ctx, a); }
                return Ty::Unit;
            }
        };
        let expected = ctx.proc_params_len(proc_id);
        let found = args.len();
        let callee_name = match &callee.kind {
            ExprKind::Path(p) => SpurPath::from(p),
            _ => SpurPath::from(interner::intern("?")),
        };
        if found != expected {
            ctx.errors.push(CompileError::new(
                CompileErrorKind::CallArgCount {
                    proc_name: callee_name,
                    expected, found,
                },
                expr.span,
            ));
            return ctx.proc_ret(proc_id);
        }
        for (i, a) in args.iter().enumerate() {
            let arg_ty = Self::infer_expr(ctx, a);
            let expected_ty = ctx.proc_param_ty(proc_id, i);
            if !arg_ty.is_error() && arg_ty != expected_ty {
                ctx.errors.push(CompileError::new(
                    CompileErrorKind::CallArgType { index: i, expected: expected_ty, found: arg_ty },
                    a.span,
                ));
            }
        }
        ctx.proc_ret(proc_id)
    }

    fn infer_method_call(ctx: &mut ModuleCtx<'_, 'prog>, expr: &Expr<'prog>, receiver: &Expr<'prog>, method: Spur, args: &[Expr<'prog>]) -> Ty {
        let receiver_ty = Self::infer_expr(ctx, receiver);
        if receiver_ty.is_error() {
            for a in args { Self::infer_expr(ctx, a); }
            return Ty::Unit;
        }
        let method_id = match Self::resolve_method(ctx, receiver_ty, method, expr.span) {
            Ok(id) => id,
            Err(()) => { for a in args { Self::infer_expr(ctx, a); } return Ty::Unit; }
        };
        let expected = ctx.proc_params_len(method_id);
        let found = args.len();
        if found + 1 != expected {
            ctx.errors.push(CompileError::new(
                CompileErrorKind::CallArgCount {
                    proc_name: SpurPath::from(method),
                    expected: expected - 1, found,
                },
                expr.span,
            ));
            for a in args { Self::infer_expr(ctx, a); }
            return Ty::Unit;
        }
        for (i, a) in args.iter().enumerate() {
            let arg_ty = Self::infer_expr(ctx, a);
            let expected_ty = ctx.proc_param_ty(method_id, i + 1);
            if !arg_ty.is_error() && arg_ty != expected_ty {
                ctx.errors.push(CompileError::new(
                    CompileErrorKind::CallArgType { index: i, expected: expected_ty, found: arg_ty },
                    a.span,
                ));
            }
        }
        // Record the resolution — DeviceMethodCall for device methods,
        // MethodCall for composite methods.
        if matches!(receiver_ty, Ty::Device(_)) {
            let name_str = interner::resolve(method);
            if let Some(dm) = DeviceMethod::from_name(name_str) {
                ctx.resolved.insert(expr.id, ResolvedKind::DeviceMethodCall(dm));
            }
        } else {
            ctx.resolved.insert(expr.id, ResolvedKind::MethodCall(method_id));
        }
        ctx.proc_ret(method_id)
    }

    fn infer_binary(ctx: &mut ModuleCtx<'_, 'prog>, lhs: &Expr<'prog>, rhs: &Expr<'prog>, op: BinaryOp) -> Ty {
        let lhs_ty = Self::infer_expr(ctx, lhs);
        let rhs_ty = Self::infer_expr(ctx, rhs);
        match (op, lhs_ty, rhs_ty) {
            (BinaryOp::Add | BinaryOp::Sub, l, r) if !l.is_error() && !r.is_error() && l == r && l.is_numeric() => l,
            (BinaryOp::Eq | BinaryOp::Ne, l, r) if !l.is_error() && !r.is_error() && l == r && l.is_comparable() => Ty::Bool,
            (BinaryOp::Lt | BinaryOp::Gt | BinaryOp::Le | BinaryOp::Ge, l, r) if !l.is_error() && !r.is_error() && l.is_numeric() && r.is_numeric() => Ty::Bool,
            (BinaryOp::And | BinaryOp::Or, Ty::Bool, Ty::Bool) => Ty::Bool,
            (BinaryOp::Add | BinaryOp::Sub, l, r) => {
                if !l.is_error() && !r.is_error() {
                    ctx.errors.push(CompileError::new(CompileErrorKind::BinaryOpType { op, lhs: l, rhs: r }, lhs.span));
                }
                if !l.is_error() { l } else { Ty::Int }
            }
            (BinaryOp::Eq | BinaryOp::Ne, l, r) => {
                if l == Ty::Condition || r == Ty::Condition {
                    ctx.errors.push(CompileError::new(CompileErrorKind::ConditionOutsideIf, lhs.span));
                    return Ty::Error;
                }
                if !l.is_error() && !r.is_error() && (l != r || !l.is_comparable()) {
                    ctx.errors.push(CompileError::new(CompileErrorKind::BinaryOpType { op, lhs: l, rhs: r }, lhs.span));
                }
                Ty::Bool
            }
            (BinaryOp::Lt | BinaryOp::Gt | BinaryOp::Le | BinaryOp::Ge, l, r) => {
                if !l.is_error() && !r.is_error() {
                    ctx.errors.push(CompileError::new(CompileErrorKind::BinaryOpType { op, lhs: l, rhs: r }, lhs.span));
                }
                Ty::Bool
            }
            (BinaryOp::And | BinaryOp::Or, l, r) => {
                if l == Ty::Condition || r == Ty::Condition {
                    ctx.errors.push(CompileError::new(CompileErrorKind::ConditionOutsideIf, lhs.span));
                    return Ty::Error;
                }
                if !l.is_error() && !r.is_error() {
                    ctx.errors.push(CompileError::new(CompileErrorKind::BinaryOpType { op, lhs: l, rhs: r }, lhs.span));
                }
                Ty::Bool
            }
        }
    }

    fn infer_unary(ctx: &mut ModuleCtx<'_, 'prog>, sub: &Expr<'prog>, op: UnaryOp) -> Ty {
        let sub_ty = Self::infer_expr(ctx, sub);
        match (op, sub_ty) {
            (UnaryOp::Not, Ty::Bool) => Ty::Bool,
            (UnaryOp::Neg, ty) if !ty.is_error() && ty.is_numeric() => ty,
            (UnaryOp::Not, ty) => {
                if !ty.is_error() {
                    ctx.errors.push(CompileError::new(CompileErrorKind::UnaryOpType { op, found: ty }, sub.span));
                }
                Ty::Bool
            }
            (UnaryOp::Neg, ty) => {
                if !ty.is_error() && !ty.is_numeric() {
                    ctx.errors.push(CompileError::new(CompileErrorKind::UnaryOpType { op, found: ty }, sub.span));
                }
                if !ty.is_error() { ty } else { Ty::Int }
            }
        }
    }

    fn infer_if(ctx: &mut ModuleCtx<'_, 'prog>, cond: &Expr<'prog>, then: &Expr<'prog>, else_: Option<&Expr<'prog>>) -> Ty {
        let cond_ty = Self::infer_expr(ctx, cond);
        let then_ty = Self::infer_expr(ctx, then);
        if !cond_ty.is_error() && cond_ty != Ty::Bool && cond_ty != Ty::Condition {
            ctx.errors.push(CompileError::new(CompileErrorKind::IfCondNotBool { found: cond_ty }, cond.span));
        }
        let Some(else_expr) = else_ else { return Ty::Unit };
        let else_ty = Self::infer_expr(ctx, else_expr);
        if then_ty.is_error() { else_ty }
        else if else_ty.is_error() { then_ty }
        else if then_ty != else_ty {
            ctx.errors.push(CompileError::new(CompileErrorKind::IfBranchMismatch { then_ty, else_ty }, then.span));
            then_ty
        } else { then_ty }
    }

    fn infer_block(ctx: &mut ModuleCtx<'_, 'prog>, block: &ast::Block<'prog>) -> Ty {
        for stmt in block.stmts.iter() {
            match stmt {
                Stmt::Expr(expr) => {
                    let ty = Self::infer_expr(ctx, &expr);
                    if ty == Ty::Condition {
                        ctx.errors.push(CompileError::new(CompileErrorKind::ConditionOutsideIf, expr.span));
                    }
                }
                Stmt::Block(b) => { Self::infer_block(ctx, b); }
                Stmt::Binding { name, value, .. } => {
                    let mut ty = Self::infer_expr(ctx, &value);
                    if ty == Ty::Condition {
                        ctx.errors.push(CompileError::new(CompileErrorKind::ConditionOutsideIf, value.span));
                        ty = Ty::Error;
                    }
                    // Always define the bind, even on error — see check_binding.
                    ctx.define_bind(name.id, ty);
                }
                Stmt::Launch { call, .. } => { Self::infer_expr(ctx, &call); }
                Stmt::Fork { call, .. } => { Self::infer_expr(ctx, &call); }
                Stmt::Send { loco, call, .. } => {
                    Self::infer_expr(ctx, &loco);
                    Self::infer_expr(ctx, &call);
                }
            }
        }
        // Block's type is the tail expression's type, or Unit if no tail.
        // A bare condition-method call in tail position (no semicolon) must
        // be rejected the same way `Stmt::Expr` rejects it above — a device
        // condition method is only ever legal directly inside `if`/`on`, and
        // without this check it would silently type as `Ty::Condition` here,
        // sail through `check_proc`'s return-type check (skipped entirely
        // when there's no return annotation), and panic in
        // `codegen/lower/expr.rs`'s `lower_intrinsic_call`, which asserts
        // condition methods never reach it outside `if`/`on`.
        match &block.tail {
            Some(tail) => {
                let ty = Self::infer_expr(ctx, tail);
                if ty == Ty::Condition {
                    ctx.errors.push(CompileError::new(CompileErrorKind::ConditionOutsideIf, tail.span));
                    Ty::Error
                } else {
                    ty
                }
            }
            None => Ty::Unit,
        }
    }

    fn infer_init_expr(ctx: &mut ModuleCtx<'_, 'prog>, init: &ast::InitExpr<'prog>) -> Ty {
        let comp_ty = ctx.resolve_type(&init.ty.path);
        if comp_ty.is_error() {
            ctx.errors.push(CompileError::new(
                CompileErrorKind::UnknownTypeName { path: SpurPath::from(&init.ty.path) },
                init.span,
            ));
            return Ty::Error;
        }

        // Store the resolved type so the HirBuilder can find it
        ctx.nodes.insert(init.ty.path.id, comp_ty);

        // Copy field data out to release the borrow on ctx
        let field_info: Vec<(Spur, Ty)> = match ctx.init_fields(comp_ty) {
            Some(fields) => fields.iter().map(|f| (f.0, f.1)).collect(),
            None => {
                ctx.errors.push(CompileError::new(
                    CompileErrorKind::TypeNotConstructable { ty: comp_ty },
                    init.span,
                ));
                return Ty::Error;
            }
        };

        let auto_mask = ctx.auto_allocated_mask(comp_ty);
        let user_field_count = field_info.len() - auto_mask.iter().filter(|&&a| a).count();

        match &init.kind {
            InitKind::Named(named_fields) => {
                // Check for duplicate field names
                let mut seen: std::collections::HashSet<Spur> = std::collections::HashSet::new();
                for fi in named_fields.iter() {
                    if !seen.insert(fi.name.name) {
                        ctx.errors.push(CompileError::new(
                            CompileErrorKind::DuplicateFieldName {
                                field_name: SpurPath::from(&fi.name),
                            },
                            fi.name.span,
                        ));
                    }
                }

                if named_fields.len() != user_field_count {
                    ctx.errors.push(CompileError::new(
                        CompileErrorKind::InitArgCount { expected: user_field_count, found: named_fields.len() },
                        init.span,
                    ));
                }

                let mut covered = vec![false; field_info.len()];
                for fi in named_fields.iter() {
                    // Find field index by name
                    let Some((idx, &(_, expected))) = field_info
                        .iter()
                        .enumerate()
                        .find(|&(_, &(name, _))| name == fi.name.name)
                    else {
                        ctx.errors.push(CompileError::new(
                            CompileErrorKind::FieldNotFound { field_name: SpurPath::from(&fi.name) },
                            fi.name.span,
                        ));
                        continue;
                    };
                    covered[idx] = true;

                    match &fi.value {
                        ast::FieldValue::Ref(ident) => {
                            let found = match ctx.try_bind(ident.id) {
                                Some(ty) => ty,
                                None => {
                                    ctx.errors.push(CompileError::new(
                                        CompileErrorKind::UnresolvedName { path: SpurPath::from(ident) },
                                        ident.span,
                                    ));
                                    Ty::Error
                                }
                            };
                            if !found.is_error() && found != expected {
                                ctx.errors.push(CompileError::new(
                                    CompileErrorKind::InitArgType { index: idx, expected, found },
                                    ident.span,
                                ));
                            }
                            ctx.nodes.insert(ident.id, found);
                            if let Some(bind_id) = ctx.try_bind_id(ident.id) {
                                ctx.resolved.insert(ident.id, ResolvedKind::BindRef(bind_id));
                            }
                        }
                        ast::FieldValue::Inline(sub_init) => {
                            let found = Self::infer_init_expr(ctx, sub_init);
                            if !found.is_error() && found != expected {
                                ctx.errors.push(CompileError::new(
                                    CompileErrorKind::InitArgType { index: idx, expected, found },
                                    sub_init.span,
                                ));
                            }
                        }
                        ast::FieldValue::Expr(sub_expr) => {
                            let found = Self::infer_expr(ctx, sub_expr);
                            if !found.is_error() && found != expected {
                                ctx.errors.push(CompileError::new(
                                    CompileErrorKind::InitArgType { index: idx, expected, found },
                                    sub_expr.span,
                                ));
                            }
                        }
                    }
                }
                // Check for missing required fields (count matched but names were wrong)
                if named_fields.len() == user_field_count {
                    for (idx, covered) in covered.iter().enumerate() {
                        if !covered && !auto_mask.get(idx).copied().unwrap_or(false) {
                            let (_name, _) = field_info[idx];
                            ctx.errors.push(CompileError::new(
                                CompileErrorKind::InitArgCount {
                                    expected: user_field_count,
                                    found: named_fields.len(),
                                },
                                init.span,
                            ));
                            break; // one error is enough
                        }
                    }
                }
            }
        }
        comp_ty
    }

    // ── Resolution helpers ─────────────────────────────

    fn resolve_method(
        ctx: &mut ModuleCtx<'_, 'prog>,
        receiver_ty: Ty,
        method: Spur,
        span: SimpleSpan,
    ) -> TcResult<Id<ProcDef>> {
        match receiver_ty {
            Ty::Composite(comp_id) => {
                ctx.resolve_comp_method(comp_id, method).ok_or_else(|| {
                    ctx.errors.push(CompileError::new(
                        CompileErrorKind::MethodNotFound {
                            receiver_ty,
                            method: SpurPath::from(method),
                            method_span: span,
                        },
                        span,
                    ));
                })
            }
            Ty::Device(dev_id) => {
                ctx.resolve_device_method(dev_id, method).ok_or_else(|| {
                    ctx.errors.push(CompileError::new(
                        CompileErrorKind::MethodNotFound {
                            receiver_ty,
                            method: SpurPath::from(method),
                            method_span: span,
                        },
                        span,
                    ));
                })
            }
            _ => {
                ctx.errors.push(CompileError::new(
                    CompileErrorKind::NotCallable { found: receiver_ty },
                    span,
                ));
                Err(())
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::semantic::env::Env;
    use bumpalo::Bump;
    use std::path::Path;
    use std::sync::atomic::{AtomicU32, Ordering};

    static TEST_DIR_COUNTER: AtomicU32 = AtomicU32::new(0);

    /// A temporary directory that is cleaned up on drop.
    struct TestDir {
        path: std::path::PathBuf,
    }

    impl TestDir {
        fn new() -> Self {
            let n = TEST_DIR_COUNTER.fetch_add(1, Ordering::Relaxed);
            let path = std::env::temp_dir().join(format!("rail_tc_{n}"));
            std::fs::create_dir_all(&path)
                .unwrap_or_else(|e| panic!("failed to create temp dir {path:?}: {e}"));
            Self { path }
        }

        fn write_source(&self, source: &str) {
            let file = self.path.join("test.rail");
            std::fs::write(&file, source)
                .unwrap_or_else(|e| panic!("failed to write {file:?}: {e}"));
        }

        fn path(&self) -> &Path {
            &self.path
        }
    }

    impl Drop for TestDir {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.path);
        }
    }

    /// Parse and type-check a Rail source string, returning the errors.
    /// Panics if parsing or name resolution fails.
    fn check_source(source: &str) -> Vec<CompileError> {
        let dir = TestDir::new();
        dir.write_source(source);

        let arena = Bump::new();
        let mut env = Env::build(dir.path(), &arena).unwrap_or_else(|diags| {
            let msgs: Vec<String> = diags.iter().map(|d| format!("  {:?}: {}", d.span, d.message)).collect();
            panic!(
                "Env::build failed with {} diagnostics:\n{}\nSource:\n{source}",
                diags.len(),
                msgs.join("\n"),
            );
        });

        let (errors, _snapshot) = TypeChecker::new(&mut env).check();
        errors
    }

    // ── Expression type errors ───────────────────────────────

    #[test]
    fn binary_op_type_mismatch() {
        let errors = check_source("proc f() { 1 + true; }");
        assert_eq!(errors.len(), 1, "expected 1 error, got: {errors:#?}");
        assert!(matches!(errors[0].kind, CompileErrorKind::BinaryOpType { .. }));
    }

    #[test]
    fn unary_op_type_mismatch() {
        let errors = check_source("proc f() { not 1; }");
        assert_eq!(errors.len(), 1, "expected 1 error, got: {errors:#?}");
        assert!(matches!(errors[0].kind, CompileErrorKind::UnaryOpType { op: UnaryOp::Not, .. }));
    }

    #[test]
    fn if_cond_not_bool() {
        let errors = check_source("proc f() -> Int { if 1 { 42 } else { 0 } }");
        assert_eq!(errors.len(), 1, "expected 1 error, got: {errors:#?}");
        assert!(matches!(errors[0].kind, CompileErrorKind::IfCondNotBool { .. }));
    }

    #[test]
    fn if_with_condition_method() {
        // is_red() returns Condition — the if-expression should accept it.
        let errors = check_source(
            "let s = new signal {}\nproc f() { if s.is_red() { } }",
        );
        assert_eq!(errors.len(), 0, "expected 0 errors, got: {errors:#?}");
    }

    #[test]
    fn event_handler_with_condition_trigger_accepted() {
        let errors = check_source("let s = new sensor {}\non s.is_active() { }");
        assert_eq!(errors.len(), 0, "expected 0 errors, got: {errors:#?}");
    }

    #[test]
    fn event_handler_with_bool_trigger_rejected() {
        // Deliberately stricter than `if`: Bool is not accepted here, only
        // the six condition-returning device methods.
        let errors = check_source("on true { }");
        assert_eq!(errors.len(), 1, "expected 1 error, got: {errors:#?}");
        assert!(
            matches!(errors[0].kind, CompileErrorKind::EventTriggerNotCondition { .. }),
            "expected EventTriggerNotCondition, got: {:?}",
            errors[0].kind
        );
    }

    #[test]
    fn event_handler_with_int_trigger_rejected() {
        let errors = check_source("on 1 + 1 { }");
        assert_eq!(errors.len(), 1, "expected 1 error, got: {errors:#?}");
        assert!(
            matches!(errors[0].kind, CompileErrorKind::EventTriggerNotCondition { .. }),
            "expected EventTriggerNotCondition, got: {:?}",
            errors[0].kind
        );
    }

    #[test]
    fn condition_method_in_let_binding_rejected() {
        let errors = check_source(
            "let s = new signal {}\nproc f() { let ok = s.is_red(); }",
        );
        assert_eq!(errors.len(), 1, "expected 1 error, got: {errors:#?}");
        assert!(
            matches!(errors[0].kind, CompileErrorKind::ConditionOutsideIf),
            "expected ConditionOutsideIf, got: {:?}",
            errors[0].kind
        );
    }

    #[test]
    fn condition_method_as_bare_statement_rejected() {
        let errors = check_source(
            "let s = new signal {}\nproc f() { s.is_red(); }",
        );
        assert_eq!(errors.len(), 1, "expected 1 error, got: {errors:#?}");
        assert!(
            matches!(errors[0].kind, CompileErrorKind::ConditionOutsideIf),
            "expected ConditionOutsideIf, got: {:?}",
            errors[0].kind
        );
    }

    #[test]
    fn condition_method_as_tail_expression_rejected() {
        // Regression: a condition-method call as a block's *tail* (no
        // semicolon, no return annotation) used to type-check clean —
        // `infer_block`'s tail-expression branch never ran the
        // `ConditionOutsideIf` check that `Stmt::Expr` gets — and would
        // later panic in `lower_intrinsic_call` (codegen/lower/expr.rs),
        // which asserts condition methods never reach it outside `if`/`on`.
        let errors = check_source(
            "let s = new signal {}\nproc f() { s.is_red() }",
        );
        assert_eq!(errors.len(), 1, "expected 1 error, got: {errors:#?}");
        assert!(
            matches!(errors[0].kind, CompileErrorKind::ConditionOutsideIf),
            "expected ConditionOutsideIf, got: {:?}",
            errors[0].kind
        );
    }

    #[test]
    fn condition_method_in_binary_op_rejected() {
        // Previously silently accepted with 0 errors (matched fast-path arm).
        let errors = check_source(
            "let s1 = new signal {}\nlet s2 = new signal {}\nproc f() { if s1.is_red() == s2.is_red() { } }",
        );
        assert_eq!(errors.len(), 1, "expected 1 error, got: {errors:#?}");
        assert!(
            matches!(errors[0].kind, CompileErrorKind::ConditionOutsideIf),
            "expected ConditionOutsideIf, got: {:?}",
            errors[0].kind
        );
    }

    // §3.3 regression: fallback arms used to independently test-and-push
    // per operand side, producing 2 identical errors when both sides were
    // individually wrong. Now each arm pushes exactly one.

    #[test]
    fn binary_op_add_both_sides_wrong_produces_one_error() {
        // Same type (Bool == Bool, so the fast-path structural check
        // passes) but neither side is numeric — this used to hit the
        // buggy independent-per-side `else` branch and push 2 errors.
        let errors = check_source("proc f() { true + false; }");
        assert_eq!(errors.len(), 1, "expected 1 error, got: {errors:#?}");
        assert!(matches!(errors[0].kind, CompileErrorKind::BinaryOpType { .. }));
    }

    #[test]
    fn binary_op_comparison_both_sides_wrong_produces_one_error() {
        let errors = check_source("proc f() { true < false; }");
        assert_eq!(errors.len(), 1, "expected 1 error, got: {errors:#?}");
        assert!(matches!(errors[0].kind, CompileErrorKind::BinaryOpType { .. }));
    }

    #[test]
    fn binary_op_and_or_condition_operands_rejected() {
        // The review's literal repro: two Condition-typed operands
        // (device condition methods) combined with `and`. Same misuse
        // class as `Eq`/`Ne` on `Condition` — gets the same specific
        // ConditionOutsideIf diagnostic instead of a generic BinaryOpType.
        let errors = check_source(
            "let s1 = new signal {}\nlet s2 = new signal {}\nproc f() { if s1.is_red() and s2.is_green() { } }",
        );
        assert_eq!(errors.len(), 1, "expected 1 error, got: {errors:#?}");
        assert!(
            matches!(errors[0].kind, CompileErrorKind::ConditionOutsideIf),
            "expected ConditionOutsideIf, got: {:?}",
            errors[0].kind
        );
    }

    // §3.5 regression: `Ty::Device(id) == Ty::Device(id)` and
    // `Ty::Composite(id) == Ty::Composite(id)` used to be accepted with
    // zero diagnostics (same `Id`, so the old `l == r` fast-path guard
    // matched), then always died two stages later at lowering with a
    // generic `UnlowerableExpression` (no lowering support for device/
    // composite equality exists). Now rejected at type-check time.

    #[test]
    fn device_equality_rejected_at_type_check() {
        // Both bindings share one Ty::Device(id) — `Id<DeviceDef>` is
        // allocated once per type name in `register_builtins`, not per
        // instance — so `l == r` holds here, correctly exercising the
        // fast-path bug this closes.
        let errors = check_source(
            "let s1 = new signal {}\nlet s2 = new signal {}\nproc f() { if s1 == s2 { } }",
        );
        assert_eq!(errors.len(), 1, "expected 1 error, got: {errors:#?}");
        assert!(
            matches!(errors[0].kind, CompileErrorKind::BinaryOpType { .. }),
            "expected BinaryOpType, got: {:?}",
            errors[0].kind
        );
    }

    #[test]
    fn composite_equality_rejected_at_type_check() {
        let errors = check_source(
            "composite Foo { a: Int }\n\
             let c1 = new Foo { a: 1 }\n\
             let c2 = new Foo { a: 2 }\n\
             proc f() { if c1 == c2 { } }",
        );
        assert_eq!(errors.len(), 1, "expected 1 error, got: {errors:#?}");
        assert!(
            matches!(errors[0].kind, CompileErrorKind::BinaryOpType { .. }),
            "expected BinaryOpType, got: {:?}",
            errors[0].kind
        );
    }

    #[test]
    fn if_branch_type_mismatch() {
        let errors = check_source("proc f() -> Int { if true { 1 } else { true } }");
        assert_eq!(errors.len(), 1, "expected 1 error, got: {errors:#?}");
        assert!(matches!(errors[0].kind, CompileErrorKind::IfBranchMismatch { .. }));
    }

    // ── Init errors ──────────────────────────────────────────

    #[test]
    fn init_arg_count_mismatch() {
        // Built-in device `loco` has 1 user-facing field (addr: Int).
        // Passing 0 args should produce InitArgCount.
        let errors = check_source("let x = new loco {}\n");
        assert_eq!(errors.len(), 1, "expected 1 error, got: {errors:#?}");
        if let CompileErrorKind::InitArgCount { expected, found } = &errors[0].kind {
            assert_eq!(*expected, 1);
            assert_eq!(*found, 0);
        } else {
            panic!("expected InitArgCount, got: {:?}", errors[0].kind);
        }
    }

    #[test]
    fn init_arg_type_mismatch() {
        // Composite with two Int fields. Passing Bool at index 0 should produce InitArgType.
        let errors = check_source(
            "composite TwoFields { a: Int b: Int }\n\
             let x = new TwoFields { a: true, b: 1 }\n",
        );
        assert_eq!(errors.len(), 1, "expected 1 error, got: {errors:#?}");
        assert!(
            matches!(&errors[0].kind, CompileErrorKind::InitArgType { index: 0, expected: Ty::Int, found: Ty::Bool }),
            "expected InitArgType(index=0, Int, Bool), got: {:?}",
            errors[0].kind
        );
    }

    #[test]
    fn duplicate_field_name() {
        let errors = check_source(
            "composite TwoFields { a: Int b: Bool }\n\
             let x = new TwoFields { a: 1, a: 2 }\n",
        );
        assert!(
            errors.iter().any(|e| matches!(&e.kind, CompileErrorKind::DuplicateFieldName { .. })),
            "expected DuplicateFieldName, got errors: {errors:#?}"
        );
    }

    // ── Field/method errors ──────────────────────────────────

    #[test]
    fn field_access_on_non_composite() {
        let errors = check_source("proc f() -> Int { 1.field }");
        assert_eq!(errors.len(), 1, "expected 1 error, got: {errors:#?}");
        assert!(
            matches!(&errors[0].kind, CompileErrorKind::FieldAccessOnNonComposite { found: Ty::Int, .. }),
            "expected FieldAccessOnNonComposite, got: {:?}",
            errors[0].kind
        );
    }

    #[test]
    fn reference_to_error_typed_binding_does_not_panic() {
        // `x`'s initializer type-errors (1 has no field `.field`), leaving
        // its bind slot unassigned pre-fix; `x + 1` then dereferences it.
        // Must not panic, and must not cascade a second diagnostic.
        let errors = check_source("proc f() { let x = 1.field; x + 1; }");
        assert_eq!(errors.len(), 1, "expected exactly 1 error (no cascade), got: {errors:#?}");
        assert!(
            matches!(&errors[0].kind, CompileErrorKind::FieldAccessOnNonComposite { found: Ty::Int, .. }),
            "expected FieldAccessOnNonComposite, got: {:?}",
            errors[0].kind
        );
    }

    #[test]
    fn method_not_found() {
        // Create a composite with a method, then call a non-existent method on it.
        let errors = check_source(
            "composite MyType { a: Int }\n\
              let x = new MyType { a: 42 }\n\
             proc f() { x.nonexistent() }\n",
        );
        assert!(
            errors.iter().any(|e| matches!(&e.kind, CompileErrorKind::MethodNotFound { .. })),
            "expected MethodNotFound, got errors: {errors:#?}"
        );
    }

    // ── Return type annotation error ─────────────────────────

    #[test]
    fn return_type_mismatch() {
        let errors = check_source("proc f() -> Int { true }");
        assert_eq!(errors.len(), 1, "expected 1 error, got: {errors:#?}");
        assert!(
            matches!(&errors[0].kind, CompileErrorKind::ReturnTypeMismatch { annotated: Ty::Int, inferred: Ty::Bool, .. }),
            "expected ReturnTypeMismatch(Int, Bool), got: {:?}",
            errors[0].kind
        );
    }

    // ── Success path ─────────────────────────────────────────

    #[test]
    fn type_check_simple_proc() {
        // A valid proc with binary ops, let bindings, and binding references.
        let errors = check_source("proc f() -> Int { let x = 1 + 2; x }");
        assert!(
            errors.is_empty(),
            "expected no type errors, got: {errors:#?}"
        );
    }

    // ── Call errors ──────────────────────────────────────────

    #[test]
    fn call_arg_count_mismatch() {
        let errors = check_source(
            "proc foo(x: Int) -> Int { x }\nproc f() { foo(); }",
        );
        assert_eq!(errors.len(), 1, "expected 1 error, got: {errors:#?}");
        if let CompileErrorKind::CallArgCount { expected, found, .. } = &errors[0].kind {
            assert_eq!(*expected, 1, "expected 1 arg, got CallArgCount({expected}, {found})");
            assert_eq!(*found, 0);
        } else {
            panic!("expected CallArgCount, got: {:?}", errors[0].kind);
        }
    }

    #[test]
    fn call_arg_type_mismatch() {
        let errors = check_source(
            "proc bar(x: Int) -> Int { x }\nproc f() { bar(true); }",
        );
        assert_eq!(errors.len(), 1, "expected 1 error, got: {errors:#?}");
        assert!(matches!(&errors[0].kind, CompileErrorKind::CallArgType { index: 0, expected: Ty::Int, found: Ty::Bool }));
    }

    #[test]
    fn not_callable() {
        let errors = check_source("proc f() { let x = 42; x(); }");
        assert_eq!(errors.len(), 1, "expected 1 error, got: {errors:#?}");
        assert!(matches!(&errors[0].kind, CompileErrorKind::NotCallable { found: Ty::Int }));
    }

}
