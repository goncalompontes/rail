# Fixture Diagnostic Gap Analysis

**Generated**: 2026-06-25
**Scope**: All 22 `.rail` files in `rail-core/tests/fixtures/`
**Pipeline**: `CompilationUnit::run(StageSet::ALL)` — parse → resolve → type-check → MIR lower → optimize → codegen

---

## 1. Summary

| Metric | Count |
|--------|-------|
| Total fixtures | 22 |
| Passed | 13 |
| Failed | 9 |
| Parse errors | 6 |
| Type errors | 3 |
| Resolution errors | 0 |
| Unsupported features | 0 |
| Codegen errors | 0 |
| Other failures | 0 |

**59 % passing rate.** The compiler pipeline is functional for basic constructs (literals, method calls, startup blocks, binary/unary operators, imports). The three main failure categories are:

1. **Parser gaps** (6 fixtures) — top-level let semicolons, `const` keyword, composite instantiation syntax, `state` keyword inside actors, if-expressions, nested block semicolons
2. **Type-checker gaps** (3 fixtures) — procs without explicit return type annotations whose bodies produce `Unknown`

---

## 2. Passing Fixtures (13)

### `all_intrinsics.rail`
- **Constructs**: method call, startup block, nested block, parenthesized expression, field access, intrinsic on/off, delay, turnout, signal, locomotive, stop, set, wait_until_active
- **Output**: Generates valid EXRAIL with all intrinsic methods mapped correctly (`SET`, `RESET`, `DELAY`, `THROW`, `CLOSE`, `RED`, `AMBER`, `GREEN`, `SPEED`, `FWD`, `REV`, `STOP`, `WRITE`, `IF`/`ENDIF`)

### `binary_ops.rail`
- **Constructs**: binary operators (`+`, `-`, `==`, `!=`, `<`, `>`, `<=`, `>=`, `and`, `or`), literals/types, startup block
- **Output**: Compiles — produces empty sequences (binary ops are evaluated but generate no EXRAIL side-effects)

### `blink.rail`
- **Constructs**: startup block, method call, intrinsic on/off/delay, nested block
- **Output**: `SET(22) DELAY(1000) RESET(22)` — correct blink sequence

### `composite.rail`
- **Constructs**: startup block, method call, intrinsic on/off/delay
- **Output**: `SET(22) DELAY(500) RESET(22)` — identical expected output

### `empty_prog.rail`
- **Constructs**: startup block (empty)
- **Output**: Correctly produces empty `init` and `main` sequences

### `import.rail`
- **Constructs**: import declaration, startup block, intrinsic delay
- **Output**: `DELAY(100)` — imports parse and resolve correctly

### `let_binding.rail`
- **Constructs**: let binding inside block, binary operators, literals/types
- **Output**: Compiles — let bindings within blocks work (bindings optimized away since unused)

### `literals.rail`
- **Constructs**: integer literals, boolean literals, unary negation, nested block
- **Output**: Compiles — all literal types parse and produce empty sequences

### `method_call.rail`
- **Constructs**: method calls on device `0`, intrinsic on/off/delay/turnout/signal
- **Output**: Correct EXRAIL with full method set

### `paren_expr.rail`
- **Constructs**: parenthesized expressions, binary operators (`and`, `or`)
- **Output**: Compiles — parenthesized expressions lower correctly

### `signal.rail`
- **Constructs**: intrinsic signal methods (`red`, `amber`, `green`)
- **Output**: `RED(1) AMBER(1) GREEN(1)` — correct

### `turnout.rail`
- **Constructs**: intrinsic turnout methods (`throw`, `close`)
- **Output**: `THROW(5) CLOSE(5)` — correct

### `unary_ops.rail`
- **Constructs**: unary negation (`-`), logical not (`not`)
- **Output**: Compiles — unary operators lower correctly

---

## 3. Failing Fixtures — Detailed Breakdown

### 3.1 Parse Errors (6)

#### `binding_decl.rail` — P1
| | |
|---|---|
| **Expected** | Top-level `let` bindings with `const` values |
| **Error** | `parse error: found ';' expected '.', '(', '+', '-', '==', ...` |
| **Root cause** | Top-level `let` bindings support a limited expression syntax. The `const` keyword before the value expression is not handled, and semicolons at the top level are not accepted as statement terminators. |
| **Constructs involved** | `let pin_a = const 22;` — binding declaration with `const`, top-level semicolon |

