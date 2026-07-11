//! AST pretty printer for declarations (procedures, composites, bindings).
use core::fmt;

use super::{DisplayWith, PrettyCtx};
use crate::parser::ast::{
    ActorDef, ActorState, ActorTransition, BindingDecl, BindingKind, CompositeDef, CompositeField,
    CompositeItem, FieldInit, FieldValue, ImportDecl, InitExpr, InitKind, InitialState, Param,
    ProcDef, Program, ProgramItem, Visibility,
};
use crate::shared::interner::resolve;

impl<S> DisplayWith for ImportDecl<'_, S> {
    type Ctx = PrettyCtx;

    fn fmt_with(&self, f: &mut fmt::Formatter<'_>, ctx: &mut PrettyCtx) -> fmt::Result {
        match self {
            ImportDecl::Wildcard { path, span: _ } => {
                f.write_str("import ")?;
                path.fmt_with(f, ctx)?;
                f.write_str("::*")
            }
            ImportDecl::Selected { path, names } => {
                f.write_str("import ")?;
                path.fmt_with(f, ctx)?;
                f.write_str("::{")?;
                for (i, name) in names.iter().enumerate() {
                    if i > 0 {
                        f.write_str(", ")?;
                    }
                    f.write_str(resolve(*name))?;
                }
                f.write_str("}")
            }
        }
    }
}

impl<S> DisplayWith for Param<'_, S> {
    type Ctx = PrettyCtx;

    fn fmt_with(&self, f: &mut fmt::Formatter<'_>, ctx: &mut PrettyCtx) -> fmt::Result {
        self.name.fmt_with(f, ctx)?;
        f.write_str(": ")?;
        self.ty.fmt_with(f, ctx)
    }
}

impl<S> DisplayWith for ProcDef<'_, S> {
    type Ctx = PrettyCtx;

    fn fmt_with(&self, f: &mut fmt::Formatter<'_>, ctx: &mut PrettyCtx) -> fmt::Result {
        if self.public == Visibility::Public {
            f.write_str("pub ")?;
        }
        f.write_str("proc ")?;
        self.name.fmt_with(f, ctx)?;
        f.write_str("(")?;
        for (i, param) in self.params.iter().enumerate() {
            if i > 0 {
                f.write_str(", ")?;
            }
            param.fmt_with(f, ctx)?;
        }
        f.write_str(")")?;
        if let Some(ret) = &self.ret_ty {
            f.write_str(" -> ")?;
            ret.fmt_with(f, ctx)?;
        }
        f.write_str(" ")?;
        self.body.fmt_with(f, ctx)
    }
}

impl<S> DisplayWith for CompositeDef<'_, S> {
    type Ctx = PrettyCtx;

    fn fmt_with(&self, f: &mut fmt::Formatter<'_>, ctx: &mut PrettyCtx) -> fmt::Result {
        f.write_str("composite ")?;
        self.name.fmt_with(f, ctx)?;
        f.write_str(" {")?;
        if self.fields.is_empty() && self.items.is_empty() {
            return f.write_str(" }");
        }
        ctx.nest(f, |ctx, f| {
            for field in self.fields {
                ctx.newline(f)?;
                field.fmt_with(f, ctx)?;
            }
            if !self.fields.is_empty() && !self.items.is_empty() {
                f.write_str("\n")?;
            }
            for item in self.items {
                ctx.newline(f)?;
                item.fmt_with(f, ctx)?;
            }
            Ok(())
        })?;
        ctx.newline(f)?;
        f.write_str("}")
    }
}

impl<S> DisplayWith for CompositeField<'_, S> {
    type Ctx = PrettyCtx;

    fn fmt_with(&self, f: &mut fmt::Formatter<'_>, ctx: &mut PrettyCtx) -> fmt::Result {
        self.name.fmt_with(f, ctx)?;
        f.write_str(": ")?;
        self.ty.fmt_with(f, ctx)
    }
}

impl<S> DisplayWith for CompositeItem<'_, S> {
    type Ctx = PrettyCtx;

    fn fmt_with(&self, f: &mut fmt::Formatter<'_>, ctx: &mut PrettyCtx) -> fmt::Result {
        match self {
            CompositeItem::Proc(proc_def) => proc_def.fmt_with(f, ctx),
            CompositeItem::Actor(actor) => actor.fmt_with(f, ctx),
        }
    }
}

impl<S> DisplayWith for ActorDef<'_, S> {
    type Ctx = PrettyCtx;

    fn fmt_with(&self, f: &mut fmt::Formatter<'_>, ctx: &mut PrettyCtx) -> fmt::Result {
        f.write_str("actor {")?;
        if self.states.is_empty() {
            return f.write_str(" }");
        }
        ctx.nest(f, |ctx, f| {
            for state in self.states {
                ctx.newline(f)?;
                state.fmt_with(f, ctx)?;
            }
            Ok(())
        })?;
        ctx.newline(f)?;
        f.write_str("}")
    }
}

impl<S> DisplayWith for ActorState<'_, S> {
    type Ctx = PrettyCtx;

    fn fmt_with(&self, f: &mut fmt::Formatter<'_>, ctx: &mut PrettyCtx) -> fmt::Result {
        if self.initial == InitialState::Yes {
            f.write_str("start ")?;
        }
        f.write_str("state ")?;
        self.name.fmt_with(f, ctx)?;
        if !self.transitions.is_empty() {
            ctx.nest(f, |ctx, f| {
                for trans in self.transitions {
                    ctx.newline(f)?;
                    trans.fmt_with(f, ctx)?;
                }
                Ok(())
            })?;
        }
        Ok(())
    }
}

