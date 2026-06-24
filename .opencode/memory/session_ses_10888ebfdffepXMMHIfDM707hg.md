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
You are running a structured requirements discussion for the "bidirectional type checking" feature of the Rail compiler.

## Project Context

The Rail project is a Rust workspace (edition 2024) for a model railroad DSL compiler. It compiles Rail language source to EXRAIL for DCC-EX CommandStation. The compiler core (`rail-core`) has:
- Lexer, parser (chumsky), AST types
- Name resolution (two-phase, per-namespace rib stacks)  
- Pretty printer
- NO type checking infrastructure at all (no types assigned to expressions)

The CLI crate (`railc`) is currently a stub with no binary entrypoint.

### Codebase Evidence (preflight exploration)

**AST types for type checking:**

The `Type` struct in `ast.rs` is just a named path reference:
```rust
pub struct Type<'bump, S = SimpleSpan> {
    pub path: PathIdent<'bump, S>,
    pub id: NodeId,
}
```

Expression kinds that need typing:
- `Lit(Literal)` — Int, Float, Bool, String — should synthesize a type
- `Path(PathIdent)` — name reference — type comes from what it resolves to
- `Block(Block)` — block expression — type of last statement
- `Field { receiver, name }` — field access — type depends on receiver
- `Call { callee, args }` — function call — return type of callee
- `MethodCall { callee, method, args }` — return type of method
- `Binary { lhs, rhs, op }` — binary operators
- `Unary { op, expr }` — unary operators
- `If { cond, then, else_ }` — if-expression (then/else branches must agree)
- `Paren(inner)` — type of inner expression

Existing type locations:
- `Param` struct has `ty: Type` (parameter type annotations)
- `ProcDef` has `ret_ty: Option<Type>` (optional return type)
- `CompositeField` has `ty: Type` (field type annotations)
- Let bindings (`Stmt::Binding`) have NO type annotation — just `name: Ident` and `value: Expr`

Existing operators:
- BinaryOp: Or, And, Eq, Ne, Lt, Gt, Le, Ge, Add, Sub
- UnaryOp: Not, Neg

Literal types:
- Int(i64), Float(f64), Bool(bool), String(Spur)

Name resolution (`semantic/resolution.rs`):
- Already resolves names across 3 namespaces (type, value, state)
- Resolver walks expressions but doesn't assign types
- `resolve_type` method resolves type paths but doesn't check anything
- Uses rib stacks per namespace

### Discussion Topics (ask ONE question at a time)

Ask questions in this order, suppressing any that are already answered by the evidence above:

**1. Type universe** — "What types should the Rail language support for this first pass of bidirectional type checking?"
   - Evidence: Codebase has Int, Float, Bool, String literals. Procs have optional return types. Params have type annotations.
   - Suggested options: (a) just primitive types Int, Float, Bool, String, Unit, and function types; (b) also allow user-defined composite types; (c) also generics (likely deferred)

**2. Scope** — "What exactly is in scope for this first pass?"
   - Suggested: Type-check expressions, check procedure return types, parameter types. OUT of scope: generics, type inference for local variables, trait-like type classes.

**3. Error strategy** — "How should type errors be reported?"
   - Evidence: Error reporting uses `ariadne` crate (declared in Cargo.toml but unused). Name resolution has `ResolutionError` enums.
   - Suggested options: (a) use ariadne for rich error output; (b) simple error enum like name resolution does

**4. Acceptance criteria** — "How will we know it's done?"
   - Suggested: typed expressions throughout the compiler, type errors for mismatches, tests covering key scenarios

**5. Risks** — "What are the risks?"
   - Evidence: no type checking exists yet, this is the first pass

IMPORTANT: Use the question suppression rule. If a question's answer is already clear from the codebase evidence above, skip it and record it as suppressed.

Ask ONE question at a time. Wait for user response before proceeding to the next question. Assign D-XX numbers to each decision.

The current phase is Phase 1. Decisions will be saved to `.planning/phases/phase-1/DISCUSS.md`.

Start the discussion now with your first question.

---

