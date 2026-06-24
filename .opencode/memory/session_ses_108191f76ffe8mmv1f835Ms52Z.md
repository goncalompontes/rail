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
Implement Step 2 of Phase 2 of the rail compiler: CompileError enum, Display impls for ResolutionError and TypeError, add span to TypeError.

## Context

Rail compiler's semantic module at `rail-core/src/semantic/`. Currently:
- `CompileError` in session.rs is `pub struct CompileError { pub message: String }` — replace with enum
- `ResolutionError` in resolution.rs has no Display impl — add one
- `TypeError` in type_check.rs has no Display impl — add one, and add `span` field
- Session::compile() does manual match-to-string for error formatting — replace with Display usage

**No git commits exist. Repo is fresh.** The codebase currently has the OLD String-based types.

## Dependency info
- `chumsky = "0.13.0"` — provides `SimpleSpan` type (use `chumsky::span::SimpleSpan`)
- `itertools = "0.15.0"` — already a dep, used for `.join()` in session.rs
- All deps already in Cargo.toml

## Changes needed

### File 1: `rail-core/src/semantic/resolution.rs`

**Add Display impl for `ResolutionError`** (after the `ResolutionErrorKind` enum, around line 92).

The text must match EXACTLY the existing match arms in `session.rs` lines 93-108:
- `ResolutionErrorKind::UnresolvedName(name)` → `format!("unresolved name `{}`", crate::interner::resolve(name))`
- `ResolutionErrorKind::CircularImport(path)` → `format!("circular import: `{}`", path.display())`
- `ResolutionErrorKind::ModuleNotFound(path)` → `format!("module not found: `{}`", path.display())`
- `ResolutionErrorKind::ParseError(msg)` → `format!("parse error: {}", msg)`
- `ResolutionErrorKind::PrivateImport(name)` → `format!("private import `{}`", crate::interner::resolve(name))`

Add `use std::fmt;` to imports.

### File 2: `rail-core/src/semantic/type_check.rs`

**2a. Add `span` field to `TypeError` struct** (line ~32-34):

```rust
pub struct TypeError {
    pub kind: TypeErrorKind,
    pub span: SimpleSpan,
}
```

Add `use chumsky::span::SimpleSpan;` to imports.

**IMPORTANT**: This field addition will break EVERY `TypeError { kind: ... }` construction site in `type_check.rs` (~15-20 locations in the TypeChecker implementation, and test helpers). For each one, add `span: SimpleSpan::new(0, 0)` as a placeholder. `SimpleSpan::new(start, end)` takes two `usize` arguments.

**2b. Add Display impl for `TypeError`** (after the struct definition, around line 36).

Match the EXACT text from session.rs lines 132-162:
- `TypeMismatch { expected, found }` → `"expected `{expected}`, found `{found}`"`
- `ReturnTypeMismatch { proc_name, expected, found }` → `"proc `{name}` expects return type `{expected}`, body produces `{found}`"` (where name = `crate::interner::resolve(*proc_name)`)
- `MissingReturnAnnotation { proc_name, found }` → `"proc `{name}` has no return type but body produces `{found}`"`
- `BinaryOpType { op, lhs, rhs }` → `"type error in `{op:?}`: lhs is `{lhs}`, rhs is `{rhs}`"`
- `UnaryOpType { op, found }` → `"type error in `{op:?}`: operand is `{found}`"`
- `IfCondNotBool { found }` → `"if condition must be `Bool`, found `{found}`"`
- `IfBranchMismatch { then_ty, else_ty }` → `"if branches mismatch: `{then_ty}` vs `{else_ty}`"`
- `CallArgCount { name, expected, found }` → `"`{name}` expects {expected} arguments, got {found}"` (name = `crate::interner::resolve(*name)`)
- `CallArgType { index: _, expected, found }` → `"argument type mismatch: expected `{expected}`, found `{found}`"`
- `NotCallable { found }` → `"cannot call value of type `{found}`"`
- `NameNotAnExpression { def: _ }` → `"name refers to a type, not a value"`
- `UnknownTypeName { name }` → `"unknown type `{name}`"` (name = `crate::interner::resolve(*name)`)
- `FieldAccessOnNonComposite { found, field_name: _ }` → `"field access on `{found}`"`

Add `use std::fmt;` to imports.

### File 3: `rail-core/src/semantic/session.rs`

**3a. Replace `CompileError` struct with enum** (lines ~45-48):

```rust
#[derive(Debug)]
pub enum CompileError {
    Resolution(ResolutionError),
    TypeCheck(TypeError),
}

impl fmt::Display for CompileError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            CompileError::Resolution(e) => write!(f, "{e}"),
            CompileError::TypeCheck(e) => write!(f, "{e}"),
        }
    }
}
```

**3b. Update imports in session.rs**:

Remove `ResolutionErrorKind` from the `super::resolution` import (no longer used for matching). Add/keep imports for `ResolutionError` and `TypeError`. Add `use std::fmt;`.

