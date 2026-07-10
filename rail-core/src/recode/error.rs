use chumsky::span::SimpleSpan;

use lasso::Spur;

use crate::ast::{BinaryOp, UnaryOp};
use crate::recode::id_vec::Id;
use crate::recode::ty::{BindDef, CompDef, DeviceMethod, ProcDef, Ty};

/// A type error produced during type checking.
///
/// Contains all information needed for diagnostic rendering:
/// - `kind`: the specific error variant with all relevant types/names
/// - `span`: the primary source location for the error marker
/// - `notes`: additional information (suggestions, warnings, etc.)
#[derive(Debug)]
pub struct CompileError {
    pub kind: CompileErrorKind,
    pub span: SimpleSpan,
    pub notes: Vec<String>,
}

impl CompileError {
    pub fn new(kind: CompileErrorKind, span: SimpleSpan) -> Self {
        Self { kind, span, notes: Vec::new() }
    }

    pub fn with_note(mut self, note: impl Into<String>) -> Self {
        self.notes.push(note.into());
        self
    }
}

#[derive(Debug)]
pub enum CompileErrorKind {
    /// Expected one type but found another.
    TypeMismatch {
        expected: Ty,
        found: Ty,
    },
    /// Operand types are incompatible for a binary operator.
    BinaryOpType {
        op: BinaryOp,
        lhs: Ty,
        rhs: Ty,
    },
    /// Operand type is invalid for a unary operator.
    UnaryOpType {
        op: UnaryOp,
        found: Ty,
    },
    /// The condition of an `if` expression is not `Bool`.
    IfCondNotBool {
        found: Ty,
    },
    /// The branches of an `if` expression have incompatible types.
    IfBranchMismatch {
        then_ty: Ty,
        else_ty: Ty,
    },
    /// Wrong number of arguments in a procedure call.
    CallArgCount {
        proc_name: SpurPath,
        expected: usize,
        found: usize,
    },
    /// A specific argument has the wrong type in a call.
    CallArgType {
        index: usize,
        expected: Ty,
        found: Ty,
    },
    /// Attempted to call something that is not callable.
    NotCallable {
        found: Ty,
    },
    /// A type name in a type annotation could not be resolved.
    /// The resolver handles expression paths, but type annotation
    /// paths are resolved at type-check time through the namespace.
    UnknownTypeName {
        path: SpurPath,
    },
    /// A name in a named-field initializer could not be resolved.
    UnresolvedName {
        path: SpurPath,
    },
    /// Field access on a non-composite type.
    FieldAccessOnNonComposite {
        found: Ty,
        field_name: SpurPath,
    },
    /// The field does not exist on the given composite type.
    FieldNotFound {
        field_name: SpurPath,
    },
    /// Wrong number of arguments to a composite constructor.
    InitArgCount {
        expected: usize,
        found: usize,
    },
    /// Argument type mismatch in a composite constructor.
    InitArgType {
        index: usize,
        expected: Ty,
        found: Ty,
    },
    /// Method not found on the given type.
    MethodNotFound {
        receiver_ty: Ty,
        method: SpurPath,
        method_span: SimpleSpan,
    },
    /// Binding type annotation does not match the inferred value type.
    BindingTypeAnnotationMismatch {
        annotated: Ty,
        inferred: Ty,
    },
    /// Return type annotation does not match the inferred return type.
    ReturnTypeMismatch {
        proc_name: SpurPath,
        annotated: Ty,
        inferred: Ty,
    },
    /// Duplicate field name in a named-field constructor.
    DuplicateFieldName {
        field_name: SpurPath,
    },
}

/// A resolved path — either a bare name or a multi-segment path.
#[derive(Debug, Clone)]
pub struct SpurPath(pub Vec<Spur>);

impl From<Spur> for SpurPath {
    fn from(name: Spur) -> Self {
        Self(vec![name])
    }
}

impl<'a> From<&'a crate::ast::Ident> for SpurPath {
    fn from(ident: &'a crate::ast::Ident) -> Self {
        Self(vec![ident.name])
    }
}

impl<'a> From<&'a crate::ast::PathIdent<'a>> for SpurPath {
    fn from(path: &'a crate::ast::PathIdent<'a>) -> Self {
        Self(path.segments.iter().map(|s| s.name).collect())
    }
}

impl std::fmt::Display for SpurPath {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        for (i, spur) in self.0.iter().enumerate() {
            if i > 0 {
                write!(f, "::")?;
            }
            write!(f, "{}", crate::interner::resolve(*spur))?;
        }
        Ok(())
    }
}

// ── ResolvedKind ──────────────────────────────────────

/// What a path/method/field expression resolved to during type checking.
/// The HirBuilder reads this instead of redoing lookups.
#[derive(Debug, Clone, Copy)]
pub enum ResolvedKind {
    ProcRef(Id<ProcDef>),
    BindRef(Id<BindDef>),
    FieldAccess(Id<CompDef>, usize),
    MethodCall(Id<ProcDef>),
    DeviceMethodCall(DeviceMethod),
}

impl ResolvedKind {
    pub fn as_proc_ref(self) -> Id<ProcDef> {
        match self { ResolvedKind::ProcRef(id) => id, _ => panic!("expected ProcRef, got {self:?}") }
    }
    pub fn as_bind_ref(self) -> Id<BindDef> {
        match self { ResolvedKind::BindRef(id) => id, _ => panic!("expected BindRef, got {self:?}") }
    }
    pub fn as_field_access(self) -> (Id<CompDef>, usize) {
        match self { ResolvedKind::FieldAccess(id, idx) => (id, idx), _ => panic!("expected FieldAccess, got {self:?}") }
    }
    pub fn as_method_call(self) -> Id<ProcDef> {
        match self { ResolvedKind::MethodCall(id) => id, _ => panic!("expected MethodCall, got {self:?}") }
    }
    pub fn as_device_method(self) -> DeviceMethod {
        match self { ResolvedKind::DeviceMethodCall(m) => m, _ => panic!("expected DeviceMethodCall, got {self:?}") }
    }
}