ASSISTANT:
Good. Phase 1 is defined, workflow class is "explore", and the next action is this discussion. No DISCUSS.md exists yet — this is the first discussion for this feature.

Before I start: the following questions are suppressed as already answerable from the evidence:

## Suppressed Questions

- **"How will we know it's done?"** → answered by: the feature is "first pass of bidirectional type checking" — success means typed expressions throughout, type errors for mismatches, and tests covering key scenarios. This is standard for a type checker's first implementation pass.
- **"What are the risks?"** → answered by: the evidence explicitly states "NO type checking infrastructure at all." A brand-new compiler subsystem with wide blast radius across the AST is inherently risky. The workflow was already classified as `explore` (score 0.46) for this reason.

---

Now, my first question:

Question:
What types should the Rail language support in this first pass of bidirectional type checking?

Recommendation:
Primitive types (Int, Float, Bool, String, Unit) plus function types (`Fn(T₁, T₂, …) -> U`). Defer user-defined composite types and generics.

Rationale:
The existing codebase already has Int/Float/Bool/String literals, procs with optional return types, and params with type annotations. Function types are needed to type-check procedure calls and return values. Composite types (user-defined structs) would require field access validation beyond simple type equations. Generics would add significant complexity (kind checking, monomorphization) that's unnecessary for this first pass — they're best deferred.

Alternatives:
- Include composite types now — closes the loop with the existing `CompositeDef` AST node and `CompositeField` typing annotations.
- Minimal only (no function types) — faster but can't type-check calls properly.
- Full set including generics — would make this a much larger project.

Default if no response:
Proceed with primitives + function types (recommendation applied automatically).
</conversation_update>

</existing_memory>

<conversation_update>
USER:
The user responded to question 1 (type universe).

**User's answer:** Start with just the primitive types (Int, Float, Bool, String, Unit) alongside function types (Fn(T1, T2, ...) -> U).

**Decision D-01:** Type universe for first pass — primitive types (Int, Float, Bool, String, Unit) + function types (`Fn(T₁, T₂, …) -> U`). Composite types and generics are deferred.

Record this decision and proceed to the next question. Ask ONE question at a time. The remaining topics are:

2. **Scope** — "What exactly is in scope for this first pass?" (Suggested: type-check expressions, check procedure return types, parameter types; OUT of scope: generics, type inference for local variables, trait-like type classes)
3. **Error strategy** — "How should type errors be reported?" (Use ariadne? Simple error enum like name resolution?)
4. **Acceptance criteria** — (The user said "How will we know it's done?" was already suppressed, but we should confirm broader acceptance criteria)

Ask your second question now.

---

ASSISTANT:
Now for the second question.

Question:
What exactly is in scope for this first pass of bidirectional type checking?

Recommendation:
**IN scope:** type-check all expression forms (literals, paths, blocks, binary/unary ops, if-expressions, calls, method calls, parens), check procedure return types against `ret_ty` annotations, check parameter types against `ty` annotations, and produce clear type error messages for mismatches.

**OUT of scope:** generics (per D-01), composite/user-defined types as type system citizens (per D-01), type inference for let bindings (they have no type annotation — you must write `let x: Int = ...` or type is inferred from initializer), trait-like type classes, subtyping/coercion.

Rationale:
The existing AST already has `ret_ty: Option<Type>` on `ProcDef`, `ty: Type` on `Param` and `CompositeField` — these are annotation points the checker should validate. Let bindings have no type annotation, so either they'd require inference (complex) or a syntax change to add annotations (scope creep) — simplest is to let them infer from the initializer via bidirectional checking (the "bidirectional" part). All other expression forms need to be typed to be useful.

The boundary keeps this first pass focused: validate annotations and type-check expressions, but don't add new syntax or type system features.

Default if no response:
Apply the scope boundary as recommended above.
</conversation_update>

</existing_memory>

<conversation_update>
USER:
The user confirmed the scope decision.

**Decision D-02:** Scope — In scope: type-check all expression forms, check proc return types, check parameter types, produce clear type errors. Out of scope: generics, composite types as type system citizens, let-binding type inference requiring new syntax, type classes, subtyping. Let bindings infer via bidirectional checking.
