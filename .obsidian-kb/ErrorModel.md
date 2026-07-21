# Error Model

Rail uses a stage-specific error model. Each pipeline stage produces its own error type, and later stages assume earlier ones succeeded.

```mermaid
classDiagram
    class PipelineError {
        Diagnostics(Vec~Diagnostic~)
        CompileErrors(Vec~CompileError~)
        LowerErrors(Vec~LowerError~)
    }

    class Diagnostic {
        span: Range~usize~
        message: String
        notes: Vec~String~
    }

    class CompileError {
        kind: CompileErrorKind
        span: SimpleSpan
        notes: Vec~String~
    }

    class CompileErrorKind {
        TypeMismatch (never constructed)
        BinaryOpType
        UnaryOpType
        IfCondNotBool
        IfBranchMismatch
        CallArgCount
        CallArgType
        NotCallable
        UnknownTypeName
        UnresolvedName
        FieldAccessOnNonComposite
        FieldNotFound
        InitArgCount
        InitArgType
        MethodNotFound
        BindingTypeAnnotationMismatch (never constructed)
        ReturnTypeMismatch
        DuplicateFieldName
        TypeNotConstructable
    }

    class LowerError {
        kind: LowerErrorKind
        span: SimpleSpan
        notes: Vec~String~
    }

    class LowerErrorKind {
        UnloweredDevice
        UnresolvedDevice
        UnlowerableExpression
        SequenceIdOverflow
        FieldError
        NotYetSupported
        AllocationFailed
        UnallocatedPin
    }

    class ResolvedKind {
        ProcRef(Id~ProcDef~)
        BindRef(Id~BindDef~)
        FieldAccess(Id~CompDef~, usize)
        MethodCall(Id~ProcDef~)
        DeviceMethodCall(DeviceMethod)
    }

    PipelineError --> Diagnostic
    PipelineError --> CompileError
    PipelineError --> LowerError
    CompileError --> CompileErrorKind
    LowerError --> LowerErrorKind
```

## PipelineError

```rust
pub enum PipelineError {
    Diagnostics(Vec<Diagnostic>),      // From parsing + name resolution
    CompileErrors(Vec<CompileError>),  // From type checking
    LowerErrors(Vec<LowerError>),      // From EXRAIL lowering
}
```

## Diagnostic

**File:** `loco-core/src/shared/diagnostic.rs`

Used during parsing and [[Semantic/NameResolution|Env::build()]]:

```rust
pub struct Diagnostic {
    pub span: Range<usize>,
    pub message: String,
    pub notes: Vec<String>,
}
```

Rendered via `ariadne` crate for colored terminal output with source snippets. Converts from `CompileError`, `LowerError`, and `LexError` via `From` trait.

**Note:** The lexer's primary path (`lex()` / `token_stream()`) does **not** call the error-checked variant `lex_with_errors()`. Stray invalid characters surface as downstream parse errors, not dedicated lex diagnostics, unless a caller explicitly opts into `lex_with_errors`. See [[KnownIssues]].

## CompileError

**File:** `loco-core/src/error.rs`

```rust
pub struct CompileError {
    pub kind: CompileErrorKind,
    pub span: SimpleSpan,
    pub notes: Vec<String>,
}

pub enum CompileErrorKind {
    TypeMismatch,                   // Expected type X, got Y
    BinaryOpType,                   // Binary op on non-numeric types
    UnaryOpType,                    // Unary op on wrong type
    IfCondNotBool,                  // If condition not boolean
    IfBranchMismatch,               // If branches have different types
    CallArgCount,                   // Wrong number of arguments
    CallArgType,                    // Argument type mismatch
    NotCallable,                    // Called expression is not a function
    UnknownTypeName,                // Type name not found
    UnresolvedName,                 // Name not found in scope
    FieldAccessOnNonComposite,      // Field access on non-composite type
    FieldNotFound,                  // Field doesn't exist on type
    InitArgCount,                   // Wrong field count in init expression
    InitArgType,                    // Field type mismatch in init
    MethodNotFound,                 // Method doesn't exist on type
    BindingTypeAnnotationMismatch,  // Binding type doesn't match annotation
    ReturnTypeMismatch,             // Return value type doesn't match proc signature
    DuplicateFieldName,             // Duplicate field in init expression
    TypeNotConstructable,           // Type cannot be used in init expression
}
```

19 error kinds (but `TypeMismatch` and `BindingTypeAnnotationMismatch` are never constructed — see [[KnownIssues]]). Accumulated during [[Semantic/TypeChecker|type checking]].

## LowerError

```rust
pub struct LowerError {
    pub kind: LowerErrorKind,
    pub span: SimpleSpan,
    pub notes: Vec<String>,
}

pub enum LowerErrorKind {
    UnloweredDevice,           // Device type without lowering support
    UnresolvedDevice,          // Device binding not found
    UnlowerableExpression,     // Expression cannot be lowered to EXRAIL
    SequenceIdOverflow,        // Too many sequences (>32767)
    FieldError,                // Field access on device/composite failed
    NotYetSupported,           // Known gap (see GAP_REGISTER.md)
    AllocationFailed,          // Hardware allocation error
    UnallocatedPin,            // Pin not assigned during allocation
}
```

8 error kinds. Produced during [[Codegen/Lowering]].

## ResolvedKind

```rust
pub enum ResolvedKind {
    ProcRef(Id<ProcDef>),
    BindRef(Id<BindDef>),
    FieldAccess(Id<CompDef>, usize),
    MethodCall(Id<ProcDef>),
    DeviceMethodCall(DeviceMethod),
}
```

Stored in [[Semantic/TypeChecker|TcSnapshot.resolved]] to record what each name resolved to.

## SpurPath

```rust
pub struct SpurPath(pub Vec<Spur>);  // Interned path segments for display
```
