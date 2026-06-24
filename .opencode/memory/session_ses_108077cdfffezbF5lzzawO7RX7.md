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
Implement Step 5 of Phase 2: Add ariadne diagnostic support to TypeError.

## Context

Rail compiler at `rail-core/src/semantic/type_check.rs`. The TypeError struct now looks like:

```rust
pub struct TypeError<'tcx> {
    pub kind: TypeErrorKind<'tcx>,
    pub span: SimpleSpan,
}
```

The SimpleSpan is from chumsky (`chumsky::span::SimpleSpan`). It has `start` and `end` fields representing byte offsets in the source.

`ariadne` is a diagnostic crate for rich error reporting. It is likely already in Cargo.toml — check if it is. If not, add it.

## What to implement

Add a method to TypeError that produces an ariadne Report:

```rust
impl TypeError<'_> {
    pub fn to_report(&self) -> ariadne::Report<'static> {
        // ...
    }
}
```

### Implementation details

1. **Convert SimpleSpan to ariadne SourceSpan**:
   - `SimpleSpan` has `.start` and `.end` properties
   - ariadne `SourceSpan` is `(offset: usize, length: usize)` 
   - Helper: `fn to_ariadne_span(span: SimpleSpan) -> (usize, SourceSpan)`

2. **Report construction**:
   - Use `ariadne::Report::build(ReportKind::Error, (), span.0)` to start
   - Add labels with `.with_label(Label::new(span).with_message(msg))`
   - Set help messages where appropriate
   - Finish with `.finish()`

3. **One match arm per TypeErrorKind variant**, producing appropriate error messages:

   - `TypeMismatch { expected, found }` → label "expected `{expected}`, found `{found}`"
   - `ReturnTypeMismatch { proc_name, expected, found }` → label with message showing proc name and type mismatch
   - `MissingReturnAnnotation { proc_name, found }` → note/label about missing return type
   - `BinaryOpType { op, lhs, rhs }` → label showing op and type mismatch
   - `UnaryOpType { op, found }` → label showing op and type
   - `IfCondNotBool { found }` → label "if condition must be Bool"
   - `IfBranchMismatch { then_ty, else_ty }` → label with branch types
   - `CallArgCount { name, expected, found }` → label about arg count mismatch
   - `CallArgType { index, expected, found }` → label about specific arg type
   - `NotCallable { found }` → label about non-callable type
   - `NameNotAnExpression { def: _ }` → label about name not being an expression
   - `UnknownTypeName { name }` → label "unknown type"
   - `FieldAccessOnNonComposite { found, field_name }` → label about field access on non-composite

4. **Check Cargo.toml**: `ariadne` must be a dependency of rail-core. If not already present, add it as:
   ```toml
   ariadne = "0.5"
   ```

### Example pattern

```rust
pub fn to_report(&self) -> ariadne::Report<'static> {
    let (offset, span) = to_ariadne_span(self.span);
    
    let report = match &self.kind {
        TypeErrorKind::TypeMismatch { expected, found } => {
            ariadne::Report::build(ariadne::ReportKind::Error, (), offset)
                .with_message("type mismatch")
                .with_label(ariadne::Label::new(span)
                    .with_message(format!("expected `{expected}`, found `{found}`")))
                .finish()
        }
        // ... other variants
    };
    
    report
}

fn to_ariadne_span(span: SimpleSpan) -> (usize, ariadne::Span) {
    let offset = span.start;
    let length = span.end - span.start;
    (offset, (offset, length).into())
}
```

### Verify

```bash
cargo build -p rail-core 2>&1
```

Add ariadne to Cargo.toml if needed. Return build output.

Important: Do NOT modify any existing logic in TypeChecker, TypeErrorKind, or inference methods. This is purely additive — just add the `to_report()` method.

---

ASSISTANT:
Good — `ariadne 0.6.0` is already a dependency. Now let me read the TypeError struct and TypeErrorKind enum, plus the imports section:

