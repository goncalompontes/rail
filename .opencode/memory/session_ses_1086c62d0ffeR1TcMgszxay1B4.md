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
Execute Wave 1 of the bidirectional type checking plan for the Rail compiler project at /home/pontes/rail.

## Step 1: Create the new file

Create `/home/pontes/rail/rail-core/src/semantic/type_check.rs` with the following content. This is the type checker module for the Rail compiler.

```rust
//! Bidirectional type checker for the Rail compiler.
//!
//! This pass runs after name resolution and validates that all expressions
//! and procedure signatures are well-typed according to the Rail type system.
//!
//! # Type universe (D-01)
//!
//! The Rail type system supports:
//! - Primitives: `Int`, `Float`, `Bool`, `String`, `Unit`
//! - Function types: `fn(T1, T2, ...) -> Ret`
//!
//! Deferred: composite/user-defined types, generics, type classes, subtyping.
//!
//! # Architecture
//!
//! The checker is a single pass (`TypeChecker`) that walks the AST after name
//! resolution has determined what every name refers to. It implements
//! bidirectional type checking:
//!
//! - **Synthesis** (`infer_expr`): given an expression with no expected type,
//!   determine what type it evaluates to.
//! - **Checking** (`check_expr`): given an expression and an expected type,
//!   verify the expression conforms.

use std::{
    collections::HashMap,
    path::PathBuf,
};

use bumpalo::Bump;
use chumsky::span::SimpleSpan;
use lasso::Spur;

use crate::{
    ast::{
        BindingDecl, BindingKind, BinaryOp, Block, Expr, ExprKind, InitExpr,
        Literal, Param, ProcDef, Program, ProgramItem, Stmt, Type, UnaryOp,
    },
    interner,
    parser::NodeId,
};

use super::resolution::{ModuleData, ResolvedDef};

// ── Type universe (D-01) ─────────────────────────────────────────────

/// The internal type representation for the Rail type system.
///
/// Builtin types (`Int`, `Float`, `Bool`, `String`, `Unit`) are
/// distinguished from function types which carry parameter types and a
/// return type.
#[derive(Debug, Clone, PartialEq)]
pub enum TypeKind {
    Int,
    Float,
    Bool,
    String,
    Unit,
    Function {
        params: Vec<TypeKind>,
        ret: Box<TypeKind>,
    },
}

impl std::fmt::Display for TypeKind {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            TypeKind::Int => write!(f, "Int"),
            TypeKind::Float => write!(f, "Float"),
            TypeKind::Bool => write!(f, "Bool"),
            TypeKind::String => write!(f, "String"),
            TypeKind::Unit => write!(f, "Unit"),
            TypeKind::Function { params, ret } => {
                write!(f, "fn(")?;
                for (i, p) in params.iter().enumerate() {
                    if i > 0 {
                        write!(f, ", ")?;
                    }
                    write!(f, "{p}")?;
                }
                write!(f, ") -> {ret}")
            }
        }
    }
}

// ── Error types (D-03) ───────────────────────────────────────────────

/// A type error with source location.
#[derive(Debug)]
pub struct TypeError {
    pub kind: TypeErrorKind,
    pub span: SimpleSpan,
}

/// Categories of type errors.
#[derive(Debug)]
pub enum TypeErrorKind {
    /// Expression evaluated to an unexpected type.
    TypeMismatch {
        expected: TypeKind,
        found: TypeKind,
    },
    /// Call argument count mismatch.
    CallArgCount {
        name: Spur,
        expected: usize,
        found: usize,
    },
    /// A specific argument's type didn't match the parameter type.
    CallArgType {
        index: usize,
        expected: TypeKind,
        found: TypeKind,
    },
    /// In an if-expression, the then/else branches have different types.
    IfBranchMismatch {
        then_ty: TypeKind,
        else_ty: TypeKind,
    },
    /// The condition of an if-expression is not Bool.
    IfCondNotBool {
        found: TypeKind,
    },
    /// Binary operator operand type violation.
    BinaryOpType {
        op: BinaryOp,
        lhs: TypeKind,
        rhs: TypeKind,
    },
    /// Unary operator operand type violation.
    UnaryOpType {
        op: UnaryOp,
        found: TypeKind,
    },
    /// Not-callable expression used as a callee.
    NotCallable {
        found: TypeKind,
    },
    /// Proc has a declared return type but body's last expression type
    /// does not match.
    ReturnTypeMismatch {
        proc_name: Spur,
        expected: TypeKind,
        found: TypeKind,
    },
    /// Proc body evaluates to non-Unit but has no declared return type
    /// (only allowed when body is Unit-typed).
    MissingReturnAnnotation {
        proc_name: Spur,
        found: TypeKind,
    },
    /// Field access on a non-composite value.
    FieldAccessOnNonComposite {
        found: TypeKind,
        field_name: Spur,
    },
    /// Name resolved to something that is not a value expression.
    NameNotAnExpression {
        def: ResolvedDef,
    },
    /// Unresolved type name used in a type annotation position.
    UnknownTypeName {
        name: Spur,
    },
}

// ── TypeChecker struct (D-02, D-03) ──────────────────────────────────

/// The bidirectional type checker.
///
/// Walks the AST after name resolution and:
/// - Infers types for all expressions (`infer_expr`)
/// - Checks expressions against expected types (`check_expr`)
/// - Validates procedure signatures against their bodies
/// - Infers types for let-bindings from their initializers
pub struct TypeChecker<'a, 'bump> {
    /// Resolved definitions from name resolution.
    resolutions: &'a HashMap<NodeId, ResolvedDef>,
    /// All loaded modules (main + imports).
    modules: &'a HashMap<PathBuf, ModuleData<'bump>>,
    /// Inferred types for let-bindings (keyed by binding's NodeId).
    binding_types: HashMap<NodeId, TypeKind>,
    /// Accumulated type errors.
    errors: Vec<TypeError>,
}

impl<'a, 'bump> TypeChecker<'a, 'bump> {
    /// Create a new type checker with the given name resolution output.
    pub fn new(
        resolutions: &'a HashMap<NodeId, ResolvedDef>,
        modules: &'a HashMap<PathBuf, ModuleData<'bump>>,
    ) -> Self {
        TypeChecker {
            resolutions,
            modules,
            binding_types: HashMap::new(),
            errors: Vec::new(),
        }
    }

    /// Entry point: type-check the entire program.
    ///
    /// Walks all top-level items in order, collecting type errors.
    /// Returns the list of errors (empty if the program is well-typed).
    pub fn check_program(&mut self, program: &'bump Program<'bump>) -> Vec<TypeError> {
        for item in program.items.iter() {
            match item {
                ProgramItem::Proc(proc_def) => self.check_proc_def(proc_def),
                ProgramItem::Binding(binding) => self.check_binding(binding),
                ProgramItem::Composite(_) => {
                    // Composite type validation is deferred per D-02.
                }
                ProgramItem::Import(_) => {
                    // Imports are fully resolved by name resolution.
                }
                ProgramItem::Startup(block) => {
                    self.check_block(block);
                }
            }
        }
        std::mem::take(&mut self.errors)
    }
}

// ── Type resolution (D-01) ───────────────────────────────────────────

impl<'a, 'bump> TypeChecker<'a, 'bump> {
    /// Convert an AST `Type` node (a named reference) into a `TypeKind`.
    ///
    /// Looks up the type name in the resolution results. Builtin names
    /// (`Int`, `Float`, `Bool`, `String`, `Unit`) map directly to their
    /// `TypeKind` variants. Unknown names produce an `UnknownTypeName` error.
    fn resolve_type(&mut self, ty: &Type<'bump, SimpleSpan>) -> Result<TypeKind, ()> {
        // For now, types are just paths with a single segment.
        // We look up the first segment in the name resolution.
        let name = ty.path.segments[0].name;
        let resolved = self.resolutions.get(&ty.path.segments[0].id);

        match resolved {
            Some(ResolvedDef::Builtin) => {
                let name_str = interner::resolve(name);
                match name_str {
                    "Int" => Ok(TypeKind::Int),
                    "Float" => Ok(TypeKind::Float),
                    "Bool" => Ok(TypeKind::Bool),
                    "String" => Ok(TypeKind::String),
                    "Unit" => Ok(TypeKind::Unit),
                    _ => {
                        self.errors.push(TypeError {
                            kind: TypeErrorKind::UnknownTypeName { name },
                            span: ty.path.span,
                        });
                        Err(())
                    }
                }
            }
            Some(_other) => {
                // Composite type names are resolved but not yet validated as
                // type system citizens. Treat as Unit for now.
                Ok(TypeKind::Unit)
            }
            None => {
                self.errors.push(TypeError {
                    kind: TypeErrorKind::UnknownTypeName { name },
                    span: ty.path.span,
                });
                Err(())
            }
        }
    }

    /// Find a proc definition by its defining `NodeId`.
    fn find_proc(&self, id: &NodeId) -> Option<&'bump ProcDef<'bump, SimpleSpan>> {
        // Search through all modules for a proc with this NodeId.
        for module in self.modules.values() {
            for item in module.program.items.iter() {
