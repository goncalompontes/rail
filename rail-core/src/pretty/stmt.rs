use core::fmt;

use super::{DisplayWith, PrettyCtx};
use crate::ast::Stmt;

impl<S> DisplayWith for Stmt<'_, S> {
    type Ctx = PrettyCtx;

    fn fmt_with(&self, f: &mut fmt::Formatter<'_>, ctx: &mut PrettyCtx) -> fmt::Result {
        match self {
            Stmt::Expr(expr) => expr.fmt_with(f, ctx),
            Stmt::Block(block) => block.fmt_with(f, ctx),
            Stmt::Binding {
                name,
                value,
                span: _,
            } => {
                f.write_str("let ")?;
                name.fmt_with(f, ctx)?;
                f.write_str(" = ")?;
                value.fmt_with(f, ctx)
            }
            Stmt::Launch {
                callee,
                args,
                span: _,
            } => {
                f.write_str("launch ")?;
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
            Stmt::Fork { callee, args, .. } => {
                f.write_str("fork ")?;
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
            Stmt::Send {
                loco, callee, args, ..
            } => {
                f.write_str("send ")?;
                loco.fmt_with(f, ctx)?;
                f.write_str(" ")?;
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
        }
    }
}