impl<S> DisplayWith for ActorTransition<'_, S> {
    type Ctx = PrettyCtx;

    fn fmt_with(&self, f: &mut fmt::Formatter<'_>, ctx: &mut PrettyCtx) -> fmt::Result {
        if let Some(cond) = &self.condition {
            f.write_str("on ")?;
            cond.fmt_with(f, ctx)?;
            f.write_str(" ")?;
        }
        f.write_str("=> ")?;
        self.target.fmt_with(f, ctx)?;
        if let Some(action) = &self.action {
            f.write_str(" do ")?;
            action.fmt_with(f, ctx)?;
        }
        Ok(())
    }
}

impl<S> DisplayWith for BindingDecl<'_, S> {
    type Ctx = PrettyCtx;

    fn fmt_with(&self, f: &mut fmt::Formatter<'_>, ctx: &mut PrettyCtx) -> fmt::Result {
        f.write_str("let ")?;
        self.name.fmt_with(f, ctx)?;
        f.write_str(" = ")?;
        self.value.fmt_with(f, ctx)
    }
}

impl<S> DisplayWith for BindingKind<'_, S> {
    type Ctx = PrettyCtx;

    fn fmt_with(&self, f: &mut fmt::Formatter<'_>, ctx: &mut PrettyCtx) -> fmt::Result {
        match self {
            BindingKind::Const(expr) => {
                f.write_str("const ")?;
                expr.fmt_with(f, ctx)
            }
            BindingKind::Init(init) => init.fmt_with(f, ctx),
        }
    }
}

impl<S> DisplayWith for InitExpr<'_, S> {
    type Ctx = PrettyCtx;

    fn fmt_with(&self, f: &mut fmt::Formatter<'_>, ctx: &mut PrettyCtx) -> fmt::Result {
        f.write_str("new ")?;
        self.ty.fmt_with(f, ctx)?;
        self.kind.fmt_with(f, ctx)
    }
}

impl<S> DisplayWith for InitKind<'_, S> {
    type Ctx = PrettyCtx;

    fn fmt_with(&self, f: &mut fmt::Formatter<'_>, ctx: &mut PrettyCtx) -> fmt::Result {
        match self {
            InitKind::Positional(args) => {
                f.write_str("(")?;
                for (i, arg) in args.iter().enumerate() {
                    if i > 0 {
                        f.write_str(", ")?;
                    }
                    arg.fmt_with(f, ctx)?;
                }
                f.write_str(")")
            }
            InitKind::Named(fields) => {
                f.write_str(" {")?;
                for (i, field) in fields.iter().enumerate() {
                    if i > 0 {
                        f.write_str(",")?;
                    }
                    f.write_str(" ")?;
                    field.fmt_with(f, ctx)?;
                }
                f.write_str(" }")
            }
        }
    }
}

impl<S> DisplayWith for FieldInit<'_, S> {
    type Ctx = PrettyCtx;

    fn fmt_with(&self, f: &mut fmt::Formatter<'_>, ctx: &mut PrettyCtx) -> fmt::Result {
        self.name.fmt_with(f, ctx)?;
        f.write_str(": ")?;
        self.value.fmt_with(f, ctx)
    }
}

impl<S> DisplayWith for FieldValue<'_, S> {
    type Ctx = PrettyCtx;

    fn fmt_with(&self, f: &mut fmt::Formatter<'_>, ctx: &mut PrettyCtx) -> fmt::Result {
        match self {
            FieldValue::Ref(ident) => ident.fmt_with(f, ctx),
            FieldValue::Inline(init) => init.fmt_with(f, ctx),
        }
    }
}

impl<S> DisplayWith for ProgramItem<'_, S> {
    type Ctx = PrettyCtx;

    fn fmt_with(&self, f: &mut fmt::Formatter<'_>, ctx: &mut PrettyCtx) -> fmt::Result {
        match self {
            ProgramItem::Automation(def) => {
                f.write_str("automation ")?;
                def.name.fmt_with(f, ctx)?;
                f.write_str(" = \"")?;
                f.write_str(resolve(def.description))?;
                f.write_str("\" ")?;
                def.body.fmt_with(f, ctx)
            }
            ProgramItem::Binding(binding) => binding.fmt_with(f, ctx),
            ProgramItem::Composite(composite) => composite.fmt_with(f, ctx),
            ProgramItem::Import(import) => import.fmt_with(f, ctx),
            ProgramItem::Proc(proc_def) => proc_def.fmt_with(f, ctx),
            ProgramItem::Route(def) => {
                f.write_str("route ")?;
                def.name.fmt_with(f, ctx)?;
                f.write_str(" = \"")?;
                f.write_str(resolve(def.description))?;
                f.write_str("\" ")?;
                def.body.fmt_with(f, ctx)
            }
            ProgramItem::Startup(block) => {
                f.write_str("startup ")?;
                block.fmt_with(f, ctx)
            }
        }
    }
}

impl<S> DisplayWith for Program<'_, S> {
    type Ctx = PrettyCtx;

    fn fmt_with(&self, f: &mut fmt::Formatter<'_>, ctx: &mut PrettyCtx) -> fmt::Result {
        for (i, item) in self.items.iter().enumerate() {
            if i > 0 {
                f.write_str("\n\n")?;
            }
            item.fmt_with(f, ctx)?;
        }
        Ok(())
    }
}
