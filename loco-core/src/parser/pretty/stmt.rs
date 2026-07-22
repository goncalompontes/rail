//! AST pretty printer for statements (bindings, launch, fork, send).
use core::fmt;

use super::{DisplayWith, PrettyCtx};
use crate::parser::ast::{ExprKind, Stmt};

impl<S> DisplayWith for Stmt<'_, S> {
    type Ctx = PrettyCtx;

    fn fmt_with(&self, f: &mut fmt::Formatter<'_>, ctx: &mut PrettyCtx) -> fmt::Result {
        match self {
            Stmt::Expr(expr) => {
                expr.fmt_with(f, ctx)?;
                f.write_str(";")
            }
            Stmt::Block(block) => block.fmt_with(f, ctx),
            Stmt::Binding {
                name,
                value,
                span: _,
            } => {
                f.write_str("let ")?;
                name.fmt_with(f, ctx)?;
                f.write_str(" = ")?;
                value.fmt_with(f, ctx)?;
                f.write_str(";")
            }
            Stmt::Launch { call, .. } => write_launch_fork_call(f, ctx, "launch", &call),
            Stmt::Fork { call, .. } => write_launch_fork_call(f, ctx, "fork", &call),
            Stmt::Send { loco, call, .. } => {
                f.write_str("send ")?;
                loco.fmt_with(f, ctx)?;
                f.write_str(" ")?;
                write_launch_fork_call(f, ctx, "", &call)
            }
        }
    }
}

fn write_launch_fork_call<S>(
    f: &mut fmt::Formatter<'_>,
    ctx: &mut PrettyCtx,
    keyword: &str,
    call: &crate::parser::ast::Expr<'_, S>,
) -> fmt::Result {
    if !keyword.is_empty() {
        f.write_str(keyword)?;
        f.write_str(" ")?;
    }
    match &call.kind {
        ExprKind::Call { callee, args } => {
            callee.fmt_with(f, ctx)?;
            f.write_str("(")?;
            for (i, arg) in args.iter().enumerate() {
                if i > 0 {
                    f.write_str(", ")?;
                }
                arg.fmt_with(f, ctx)?;
            }
            f.write_str(");")
        }
        ExprKind::MethodCall { proc, method, args } => {
            proc.fmt_with(f, ctx)?;
            f.write_str(".")?;
            f.write_str(&crate::shared::interner::resolve(*method))?;
            f.write_str("(")?;
            for (i, arg) in args.iter().enumerate() {
                if i > 0 {
                    f.write_str(", ")?;
                }
                arg.fmt_with(f, ctx)?;
            }
            f.write_str(");")
        }
        _ => {
            call.fmt_with(f, ctx)?;
            f.write_str(";")
        }
    }
}
