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
        }
    }
}
