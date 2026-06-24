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
You are mapping the **testing strategy** of the "rail" Rust project for `.codebase/TESTING.md`.

## Your task

Read source files and test files to determine the project's testing approach.

## Tools available
- `cartog_cartog_rag_search` — search for test-related code
- `cartog_cartog_search` — find test functions/modules
- `cartog_cartog_outline` — structure of test files
- Direct file reads

## What to document in TESTING.md

1. **Test framework**: What testing framework is used (built-in `#[test]`, or something else?)
2. **Test organization**: Where tests live (in-module `#[cfg(test)]`, separate test files, `tests/` directory?)
3. **Test coverage**: Current test coverage level, any coverage tools configured
4. **Test patterns**: Common test patterns used (arrange-act-assert, test helpers, fixtures)
5. **CI testing**: How tests are run (cargo test, nextest?)
6. **Areas tested vs not tested**: Based on reading the code, which modules have tests and which don't

## Output

Write to `/home/pontes/rail/.codebase/TESTING.md`. Be factual. If no tests exist yet, state that clearly. List any `#[test]` functions found and what they cover.

---

ASSISTANT:
I'll start by exploring the project structure and finding test-related code across the codebase.

---

ASSISTANT:
Good, there are many tests. Let me read the Cargo.toml files for test dependencies and then read the actual test code in each file.

---

ASSISTANT:
Now let me read the test blocks from each source file to understand the patterns.

---

ASSISTANT:
Let me check the remaining source files for tests and also check if there are any other test-related configuration files.

---

ASSISTANT:
Let me check the remaining source files that weren't covered yet.

---

ASSISTANT:
Now I have all the information. Let me write the TESTING.md file.

---

ASSISTANT:
`/home/pontes/rail/.codebase/TESTING.md` written (181 lines).

**Summary of findings:**

- **Framework**: Standard Rust `#[test]` — no external frameworks
- **106 passing tests** across 5 source files in `rail-core` (1 placeholder in `railc`)
- **All tests are in-module** `#[cfg(test)] mod tests` — no `tests/` directory, no integration tests
- **5 distinct test patterns**: lexer uses collect+assert_eq, program parser uses parse_ok/parse_err helpers, stmt parser uses closure-based AST inspection, pretty-printer uses manual AST construction with bumpalo+assert output, name resolver returns structs for assertion
- **Weak areas**: parser sub-modules (expr, binding, etc.) have no isolated tests; semantic analysis has only 8 tests covering single-file resolution; no integration tests; no CI; no coverage tooling
</conversation_update>
