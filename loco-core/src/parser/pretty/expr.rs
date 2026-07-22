//! AST pretty printer for expressions (binary, unary, calls, literals).
use core::fmt;

use super::{DisplayWith, PrettyCtx};
use crate::parser::ast::{BinaryOp, Block, Expr, ExprKind, Ident, Literal, PathIdent, Type, UnaryOp};
use crate::shared::interner::resolve;

impl DisplayWith for BinaryOp {
    type Ctx = PrettyCtx;

    fn fmt_with(&self, f: &mut fmt::Formatter<'_>, _ctx: &mut PrettyCtx) -> fmt::Result {
        match self {
            BinaryOp::Or => f.write_str("or"),
            BinaryOp::And => f.write_str("and"),
            BinaryOp::Eq => f.write_str("=="),
            BinaryOp::Ne => f.write_str("!="),
            BinaryOp::Lt => f.write_str("<"),
            BinaryOp::Gt => f.write_str(">"),
            BinaryOp::Le => f.write_str("<="),
            BinaryOp::Ge => f.write_str(">="),
            BinaryOp::Add => f.write_str("+"),
            BinaryOp::Sub => f.write_str("-"),
        }
    }
}

impl DisplayWith for UnaryOp {
    type Ctx = PrettyCtx;

    fn fmt_with(&self, f: &mut fmt::Formatter<'_>, _ctx: &mut PrettyCtx) -> fmt::Result {
        match self {
            UnaryOp::Not => f.write_str("not "),
            UnaryOp::Neg => f.write_str("-"),
        }
    }
}

impl DisplayWith for Literal {
    type Ctx = PrettyCtx;

    fn fmt_with(&self, f: &mut fmt::Formatter<'_>, _ctx: &mut PrettyCtx) -> fmt::Result {
        match self {
            Literal::Int(n) => write!(f, "{n}"),
            Literal::Float(n) => write!(f, "{n}"),
            Literal::Bool(true) => f.write_str("true"),
            Literal::Bool(false) => f.write_str("false"),
            Literal::String(spur) => {
                let s = resolve(*spur);
                write!(f, "\"{s}\"")
            }
            Literal::Char(c) => write!(f, "'{c}'"),
            Literal::Unit => f.write_str("Unit"),
        }
    }
}

impl<S> DisplayWith for Ident<S> {
    type Ctx = PrettyCtx;

    fn fmt_with(&self, f: &mut fmt::Formatter<'_>, _ctx: &mut PrettyCtx) -> fmt::Result {
        f.write_str(resolve(self.name))
    }
}

impl<S> DisplayWith for PathIdent<'_, S> {
    type Ctx = PrettyCtx;

    fn fmt_with(&self, f: &mut fmt::Formatter<'_>, ctx: &mut PrettyCtx) -> fmt::Result {
        for (i, seg) in self.segments.iter().enumerate() {
            if i > 0 {
                f.write_str("::")?;
            }
            seg.fmt_with(f, ctx)?;
        }
        Ok(())
    }
}

impl<S> DisplayWith for Type<'_, S> {
    type Ctx = PrettyCtx;

    fn fmt_with(&self, f: &mut fmt::Formatter<'_>, ctx: &mut PrettyCtx) -> fmt::Result {
        self.path.fmt_with(f, ctx)
    }
}

impl<S> DisplayWith for Expr<'_, S> {
    type Ctx = PrettyCtx;

    fn fmt_with(&self, f: &mut fmt::Formatter<'_>, ctx: &mut PrettyCtx) -> fmt::Result {
        match &self.kind {
            ExprKind::Lit(lit) => lit.fmt_with(f, ctx),
            ExprKind::Path(path) => path.fmt_with(f, ctx),
            ExprKind::Block(block) => block.fmt_with(f, ctx),
            ExprKind::Field { receiver, name } => {
                receiver.fmt_with(f, ctx)?;
                write!(f, ".{}", resolve(*name))
            }
            ExprKind::Call { callee, args } => {
                callee.fmt_with(f, ctx)?;
                f.write_str("(")?;
                for (i, arg) in args.iter().enumerate() {
                    if i > 0 {
                        f.write_str(", ")?;
                    }
                    arg.fmt_with(f, ctx)?;
                }
                f.write_str(")")
            }
            ExprKind::MethodCall {
                proc: callee,
                method,
                args,
            } => {
                callee.fmt_with(f, ctx)?;
                write!(f, ".{}(", resolve(*method))?;
                for (i, arg) in args.iter().enumerate() {
                    if i > 0 {
                        f.write_str(", ")?;
                    }
                    arg.fmt_with(f, ctx)?;
                }
                f.write_str(")")
            }
            ExprKind::Binary { lhs, rhs, op } => {
                lhs.fmt_with(f, ctx)?;
                f.write_str(" ")?;
                op.fmt_with(f, ctx)?;
                f.write_str(" ")?;
                rhs.fmt_with(f, ctx)
            }
            ExprKind::Unary { op, expr } => {
                op.fmt_with(f, ctx)?;
                expr.fmt_with(f, ctx)
            }
            ExprKind::If { cond, then, else_ } => {
                f.write_str("if ")?;
                cond.fmt_with(f, ctx)?;
                f.write_str(" ")?;
                then.fmt_with(f, ctx)?;
                if let Some(el) = else_ {
                    f.write_str(" else ")?;
                    el.fmt_with(f, ctx)?;
                }
                Ok(())
            }
            ExprKind::Paren(inner) => {
                f.write_str("(")?;
                inner.fmt_with(f, ctx)?;
                f.write_str(")")
            }
        }
    }
}

impl<S> DisplayWith for Block<'_, S> {
    type Ctx = PrettyCtx;

    fn fmt_with(&self, f: &mut fmt::Formatter<'_>, ctx: &mut PrettyCtx) -> fmt::Result {
        f.write_str("{")?;
        if self.stmts.is_empty() && self.tail.is_none() {
            return f.write_str(" }");
        }
        ctx.nest(f, |ctx, f| {
            for stmt in self.stmts {
                ctx.newline(f)?;
                stmt.fmt_with(f, ctx)?;
            }
            if let Some(tail) = &self.tail {
                ctx.newline(f)?;
                tail.fmt_with(f, ctx)?;
            }
            Ok(())
        })?;
        ctx.newline(f)?;
        f.write_str("}")
    }
}
