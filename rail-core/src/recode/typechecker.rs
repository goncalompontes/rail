use chumsky::span::SimpleSpan;

use crate::{
    interner,
    recode::{
        ctx::ModuleCtx,
        env::Env,
        module_tree::{ModuleId, ModuleKind},
    },
};

/// Result of type-checking a single expression or construct.
/// Placeholder — will be replaced by HirProgram types.
pub enum TypedNode {
    Int,
    Float,
    Bool,
    String,
    Char,
    Unit,
}

/// A type error produced during type checking.
#[derive(Debug)]
pub struct TypeError {
    pub kind: TypeErrorKind,
    pub span: SimpleSpan,
}

#[derive(Debug)]
pub enum TypeErrorKind {
    TypeMismatch { expected: String, found: String },
    UnresolvedName(String),
    ArityMismatch { expected: usize, found: usize },
    Custom(String),
}

/// The type checker.
///
/// Consumes a fully-resolved `Env` (module tree, definitions, name
/// bindings) and produces type errors + a typed IR.
///
/// Usage:
/// ```ignore
/// let mut env = Env::build(source_dir, arena)?;
/// let (errors, typed) = TypeChecker::new(&mut env).check();
/// ```
pub struct TypeChecker<'prog> {
    env: &'prog mut Env<'prog>,
    errors: Vec<TypeError>,
}

impl<'prog> TypeChecker<'prog> {
    pub fn new(env: &'prog mut Env<'prog>) -> Self {
        Self {
            env,
            errors: Vec::new(),
        }
    }

    /// Run the full type check.
    ///
    /// Returns `(errors, ())` where `()` is a placeholder for the
    /// typed IR (HirProgram) — to be filled in once the HIR types
    /// are defined.
    pub fn check(mut self) -> (Vec<TypeError>, ()) {
        // Collect file module IDs so we can iterate while borrowing
        // different fields of Env separately.
        let file_ids: Vec<ModuleId<'prog>> = self
            .env
            .modules
            .ids()
            .filter(|&id| matches!(self.env.modules[id], ModuleKind::File(_)))
            .collect();

        for module_id in file_ids {
            self.check_module(module_id);
        }

        let errors = std::mem::take(&mut self.errors);
        (errors, ())
    }

    fn check_module(&mut self, module_id: ModuleId<'prog>) {
        let store = &mut self.env.store;
        let modules = &self.env.modules;
        let root_id = self.env.root_id;

        let ModuleKind::File(ref file) = modules[module_id] else {
            return;
        };

        let mut ctx = ModuleCtx::new(
            store,
            modules,
            &file.namespace,
            &file.binds,
            root_id,
            &file.rel_path,
        );

        for item in file.program.items {
            match item {
                crate::ast::ProgramItem::Proc(def) => {
                    // TODO: check_proc(&mut ctx, def);
                }
                crate::ast::ProgramItem::Composite(def) => {
                    // TODO: check_composite(&mut ctx, def);
                }
                crate::ast::ProgramItem::Binding(def) => {
                    // TODO: check_binding(&mut ctx, def);
                }
                crate::ast::ProgramItem::Startup(block) => {
                    // TODO: check_startup(&mut ctx, block);
                }
                _ => {}
            }
        }
    }

    /// Emit a type error for recovery.
    fn emit_error(&mut self, kind: TypeErrorKind, span: SimpleSpan) {
        self.errors.push(TypeError { kind, span });
    }
}