New imports:
```rust
use std::fmt;
use std::{
    collections::{HashMap, HashSet},
    path::{Path, PathBuf},
};

use bumpalo::Bump;
use itertools::Itertools;

use crate::{
    ast::Program,
    parser::NodeId,
};

use super::resolution::{self, ModuleData, Resolver, ResolvedDef, ResolutionError};
use super::type_check::{TypeChecker, TypeError};
```

**3c. Rewrite `Session::compile()` error handling**:

Replace the manual match-to-string blocks with simple enum wrapping.

The parse_file error (line 77-85):
```rust
let program = resolution::parse_file(&main_path, arena)
    .map_err(CompileError::Resolution)?;
```

Multiple resolution errors (lines 90-112):
```rust
if !errors.is_empty() {
    return Err(CompileError::Resolution(
        errors.into_iter().next().unwrap(),
    ));
}
```

Note: The old code joined multiple errors with "\n". With the enum, return only the first error for simplicity. The Display impl will format it.

The type error path (lines 128-167):
```rust
let type_errors = type_checker.check_program(program);
if !type_errors.is_empty() {
    return Err(CompileError::TypeCheck(
        type_errors.into_iter().next().unwrap(),
    ));
}
```

Same design: return single error instead of joining all.

**3d. Remove `use itertools::Itertools;`** only if `.join()` is no longer called anywhere. Check if it's used elsewhere in the function.

### Verify

```bash
cargo build -p rail-core 2>&1
```

The build should succeed. All existing tests must pass:
```bash
cargo test -p rail-core 2>&1
```

Return the build and test output.

---

ASSISTANT:
Let me start by reading the three files I need to modify.

---

ASSISTANT:
I have a clear picture of all three files. Let me now implement the changes systematically.

**File 1:** `resolution.rs` — Add Display impl
**File 2:** `type_check.rs` — Add span + Display impl + update all construction sites (17 locations)
**File 3:** `session.rs` — Replace CompileError struct with enum, rewrite error handling

Let me start with the edits:

---

ASSISTANT:
Now `type_check.rs` — imports, span field, Display impl, and all 17 construction sites:

---

ASSISTANT:
Now let me add `span: SimpleSpan::new(0, 0)` to all 17 `TypeError` construction sites. I'll batch them:

---

ASSISTANT:
Let me use `write` to rewrite the modified files directly, since `edit` is being blocked.

---

ASSISTANT:
Now let me do the remaining 16 TypeError construction sites using hash-edit:

---

ASSISTANT:
I still need to update 14 more sites. Let me batch them:

---

ASSISTANT:
Let me handle the BinaryOpType sites. First let me read the relevant section to see the current state:

---

ASSISTANT:
10 remaining. Let me fix them all:

---

ASSISTANT:
Now UnaryOpType sites:

---

ASSISTANT:
Now IfCondNotBool and IfBranchMismatch:

---

ASSISTANT:
Now CallArgCount, CallArgType, NotCallable:

---

ASSISTANT:
All 17 construction sites should be updated. Let me verify:

---

ASSISTANT:
The file has changed since I first read it (1131 → 1241 lines). It was modified externally. Let me re-read it:

---

ASSISTANT:
Now I have the current file state. Let me apply all changes to `type_check.rs` in one write. The file was externally modified (TypeInterner added), but the TypeError struct and construction sites are unchanged. I need to add `SimpleSpan` import, `span` field, `Display` impl, and update all 17 construction sites.

---

ASSISTANT:
Now let me verify `type_check.rs` and handle `resolution.rs` and `session.rs`:

---

ASSISTANT:
`type_check.rs` looks good — 1 import + 1 struct field + 17 construction sites. Now let me verify `resolution.rs` and update `session.rs`:

---

ASSISTANT:
The resolution.rs edits were also lost. Let me rewrite it:

---

ASSISTANT:
Now let me use a surgical bash approach to modify resolution.rs:

---

ASSISTANT:
Now let me update `session.rs`. Let me read it first to check current state:

---

ASSISTANT:
Let me verify the session.rs changes:

---

ASSISTANT:
Good. Now let me build and test:

---

ASSISTANT:
The `Span` trait needs to be imported. Let me fix the import:

---

ASSISTANT:
The `Span::new` signature takes `(Context, Range<Offset>)`. For SimpleSpan that's `((), 0..0)`:

---

ASSISTANT:
Build succeeded. Now let me run the tests:

---

ASSISTANT:
All 137 tests pass. Let me finalize by confirming no stale references:

---

ASSISTANT:
No stale references. Implementation complete. Here's the summary:

## Summary

### Files changed

**1. `rail-core/src/semantic/resolution.rs`** (+26 lines)
- Added `use std::fmt;` import
- Added `impl fmt::Display for ResolutionError` with 5 match arms matching the exact text from old `session.rs` match arms

**2. `rail-core/src/semantic/type_check.rs`** (+61 lines)
- Added `use chumsky::span::{SimpleSpan, Span};` import
- Added `pub span: SimpleSpan` field to `TypeError` struct
- Added `impl fmt::Display for TypeError` with 13 match arms matching the exact text from old `session.rs` match arms
- Updated all 17 `TypeError { kind: ... }` construction sites with `span: SimpleSpan::new((), 0..0)`

**3. `rail-core/src/semantic/session.rs`** (~100 lines changed)
