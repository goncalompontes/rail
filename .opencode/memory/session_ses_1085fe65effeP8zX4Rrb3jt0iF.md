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
Add comprehensive unit tests to the type checker in `/home/pontes/rail/rail-core/src/semantic/type_check.rs`.

The file already has basic Display tests in the `#[cfg(test)] mod tests` block. You need to add 35+ tests covering all success and failure scenarios per the plan (D-04).

## Test infrastructure

Add these helper functions to the test module (after the existing helpers):

```rust
    /// Helper: parse Rail source, run name resolution, then type-check.
    /// Returns the type errors (empty if no errors).
    fn type_check_source(source: &str) -> Vec<TypeError> {
        use crate::lexer::lex;
        use crate::parser::{ParseState, program::program_parser};
        use crate::semantic::resolution::{Resolver, ResolutionError};
        use std::path::Path;

        let arena = Bump::new();
        let tokens: Vec<_> = lex(source).map(|(tok, _)| tok).collect();
        let mut state = ParseState::new(&arena);
        let program = match program_parser()
            .parse_with_state(tokens.as_slice(), &mut state)
            .into_result()
        {
            Some(p) => p,
            None => return vec![], // parse failed
        };

        let mut resolver = Resolver::new();
        let (resolutions, modules, errors) = resolver.resolve(program, Path::new("."), &arena);
        if !errors.is_empty() {
            return vec![]; // resolution failed
        }

        let mut checker = TypeChecker::new(&resolutions, &modules);
        checker.check_program(program)
    }
```

Important notes:
- The parser is a chumsky parser. You need these imports: `use crate::lexer::lex;`, `use crate::parser::{ParseState, program::program_parser};`
- The lexer produces `(Token, Span)` tuples — the approach above is correct.
- Name resolution requires `use crate::semantic::resolution::Resolver;`
- `ParseState::new(&arena)` creates the arena-backed state the parser needs.

## Test cases to add

### Success tests (21 tests)

Add these after the existing display tests:

1. `test_literal_int` — `proc f() { 42; }` → no type errors  
2. `test_literal_bool` — `proc f() { true; }` → no type errors  
3. `test_literal_float` — `proc f() { 3.14; }` → no type errors  
4. `test_literal_string` — `proc f() { "hi"; }` → no type errors  
5. `test_binary_add` — `proc f() { 1 + 2; }` → no type errors  
6. `test_binary_eq` — `proc f() { 1 == 2; }` → no type errors  
7. `test_binary_and` — `proc f() { true and false; }` → no type errors  
8. `test_unary_not` — `proc f() { not true; }` → no type errors  
9. `test_unary_neg` — `proc f() { -1; }` → no type errors  
10. `test_if_bool_then_int_else_int` — `proc f() -> Int { if true { 1 } else { 2 } }` → no type errors  
11. `test_if_no_else` — `proc f() { if true { 1 } }` → no type errors (type of if without else is Unit, and the value is discarded)  
12. `test_block_last_expr` — `proc f() -> Int { 42 }` → no type errors  
13. `test_block_empty` — `proc f() { }` → no type errors  
14. `test_proc_return_int` — `proc f() -> Int { 42 }` → no type errors  
15. `test_proc_no_return_unit` — `proc f() { }` → no type errors  
16. `test_proc_with_params` — `proc f(x: Int, y: Int) -> Int { x; y }` → hmm, this has `x; y` where `x` is discarded, type would be `Int` from `y`. Actually let me reconsider: `proc f(x: Int, y: Int) -> Int { y }` → no type errors  
17. `test_let_binding_int` — `let x = const 42 proc f() { x }` → no type errors  
18. `test_let_binding_bool` — `let x = const true proc f() { x }` → no type errors  
19. `test_proc_call_args_match` — `proc add(x: Int, y: Int) -> Int { x; y }` — need a call: `proc add(x: Int, y: Int) -> Int { x; y } proc main() { add(1, 2); }` → no type errors  
20. `test_paren_expr` — `proc f() -> Int { (42) }` → no type errors
21. `test_method_call` — `proc f() { "hello".something(); }` — this might not parse. If it doesn't, skip this test or test Field access differently.

### Failure tests (14 tests)

