//! Compiler error types — CompileError, LowerError, PipelineError, and their Display impls.
use crate::shared::span::Span as SimpleSpan;

use lasso::Spur;

use crate::parser::ast::{BinaryOp, UnaryOp};
use crate::core::id::Id;
use crate::semantic::ir::ty::{BindDef, CompDef, DeviceMethod, ProcDef, Ty};

// ── LowerError ──────────────────────────────────────────

/// An error produced during HIR→EXRAIL lowering.
#[derive(Debug, Clone)]
pub struct LowerError {
    pub kind: LowerErrorKind,
    pub span: SimpleSpan,
    pub notes: Vec<String>,
}

impl LowerError {
    pub fn new(kind: LowerErrorKind, span: SimpleSpan) -> Self {
        Self { kind, span, notes: Vec::new() }
    }

    pub fn with_note(mut self, note: impl Into<String>) -> Self {
        self.notes.push(note.into());
        self
    }
}

impl std::fmt::Display for LowerError {
    /// Just `self.kind` — `self.notes` are rendered as their own separate
    /// lines by `diagnostics::render_diagnostics` (via `Diagnostic.notes`,
    /// carried through unchanged by `From<LowerError>`), not folded into
    /// this message text.
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}", self.kind)
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum LowerErrorKind {
    /// Device init body didn't fold to a constant value.
    UnloweredDevice,
    /// IntrinsicCall device reference couldn't be resolved.
    UnresolvedDevice,
    /// Expression can't be represented in EXRAIL.
    UnlowerableExpression,
    /// Sequence ID space exhausted (past 32767).
    SequenceIdOverflow,
    /// A required field extraction failed (range, type, etc.).
    FieldError,
    /// Construct not yet supported by the lowering pass.
    NotYetSupported,
    /// Hardware allocation failure.
    AllocationFailed {
        message: String,
    },
    /// A device field expecting a VPIN was never allocated one.
    UnallocatedPin,
}

impl std::fmt::Display for LowerErrorKind {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            LowerErrorKind::UnloweredDevice => write!(f, "device value could not be lowered to a constant"),
            LowerErrorKind::UnresolvedDevice => write!(f, "unresolved device reference"),
            LowerErrorKind::UnlowerableExpression => write!(f, "expression cannot be represented in EXRAIL"),
            LowerErrorKind::SequenceIdOverflow => write!(f, "sequence ID overflow (maximum 32767)"),
            LowerErrorKind::FieldError => write!(f, "field extraction error"),
            LowerErrorKind::NotYetSupported => write!(f, "construct not yet supported"),
            LowerErrorKind::AllocationFailed { message } => write!(f, "allocation failed: {message}"),
            LowerErrorKind::UnallocatedPin => write!(f, "device pin was never assigned a VPIN — check hardware configuration"),
        }
    }
}

/// A type error produced during type checking.
///
/// Contains all information needed for diagnostic rendering:
/// - `kind`: the specific error variant with all relevant types/names
/// - `span`: the primary source location for the error marker
/// - `notes`: additional information (suggestions, warnings, etc.)
#[derive(Debug, Clone)]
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

#[derive(Debug, Clone)]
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
    /// A device condition method's result (`Ty::Condition`, e.g.
    /// `.is_red()`, `.is_active()`) was used somewhere other than directly
    /// as an `if` condition.
    ConditionOutsideIf,
    /// An event handler's trigger (`on <condition> { ... }`) was not one
    /// of the six condition-returning device methods.
    EventTriggerNotCondition {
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
    /// A type that cannot be constructed with `new`.
    TypeNotConstructable {
        ty: Ty,
    },
}

