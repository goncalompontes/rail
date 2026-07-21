# Parser Combinators

**File:** `loco-core/src/parser/combinator/`

The parser uses **chumsky** (v0.13.0) with Pratt expression parsing and `either` for error recovery.

```mermaid
flowchart LR
    subgraph tokens["Token Stream"]
        tt["Token types + spans"]
    end

    subgraph state["ParseState"]
        pos["position"]
        arena["&amp;'bump Bump"]
        errors["Vec~Diagnostic~"]
    end

    subgraph parsers["Sub-Parsers"]
        prog["parse_program"]
        proc["parse_proc_def"]
        comp["parse_comp_def"]
        route["parse_route_def"]
        auto["parse_automation_def"]
        actor["parse_actor_def"]
        startup["parse_startup_def"]
        import["parse_import_decl"]
        expr["parse_expression (Pratt)"]
        stmt["parse_statement"]
    end

    subgraph output["Output"]
        ast["Program&lt;'bump&gt;"]
        diags["Vec&lt;Diagnostic&gt;"]
    end

    tokens --> prog
    state --> prog
    prog --> proc & comp & route & auto & actor & startup & import
    prog --> expr & stmt
    prog --> ast
    prog -.-> diags

    style state fill:#4a6fa5,color:#fff
```

## ParseState

```rust
pub struct ParseState<'bump> {
    pub arena: &'bump Bump,
    pub node_id_gen: NodeIdGen,  // Monotonically increasing NodeId counter
}
```

Every combinator receives `&mut ParseState` and uses the arena for allocation.

## Top-Level Entry

`parse_program()` — called once per `.rail` file, returns `Program<'bump>`.

## Sub-Parsers (one per grammar production)

| Function | Produces |
|---|---|
| `parse_block` | `Block<S>` from `{ stmts; tail }` |
| `parse_expr` | `Expr<S>` with Pratt precedence parsing |
| `parse_primary_expr` | Literals, paths, parenthesized, method chains |
| `parse_binding` | `BindingDecl<S>` — `const` or `init` bindings |
| `parse_proc_def` | `ProcDef<S>` with params, return type, body |
| `parse_program_item` | One `ProgramItem` (dispatch on first token) |
| `parse_type` | `Type<S>` — type annotations |
| `parse_import` | `Import<S>` — import paths |
| `parse_composite_def` | `CompositeDef<S>` with fields and items |
| `parse_actor_def` | Actor state machine (parsed but never analyzed — see [[KnownIssues]]) |
| `parse_automation_def` | `AutomationDef<S>` |
| `parse_route_def` | `RouteDef<S>` |

## Error Recovery

The parser uses chumsky's recovery strategies to produce multiple diagnostics per file. Recovery errors are aggregated into `Vec<Diagnostic>` during [[NameResolution|Env::build()]].

## Known Parser Bugs

| Bug | Severity | Description |
|---|---|---|
| Constructor field values >1 token after identifier fail | High | `ref_value` alternative tried before `expr_value` in `field_init_parser`, so `new S { addr: get_addr() }` fails — only bare names or simple literals reach `expr_value` |
| Bare nested block as non-final statement fails | High | `nested_block` in `stmt.rs` hardcodes `tail: None`, so `{ 42 } true;` inside a proc fails when the block is not the last statement |
| Asymmetric unary nesting | Medium | `not -x` parses but `-not x` doesn't (`neg`'s operand is hardcoded to `postfix`, never re-enters `not`) |
| `pin` keyword blocks natural identifiers | Medium | Lexed as keyword but has no parser production — `let pin = const 1` fails |