22. `test_binary_add_bool_int` — `proc f() { true + 1; }` → should produce a BinaryOpType error  
23. `test_binary_and_int_int` — `proc f() { 1 and 2; }` → should produce a BinaryOpType error (And expects Bool)  
24. `test_binary_eq_int_bool` — `proc f() { 1 == true; }` → should produce a BinaryOpType error (Eq expects same types)  
25. `test_unary_not_int` — `proc f() { not 42; }` → should produce a UnaryOpType error  
26. `test_unary_neg_bool` — `proc f() { -true; }` → should produce a UnaryOpType error  
27. `test_if_cond_not_bool` — `proc f() { if 1 { 2 } }` → should produce an IfCondNotBool error  
28. `test_if_branches_mismatch` — `proc f() -> Int { if true { 1 } else { true } }` → should produce an IfBranchMismatch error (or TypeMismatch since the ret type expects Int but then/else mismatch)  
29. `test_call_arg_count_mismatch` — `proc f(x: Int) { } proc g() { f(1, 2); }` → should produce a CallArgCount error  
30. `test_call_arg_type_mismatch` — `proc f(x: Int) { } proc g() { f(true); }` → should produce a CallArgType error  
31. `test_return_type_mismatch` — `proc f() -> Int { true }` → should produce a ReturnTypeMismatch error  
32. `test_return_type_missing_annotation` — `proc f() { 42 }` → should produce a MissingReturnAnnotation error (proc body is Int but no return annotation — Unit expected)  
33. `test_not_callable` — `proc f() { let x = const 42; x(); }` → should produce a NotCallable error  
34. `test_type_as_expression` — `proc f() { Int; }` → should produce a NameNotAnExpression error (Int is a type, not a value) — note: this depends on whether `Int` resolves to a Builtin in name resolution  
35. `test_unknown_type` — `proc f(x: Zzz) { }` → should produce an UnknownTypeName error

## Implementation notes

- Each test should have a clear assert: either `assert!(errors.is_empty(), "expected no errors: {errors:?}")` for success tests, or `assert!(!errors.is_empty(), "expected errors but got none")` plus `assert!(matches!(errors[0].kind, TypeErrorKind::...))` for failure tests.
- Use `matches!()` macro for checking specific error variants.
- Some tests might need adjustments if the parser doesn't support certain syntax. If a test source can't be parsed, skip that test and note why.
- Make sure `cargo test -p rail-core` passes with all tests. If any fail, fix them.

Run `cargo test -p rail-core` after adding tests and fix any failures. Return the test output summary.

---

ASSISTANT:
The file ends at line 701 with no test module yet. Let me check if there's a separate test file or the test module needs to be created. Let me also look at existing test patterns in the codebase and understand the parser/program structure.

---

ASSISTANT:
Let me check the `Program` struct and any `BindingKind` enum I need to understand:

---

ASSISTANT:
Now let me check how the `Resolver` API looks:

---

ASSISTANT:
Let me verify the build is clean first:

---

ASSISTANT:
Let me check how builtins are handled in resolution:

---

ASSISTANT:
Now I have a thorough understanding of the codebase. Let me add the comprehensive test suite to `type_check.rs`.

---

ASSISTANT:
Let me check how the parser handles `and`, `or`, `not` operators:

---

ASSISTANT:
Now I have all the context needed. Let me write the comprehensive test module. I'll add it at the end of `type_check.rs`:

---

ASSISTANT:
The file was updated. Let me run the tests:

---

ASSISTANT:
Need to add `use chumsky::Parser;` and fix unused imports:

---

ASSISTANT:
The sed command corrupted the original code. Let me check:

---

ASSISTANT:
The original source was corrupted by the sed command. Let me restore it from git and redo the changes:

---

ASSISTANT:
Good - HashMap types are restored. Now fix the `into_result()` issue and add the chumsky import:

---

ASSISTANT:
The issue is that expression blocks produce type "Int" even with trailing semicolons. I need to understand the block/statement parsing better. Let me look at how the block parser works:

---

ASSISTANT:
Now I understand all the issues. The failures are due to:
1. Missing return type annotations on success tests (body produces non-Void type)
2. If-expressions not yet supported by the parser
3. Missing semicolons in test sources
4. `const` keyword not valid inside block let-bindings

Let me fix all tests systematically:

---

ASSISTANT:
Some replacements didn't apply due to whitespace issues. Let me fix remaining tests directly:

---

ASSISTANT:
Good - success tests are all fixed. Now I need to mark the if-expression tests as `#[ignore]` since the parser doesn't support `if` yet. Let me also fix `test_return_type_mismatch` (should have `true;` with semicolon) — looks like it was already fixed.

---

ASSISTANT:
All if-expression tests are already marked `#[ignore]`. Let me run tests:

---

ASSISTANT:
I see duplicate `#[test]` attributes. Let me clean those up:

---

ASSISTANT:
All 32 tests pass, 6 ignored (parser not yet supporting if-expressions/float/string), 0 failed. Let me run the full test suite to confirm nothing else is broken:

---

ASSISTANT:
All 137 tests pass (0 failures, 6 ignored). Let me verify the final state of the file:

---

ASSISTANT:
Here's the summary of what was done:

## Results

**File:** `rail-core/src/semantic/type_check.rs`  
**Lines:** 701 → 1088 (+387 lines added)

### Tests added: 38 total

**32 passing tests:**

| Category | Tests | What's tested |
|----------|-------|--------------|
| Literals | `test_literal_int`, `test_literal_bool` | Basic literal inference |
| Binary ops | `test_binary_add`, `test_binary_sub`, `test_binary_eq`, `test_binary_and`, `test_binary_or` | Arithmetic, comparison, logical ops type-correct |