impl std::fmt::Display for CompileErrorKind {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            CompileErrorKind::TypeMismatch { expected, found } => {
                write!(f, "expected type `{expected:?}`, found `{found:?}`")
            }
            CompileErrorKind::BinaryOpType { op, lhs, rhs } => {
                write!(f, "binary operator `{op:?}` cannot be applied to types `{lhs:?}` and `{rhs:?}`")
            }
            CompileErrorKind::UnaryOpType { op, found } => {
                write!(f, "unary operator `{op:?}` cannot be applied to type `{found:?}`")
            }
            CompileErrorKind::IfCondNotBool { found } => {
                write!(f, "if condition must be `Bool` or `Condition`, found `{found:?}`")
            }
            CompileErrorKind::ConditionOutsideIf => {
                write!(f, "a device condition (e.g. `.is_red()`, `.is_active()`) can only be used directly as an `if` condition")
            }
            CompileErrorKind::EventTriggerNotCondition { found } => {
                write!(
                    f,
                    "event handler trigger must be one of `signal.is_red()`, `signal.is_green()`, \
                     `signal.is_amber()`, `turnout.is_closed()`, `turnout.is_thrown()`, or \
                     `sensor.is_active()` — found `{found:?}`"
                )
            }
            CompileErrorKind::IfBranchMismatch { then_ty, else_ty } => {
                write!(f, "if branches have incompatible types: `{then_ty:?}` and `{else_ty:?}`")
            }
            CompileErrorKind::CallArgCount { proc_name, expected, found } => {
                write!(f, "procedure `{proc_name}` expects {expected} arguments, got {found}")
            }
            CompileErrorKind::CallArgType { index, expected, found } => {
                write!(f, "argument {index} of procedure expects `{expected:?}`, found `{found:?}`")
            }
            CompileErrorKind::NotCallable { found } => {
                write!(f, "type `{found:?}` is not callable")
            }
            CompileErrorKind::UnknownTypeName { path } => {
                write!(f, "unknown type name `{path}`")
            }
            CompileErrorKind::UnresolvedName { path } => {
                write!(f, "unresolved name `{path}`")
            }
            CompileErrorKind::FieldAccessOnNonComposite { found, field_name } => {
                write!(f, "cannot access field `{field_name}` on non-composite type `{found:?}`")
            }
            CompileErrorKind::FieldNotFound { field_name } => {
                write!(f, "field `{field_name}` not found")
            }
            CompileErrorKind::InitArgCount { expected, found } => {
                write!(f, "composite constructor expects {expected} arguments, got {found}")
            }
            CompileErrorKind::InitArgType { index, expected, found } => {
                write!(f, "constructor argument {index} expects `{expected:?}`, found `{found:?}`")
            }
            CompileErrorKind::MethodNotFound { receiver_ty, method, .. } => {
                write!(f, "method `{method}` not found on type `{receiver_ty:?}`")
            }
            CompileErrorKind::BindingTypeAnnotationMismatch { annotated, inferred } => {
                write!(f, "binding type annotation says `{annotated:?}`, but inferred type is `{inferred:?}`")
            }
            CompileErrorKind::ReturnTypeMismatch { proc_name, annotated, inferred } => {
                write!(f, "procedure `{proc_name}` return type is `{annotated:?}`, but inferred type is `{inferred:?}`")
            }
            CompileErrorKind::DuplicateFieldName { field_name } => {
                write!(f, "duplicate field name `{field_name}` in constructor")
            }
            CompileErrorKind::TypeNotConstructable { ty } => {
                write!(f, "type `{ty:?}` cannot be constructed with `new`")
            }
        }
    }
}

impl std::fmt::Display for CompileError {
    /// Just `self.kind` — see the analogous note on `Display for LowerError`.
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}", self.kind)
    }
}

/// A resolved path — either a bare name or a multi-segment path.
#[derive(Debug, Clone)]
pub struct SpurPath(pub Vec<Spur>);

impl From<Spur> for SpurPath {
    fn from(name: Spur) -> Self {
        Self(vec![name])
    }
}

impl<'a> From<&'a crate::parser::ast::Ident> for SpurPath {
    fn from(ident: &'a crate::parser::ast::Ident) -> Self {
        Self(vec![ident.name])
    }
}

impl<'a> From<&'a crate::parser::ast::PathIdent<'a>> for SpurPath {
    fn from(path: &'a crate::parser::ast::PathIdent<'a>) -> Self {
        Self(path.segments.iter().map(|s| s.name).collect())
    }
}

impl std::fmt::Display for SpurPath {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        for (i, spur) in self.0.iter().enumerate() {
            if i > 0 {
                write!(f, "::")?;
            }
            write!(f, "{}", crate::shared::interner::resolve(*spur))?;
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