---

ASSISTANT:
Now I have a full understanding. Let me also check the imports section more carefully to know where to add ariadne imports:

---

ASSISTANT:
Now I have all the information I need. Let me implement:

1. Add ariadne import
2. Add `to_ariadne_span` helper
3. Add `to_report()` method to `TypeError`

---

ASSISTANT:
Now let me implement the changes:

---

ASSISTANT:
Now let me verify the file and build:

---

ASSISTANT:
Now let me build to verify:

---

ASSISTANT:
Two issues to fix:
1. `SourceSpan` is not exported from ariadne 0.6.0 crate root (it's `(usize, usize)` implicitly)
2. `Report::build(kind, span)` takes 2 args where span is `(Id, Range<usize>)`, not 3 args

Let me look at the ariadne API to understand the correct signature:

---

ASSISTANT:
Now I understand. The ariadne 0.6 API uses:
- `Report::build(kind, span)` where span is `(Id, Range<usize>)` for `Span` trait
- `Label::new(span)` where span is `(usize, usize)` = `(offset, length)` for `SourceSpan`

Let me fix both issues:

---

ASSISTANT:
Now let me fix the `to_ariadne_span` helper and all the `Report::build` calls. Let me replace the entire ariadne section:

---

ASSISTANT:
Now I understand. ariadne 0.6 uses `Span` trait consistently - `Label::new(span: S)` where `S: Span`, same as `Report::build`. Using plain `Range<usize>` (which implements `Span`) is simplest.

Let me rewrite the entire ariadne section properly:

---

ASSISTANT:
Now let me verify and build:

---

ASSISTANT:
The code looks correct. Let me verify imports and build:

---

ASSISTANT:
`Range<usize>` doesn't implement `Copy`. Need to clone. Let me fix all occurrences:

---

ASSISTANT:
Need to clone before the move into `Report::build`, not after. Let me fix the other way:

---

ASSISTANT:
Build succeeded. Let me also run tests to confirm nothing broke:

---

ASSISTANT:
All 137 tests pass, 6 ignored (pre-existing). Let me mark step complete:

---

ASSISTANT:
## Summary

**Files changed:**

- `rail-core/src/semantic/type_check.rs` — Added ariadne diagnostic support to `TypeError`

**What was added:**

1. **Import**: `use ariadne::{Label, Report, ReportKind};` in the imports section
2. **Helper function `to_range()`**: Converts `SimpleSpan` (`start`, `end` byte offsets) to `std::ops::Range<usize>` (the ariadne `Span` trait is implemented for `Range<usize>`)
3. **Method `TypeError::to_report()`**: Produces an `ariadne::Report<'static>` with a match arm for each `TypeErrorKind` variant:
   - `TypeMismatch` — label: "expected `{expected}`, found `{found}`"
   - `ReturnTypeMismatch` — label with proc name and type mismatch
   - `MissingReturnAnnotation` — label + help to add annotation
   - `BinaryOpType` — label with operator and operand types
   - `UnaryOpType` — label with operator and operand type
   - `IfCondNotBool` — label: "if condition must be `Bool`"
   - `IfBranchMismatch` — label with branch types
   - `CallArgCount` — label with expected/got counts
   - `CallArgType` — label with expected/found types
   - `NotCallable` — label with non-callable type
   - `NameNotAnExpression` — label about type-in-expression-position
   - `UnknownTypeName` — label with unknown type name
   - `FieldAccessOnNonComposite` — label with field name and type

**Verification:**
- `cargo build -p rail-core` — compiles cleanly (1 pre-existing `dead_code` warning for `check_expr`)
- `cargo test -p rail-core` — 137 passed, 0 failed, 6 ignored (pre-existing)

**No existing logic was modified.** This is purely additive. `ariadne = "0.6.0"` was already in `Cargo.toml`.
</conversation_update>