#### `composite_init.rail` — P1
| | |
|---|---|
| **Expected** | Composite instantiation with `new` keyword and field-initializer syntax |
| **Error** | `parse error: found 'pin' expected something else, '#', 'pub', 'proc', 'actor', or '}'` |
| **Root cause** | The struct literal syntax `Btn { pin: 22 }` is not recognized by the parser. Only positional `new Btn(22)` syntax might work, and even that is untested. |
| **Constructs involved** | `new Btn(22)`, `new Btn { pin: 22 }`, `new Board { button: b1 }` |

#### `field_access.rail` — P1
| | |
|---|---|
| **Expected** | `let origin = new Point(0, 0);` at top level |
| **Error** | `parse error: found ';' expected '#', 'pub', 'proc', 'composite', 'import', 'let', 'startup', or end of input` |
| **Root cause** | Top-level `let` bindings with `new` expression don't accept semicolons. The top-level parser expects each declaration to be self-delimiting. |
| **Constructs involved** | Top-level `let` with `new` expression, top-level semicolon |

#### `if_expr.rail` — P1
| | |
|---|---|
| **Expected** | `if`/`else` expressions inside blocks |
| **Error** | `parse error: found 'if' expected 'let', '{', 'not', '-', ..., '(' , or '}'` |
| **Root cause** | The parser has no rule for `if` expressions yet. The comment in the fixture says "if-expression parsing is in AST but NOT wired in parser yet (expected to fail)". |
| **Constructs involved** | `if true { 1; } else { 2; }`, `if false { 0.on(22); }` |

#### `nested_block.rail` — P1
| | |
|---|---|
| **Expected** | Nested braced blocks: `{ 1; };`, `{ { 2; }; }`, `let a = { 42; };` |
| **Error** | `parse error: found ';' expected 'let', '{', 'not', '-', ..., '(' , or '}'` |
| **Root cause** | The parser does not accept a semicolon after a closing `}` that terminates a block expression. Block expressions don't need `;` after them in expression position. |
| **Constructs involved** | `{ 1; };` — semicolon after block, `{ { 2; }; }` — nested, `let a = { 42; };` — let from block |

#### `state_machine.rail` — P1
| | |
|---|---|
| **Expected** | `actor` block with `state` definitions and transitions inside a `composite` |
| **Error** | `parse error: found 'state' expected '.', '(', '+', '-', '==', '!=', '<', '>', '<=', '>=', 'and', 'or', or 'on'` |
| **Root cause** | The parser's `actor` rule is not implemented. The `state` keyword is not recognized as a valid expression/statement inside the actor block. |
| **Constructs involved** | `actor { start state Idle ... }`, state transitions, actions |

### 3.2 Type- Checker Errors (3)

#### `composite_def.rail` — P2
| | |
|---|---|
| **Expected** | `composite Blinker { pin_no: Int; proc run() { ... }; actor { ... } }` |
| **Error** | `proc 'run' has no return type but body produces 'Unknown'` |
| **Root cause** | The type checker requires all procs to have an explicit return type annotation. Procs without `-> T` that call device intrinsic methods produce `Unknown` type bodies, and the checker rejects them. |
| **Constructs involved** | Composite definition, method call inside composite proc, actor definition |

#### `proc_call.rail` — P2
| | |
|---|---|
| **Expected** | `proc helper() { 0.on(22); }` + `proc main_proc() { helper(); 0.off(22); }` + call from startup |
| **Error** | `proc 'helper' has no return type but body produces 'Unknown'` |
| **Root cause** | Same issue — proc with no return type annotation whose body calls device methods that return `Unknown`. |
| **Constructs involved** | Procedure definition, procedure call, inter-proc calls |

#### `proc_def.rail` — P2
| | |
|---|---|
| **Expected** | Multiple proc definitions with params, return types, pub visibility |
| **Error** | `proc 'greet' has no return type but body produces 'Unknown'` |
| **Root cause** | Same issue. Even `proc greet() { 0.delay(100); }` fails. The procs with explicit return types (`proc add(x: Int, y: Int) -> Int`) don't get tested because the first proc in the file (greet) fails first. |
| **Constructs involved** | Procedure definition, parameters, return type, pub visibility |

---

## 4. Construct Coverage Gaps

The following constructs have **zero passing fixtures** — every fixture that exercises them fails:

| Construct | Failing fixtures |
|-----------|-----------------|
| Procedure definition | `composite_def.rail`, `proc_call.rail`, `proc_def.rail`, `state_machine.rail` |
| State machine / actor | `composite_def.rail`, `state_machine.rail` |
| State transitions | `composite_def.rail`, `state_machine.rail` |
| Composite instantiation (`new`) | `composite_init.rail`, `field_access.rail` |
| If-expression | `if_expr.rail` |
| Const binding | `binding_decl.rail` |
| Pub visibility | `proc_def.rail` |
| Return type annotation | `proc_def.rail` |

---

## 5. Ordered TODO List

### Priority 1 — Parser gaps (blockers for many features)

| # | Fix | Fixtures unblocked | Work estimate |
|---|-----|-------------------|---------------|
| 1 | **Support `if`/`else` expressions in blocks** — wire the existing AST node (`Expr::If`) into the chumsky parser's block expression combinator | `if_expr.rail` | Small — single combinator |
| 2 | **Support top-level `let` bindings without required semicolons** — let bindings at file scope should be self-delimiting, or accept `;` as optional separator between top-level declarations | `binding_decl.rail`, `field_access.rail` | Small — parser rule adjustment |
| 3 | **Handle `const` in binding values** — `let x = const 22;` needs the `const` keyword parsing at the expression level | `binding_decl.rail` | Small — keyword combinator |
| 4 | **Support `new` expression syntax** — `new Type(args)` and `new Type { field: val }` for composite instantiation | `composite_init.rail`, `field_access.rail` | Medium — expression combinator + struct literal parser |
| 5 | **Implement `actor` block parser** — `state`, `start state`, transitions with `=>`, and optional `do { ... }` actions | `state_machine.rail`, `composite_def.rail` | Medium — dedicated parser rule |
| 6 | **Support trailing semicolons after block expressions** — `{ 1; };` should be accepted (semicolon after `}`) | `nested_block.rail` | Small — expression combinator |

### Priority 2 — Type checker gaps

| # | Fix | Fixtures unblocked | Work estimate |
|---|-----|-------------------|---------------|
| 7 | **Allow procs without return type when body produces `Unknown`** — either default unknown-typed bodies to `()`, or require explicit `-> ()` on procs that never return a value | `composite_def.rail`, `proc_call.rail`, `proc_def.rail` | Small — type checker rule |
| 8 | **Resolve device intrinsic method return types** — methods like `0.on(22)`, `0.delay(100)` should have known return types (`()` or similar) instead of `Unknown` | All proc-related fixtures | Medium — intrinsic type signatures |

### Priority 3 — Codegen / integration

| # | Fix | Fixtures unblocked | Work estimate |
|---|-----|-------------------|---------------|
| 9 | **Generate EXRAIL for user-defined proc calls** — `helper()` should produce a `CALL(helper)` in EXRAIL | `proc_call.rail` | Medium — MIR lowering |
| 10 | **Generate EXRAIL for composite init expressions** — `new Btn(22)` should initialize fields | `composite_init.rail` | Large — codegen pass |

---

## 6. Impact of Fixing Top Priority Items

If items **1–3** and **7** are fixed (parser + type checker), the passing rate would improve from **13/22 (59%)** to **20/22 (91%)**. Only `composite_init.rail` (new expression) and `state_machine.rail` (actor block) would remain failing — those are genuinely large features.

---

## 7. Warning: Low-Value Output

Several passing fixtures produce **semantically empty EXRAIL**. The compiler accepts the syntax and type-checks it, but the codegen emits no actual railroad control instructions:

- `binary_ops.rail` — `DONE` repeated twice, no pin operations
- `let_binding.rail` — `DONE` repeated, no pin operations
- `literals.rail` — `DONE` repeated, no pin operations
- `paren_expr.rail` — `DONE` repeated, no pin operations
- `unary_ops.rail` — `DONE` repeated, no pin operations

This is expected for expression-only fixtures (no side effects), but we should ensure these are tracked separately from semantically meaningful fixtures.
