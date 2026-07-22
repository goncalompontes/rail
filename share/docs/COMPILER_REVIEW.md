# Compiler Review — Bugs, Anti-Patterns, and Gaps

**Date:** 2026-07-21 (updated same day with a targeted follow-up pass)
**Scope:** Full pipeline (parser → name resolution → type checker/HIR → optimizer/HW allocation → EXRAIL lowering/rendering → CLI/infra)
**Method:** Six independent deep-dive passes, one per pipeline stage, followed by a two-agent follow-up pass covering what the first round didn't reach (remaining parser files, pretty-printer round-trip, `rib.rs`, and definitively closing two open questions from the optimizer section). Every finding below was traced through actual source (and in many cases empirically confirmed with throwaway test probes, reverted afterward) — nothing here is speculative. **"Not reached"** notes at the end of each section list what's still unreviewed.

**How to read this:** findings are grouped by pipeline stage, most severe first within each group. Severity key: **bug** (wrong/crashing behavior on valid or plausible input) > **anti-pattern** (works today, but fragile/duplicated/misleading) > **gap** (missing feature or documentation, not a defect). Entries marked **[UPDATE]** were revised by the follow-up pass — read the update note, the original framing was superseded.

---

## 0. Top findings (cross-cutting, read this first)

If you fix nothing else, these make the compiler currently unable to do its one job (control a locomotive) or unsafe to run on ordinary input:

1. **[FIXED 2026-07-22] Every locomotive-movement command emits EXRAIL that cannot compile.** `loco.forward()/reverse()/stop()/set_speed()` all lower to `ExplicitLocoCommand`, rendered as fabricated dot-syntax (`LOCO(3).FWD(50)`) — EXRAIL has no such macro. See [§5.1](#51-fixed-2026-07-22-corrected-same-day-bug--critical-explicit-loco-commands-render-fabricated-dot-syntax-that-cannot-compile).
2. **[FIXED 2026-07-22] `SIGNAL(...)` definitions render a Rust `Debug` string as a C++ token** (`SIGNAL(Standard, 25)`), and the `signal` device can only ever carry one pin when the real macro needs three. See [§5.2](#52-fixed-2026-07-22-bug--critical-signal-definition-renders-a-rust-debug-string-as-a-c-token-wrong-arity).
3. **[FIXED 2026-07-22] [UPDATE] Any proc with a device-typed parameter silently controls the wrong device.** The dead `inline` pass isn't just latent (as originally framed) — it's confirmed live, silent, wrong-hardware-behavior: a device parameter reference in a non-inlined proc resolves via `.unwrap_or_else(|| XxxId::new_checked(1))` with **no error pushed on miss**, so the compiled program silently defaults to device id 1 instead of the caller's actual argument. See [§4.2](#42-fixed-2026-07-22-update--resolved-upgraded-to-livesevere-bug--optimizerpassesinliners-is-a-stub-wired-in-as-if-real).
4. **[FIXED 2026-07-22] A device condition method used anywhere but a bare `if` condition crashes the compiler** (`unreachable!()`) — confirmed independently by three separate review passes. See [§3.1](#31-fixed-2026-07-22-bug--reachable-panic-condition-method-used-outside-if-position).
5. **[FIXED 2026-07-22] [UPDATE] Any duplicate top-level name (proc, composite, route, automation — not just the two cases originally found) is a systemic crash/data-loss bug**, not two isolated ones. `declare()` emits a correct "duplicate name" diagnostic but never gates `define()` from re-processing the same item, which crashes in debug builds and silently corrupts (last-definition-wins) in release. §2.1 and §2.2 below are now understood as two symptoms of this one root cause. See [§2.10](#210-fixed-2026-07-22-bug-crash-confirmed--any-duplicate-top-level-name-not-just-startupbuiltin-collisions-is-a-systemic-crash).
6. **[FIXED 2026-07-22] The pretty-printer cannot round-trip essentially any non-trivial program.** It silently drops every block's tail expression and omits the required `;` after every plain statement/binding — parse → print → reparse fails or silently corrupts for anything beyond a single-statement, tail-less body. Confirmed not wired into `compile.rs` or any `loco-cli` command (low real-world severity), but fixed anyway. See [§1.7](#17-fixed-2026-07-22-bug-critical--pretty-printer-drops-every-blocks-tail-expression-entirely) and [§1.8](#18-fixed-2026-07-22-bug-critical--stmtexprstmtbinding-pretty-print-with-no-trailing--making-output-unparseable-or-silently-reinterpreted).
7. **[FIXED 2026-07-22] Referencing a `let` binding whose initializer type-errored panicked** (`IdVec::get`: "was never assigned"). See [§3.2](#32-fixed-2026-07-22-bug--reachable-panic-referencing-a-binding-whose-initializer-type-errored).

---

## 1. Parser & Lexer

**Files covered:** `lexer.rs`, `ast.rs`, `parser/mod.rs`, `combinator/{mod,expr,util,import,program,stmt,actor,binding}.rs`, plus cross-checks into `resolve.rs`.
**Not reached:** `combinator/{composite,proc,route,automation,startup,types}.rs`, all of `pretty/*.rs` (the pretty-printer round-trip check was not performed at all — flagged as a real gap in coverage, not a finding).

### 1.1 [FIXED 2026-07-22] BUG (high) — constructor field values silently truncate for any identifier-led expression

**Fix:** `field_init_parser`'s `ref_value` alternative (`combinator/binding.rs`) now requires a negative lookahead — the identifier is only accepted as a bare reference if it is *not* followed by a token that could continue it into a longer expression (`(`, `.`, `::`, `+`, `-`, `=`, `!=`, `<`, `>`, `<=`, `>=`, `and`, `or`). First attempt used `.and_is(other.not())`, which compiled but didn't work: chumsky 0.13's `and_is` reruns its second parser from the *same starting position* as the first (confirmed by reading `AndIs::go` in chumsky's source — it rewinds before trying the second parser), so it can't express "and the next token isn't X." Switched to `.then_ignore(choice(...).not())`, which runs the lookahead immediately after the identifier is consumed and is a genuine zero-width negative lookahead. This token list must stay in sync with `pratt_parser`'s operator set in `expr.rs` — noted in a code comment. Regression tests (new `#[cfg(test)] mod tests` in `binding.rs`): `field_value_call`, `field_value_field_access`, `field_value_qualified_path`, `field_value_binary_add`, `field_value_binary_eq`, `field_value_method_call`, plus `field_value_bare_ident_is_still_ref` and `field_value_bare_literal_still_works` confirming the original bare-reference/bare-literal cases still parse correctly.

Original finding: `combinator/binding.rs:32-56` (`field_init_parser`). The `ref_value` alternative (bare identifier) is tried before `expr_value`, and `choice` takes the first alternative that succeeds rather than the longest match. Since `ref_value` had no lookahead to check the identifier isn't the start of something longer, **any field value that starts with an identifier and is more than just that identifier failed to parse**:

- `new Sensor { addr: get_addr() }` — fails on `LeftParen`
- `new Sensor { addr: other.addr }` — fails on `Dot`
- `new Sensor { addr: modx::CONST }` — fails on `PathSep`
- `new Sensor { addr: x + 1 }` — fails on `Plus`

Only expressions starting with a non-identifier token (literals, `if`, `(`, `{`) or a bare name reached `expr_value`. This was much narrower than `FieldValue::Expr`'s doc comment ("an arbitrary expression") implies, and silently broke exactly the field values that read most naturally in this domain (`x.y`, `f()`, `path::CONST`).

### 1.2 [FIXED 2026-07-22] BUG (high) — bare nested block can only discard a tail value in final position

**Fix:** `nested_block` (`combinator/stmt.rs`) now parses an optional trailing tail expression after its statement list, matching `block_parser`'s shape, instead of hardcoding `tail: None`. `{ 42 } true;` inside a proc body now parses as two statements: an inner `Stmt::Block` with `tail == Some(42)`, followed by `Stmt::Expr(true)`. Regression test: `nested_block_with_tail_then_another_statement`.

Original finding: `combinator/stmt.rs:89-94` (`nested_block`) hardcoded `tail: None` — unlike `block_parser` (used everywhere else), it had no slot for a trailing tail expression. So `{ 42 } true;` inside a proc body failed to parse: `nested_block` couldn't match `{ 42 }` (its `stmt.repeated()` required every line to be a full statement), and `expr_stmt` parsed `{ 42 }` as a block-*expression* but then required an immediate `;`, which wasn't there (next token was `true`). A block-as-statement was only usable when it was the *last* statement of its enclosing block or contained no tail value — invisible from the grammar docs, and untested (the one `nested_block` test used an empty inner block).

### 1.3 [FIXED 2026-07-22] BUG (medium-high) — unary operator nesting is asymmetric: `not -x` parses, `-not x` doesn't

**Fix:** `unary_parser_inner` (`combinator/expr.rs`) collapsed from two nested `repeated()` layers (`Minus` folding directly onto `postfix`, `Not` folding onto the result — meaning `Minus` could never see `Not` as an operand) into one interleaved fold: `choice((just(Token::Minus), just(Token::Not))).repeated().foldr_with(postfix, ...)`, dispatching `UnaryOp::Neg`/`UnaryOp::Not` per matched token inside the fold closure. `foldr_with` applies operators nearest the operand first, so both `not -x` (`Not(Neg(x))`) and the previously-broken `-not x` (`Neg(Not(x))`) now nest correctly and symmetrically, to arbitrary depth and either ordering. No signature change — `unary_parser_inner` has one call site, in `pratt_parser` in the same file. Regression tests (new `#[cfg(test)] mod tests` in `expr.rs`, none existed there before): `not_neg_nests_not_outer`, `neg_not_nests_neg_outer` (the previously-broken direction), `double_not`, `double_neg`, `triple_mixed_neg_not_neg`.

Original finding: `combinator/expr.rs:256-282`. `neg`'s right operand was hardcoded to `postfix` (never re-entered `not`-parsing), while `Not.repeated()` wrapped `neg`. Confirmed: `not -x;` parsed (`Not(Neg(x))`); `-not x;` and `- not x;` both failed. Nothing in the type system motivated this being one-directional — read as a bug, not a deliberate restriction, and it wasn't tested or documented anywhere.

### 1.4 [FIXED 2026-07-22] GAP (confirmed) — `pin` is a reserved-but-completely-dead keyword

**Fix:** removed the `pin` token variant, its `Display` arm, and its two test references from `lexer.rs` entirely. Confirmed via grep that `Token::Pin` had zero references anywhere else in the crate (no parser/AST/HIR/lowering/render code touched it — it was lexed but never wired into any grammar production), so this was a pure deletion, no follow-on changes needed. `RAIL_SYNTAX.md`'s three stale mentions of `pin` as a reserved keyword were updated to match.

Original finding: `lexer.rs:63-64`. Same status as `for`/`impl`/`layout` (already flagged in `RAIL_LANGUAGE.md`) — lexed as a keyword, never referenced by any grammar production, so `let pin = const 1;` failed to parse. More severe than the other three in practice: this is a physical-model-railway DSL, and `pin` is an extremely natural user field/parameter name unrelated to auto-allocated VPINs.

### 1.5 [FIXED 2026-07-22] Anti-pattern (low-medium) — `PathIdent.id` doc comment is simply wrong

**Fix:** doc comment corrected to state that `PathIdent.id` is this node's own `NodeId` (allocated separately from the enclosing `Expr`'s), and that name resolution keys off the *enclosing `Expr`'s* id instead (`resolve_path` in `semantic/check/resolve.rs`). No code/behavior change — doc-only.

`ast.rs:271-278` claimed `PathIdent.id` is "the `NodeId` name resolution records against," but `path_expr_parser` allocates a fresh id for `PathIdent` separately from the enclosing `Expr`'s id, and `resolve.rs:268` keys resolution off the *enclosing Expr's* id, not `path.id`. `PathIdent.id` appears to be write-only — a maintenance trap for anyone who trusts the doc comment.

### 1.6 Gap (test coverage) — the Pratt expression parser has zero dedicated unit tests

`combinator/expr.rs` — the file implementing the 10-level precedence table, unary chaining, and postfix chains has no `#[test]` blocks at all, and is only exercised indirectly through other files' smoke tests. This is exactly the highest-risk file for precedence/associativity bugs (see §1.3) and the least tested.

### Follow-up pass — remaining combinator files & pretty-printer round-trip

*(Covers `combinator/{composite,proc,route,automation,startup,types}.rs` and `pretty/{mod,decl,expr,stmt}.rs`, previously unreached. The pretty-printer had never been round-trip tested at all — this pass did that for the first time and found it broken for the common case, not just "untested.")*

### 1.7 [FIXED 2026-07-22] BUG (critical) — pretty-printer drops every block's tail expression entirely

**Fix:** `Block`'s `fmt_with` now reads `self.tail`, printing it after the last statement (no separator/semicolon, per grammar), and the empty-block short-circuit is gated on `stmts.is_empty() && tail.is_none()` so a tail-only block (`{ 42 }`) doesn't collapse to `{ }`. Confirmed dead code outside the printer's own tests (not called from `compile.rs` or any `loco-cli` command) — fixed anyway since nothing tested it against real syntax before. Regression tests: `parser::pretty::tests::round_trip_*` (new fixed-point round-trip harness, see §1.8).

`parser/pretty/expr.rs`, `impl<S> DisplayWith for Block<'_, S>` (~line 156-174). The formatter iterates `self.stmts` but never reads `self.tail: Option<Expr>` at all. Confirmed: `proc f() { let x = 1; x }` pretty-prints as `proc f() {\n    let x = 1\n}` — the tail `x` vanishes with no error. Reproduced identically through `route`/`automation`/`startup` bodies and through nested blocks inside an actor's `do { ... }` transition action.

### 1.8 [FIXED 2026-07-22] BUG (critical) — `Stmt::Expr`/`Stmt::Binding` pretty-print with no trailing `;`, making output unparseable or silently reinterpreted

**Fix:** both arms now append `f.write_str(";")`, matching the `Launch`/`Fork`/`Send` arms' existing pattern. Added a round-trip test harness (`parser/pretty/mod.rs`'s `parse_source`/`assert_round_trips`, none existed before) that parses real source, prints, reparses, prints again, and asserts the two printed strings match (a fixed-point check, not a same-as-source check, since formatting differs from source) — this is what catches the "compounding" case (a missing `;` silently reclassified as `tail` on reparse). Covers both this bug and §1.7 together: `round_trip_tail_expr`, `round_trip_bare_tail_no_stmts`, `round_trip_two_statements`, `round_trip_binding_statements`, `round_trip_single_statement_compounding_case`, `round_trip_mixed_statements_and_tail`, `round_trip_empty_block_control`. Two pre-existing tests (`proc_with_body`, `startup_block`) had the old buggy no-semicolon output baked into their assertions — updated to the correct output.

`parser/pretty/stmt.rs:12` (`Stmt::Expr`) and `:14-23` (`Stmt::Binding`) never emit the `;` the grammar requires — `Launch`/`Fork`/`Send` do append it correctly, so this is an inconsistency within the same file rather than a universal omission. Confirmed via round-trip: `proc f() { 42; true; }` → pretty-prints without semicolons → **reparse fails outright** (`expected 'Semicolon'`). Worse: when the missing `;` happens not to cause an outright parse failure (e.g. a single-statement body), it silently reclassifies what was a `Stmt::Expr` as the block's `tail` on reparse instead — compounding with §1.7 so that printing the reparsed tree a second time drops the value again (observed: `route r = "desc" { 1; }` → pretty has `1` in the body → reparsed-then-reprinted shows an **empty** body).

**Combined severity of §1.7+§1.8:** the pretty-printer cannot round-trip essentially any non-trivial block (more than one statement, or any tail value). This confirms and goes well beyond the original review's "round-trip untested" flag — it isn't just untested, it's broken for the common case. Isolating these two bugs (using empty/single-statement-free bodies) confirmed the rest of the printer — composites, actors (including transition/state structure), and multi-segment/qualified type syntax — round-trips correctly; every observed failure traces back to these two.

### 1.9 [FIXED 2026-07-22] BUG (minor) — `#[intrinsic(Name)]` attribute silently dropped by the pretty-printer

**Fix:** rather than fixing the pretty-printer to round-trip a field that's already dead weight everywhere else in the pipeline, the whole `#[intrinsic(Name)]` syntax was removed: the `Token::Intrinsic` lexer token, `proc.rs`'s `opt_intrinsic` grammar production, and `ProcDef.intrinsic: Option<Spur>` (AST field + constructor param) are all gone. `stdlib/prelude.rail`'s 12 builtin proc declarations (the syntax's only real users) had their `#[intrinsic(...)]` annotations stripped — they were already empty-bodied (`pub proc name(...) { }`) so nothing else changed. Confirmed nothing in semantic/codegen ever read `ProcDef.intrinsic` (grep for `.intrinsic` returned zero non-definition hits) before deleting it. Not to be confused with the unrelated, load-bearing `IntrinsicCall`/`DeviceMethod` enums (`semantic/ir/device_method.rs`) that actually drive EXRAIL lowering — those are untouched.

`parser/pretty/decl.rs`, `DisplayWith for ProcDef` (~48-72): `ProcDef.intrinsic: Option<Spur>` was never read by `fmt_with`. Confirmed: `#[intrinsic(AT)]\nproc f() { }` pretty-printed as plain `proc f() { }`. Lower severity since `#[intrinsic(...)]` was already dead weight elsewhere in the pipeline (see `RAIL_LANGUAGE.md` §5.3), but still silent data loss in the printer.

### 1.10 GAP (grammar, confirmed) — composite fields have no separator; a comma is a parse error

`combinator/composite.rs:57-66`: `choice((field, member)).repeated()` — no comma/semicolon between entries, matching the documented grammar but an easy trap for anyone coming from a C-like language: `composite Foo { a: Int, b: Int }` fails to parse (`found 'Comma'`). Not a bug, just worth a doc callout or a friendlier parse error naming the actual problem.

### Investigated and ruled out
- `ParseState::clone()`'s "fresh id generator" doc comment is misleading but harmless — chumsky doesn't clone parser state during backtracking here, confirmed via `Inspector::on_save`/`on_rewind`.
- Integer literal overflow silently wraps (`9223372036854775808` parses) — already known, reproduced not newly found.
- Unescaped string literals break on embedded `"` — already known (see `RAIL_LANGUAGE.md`), reproduced not newly found.
- Multi-byte char literals (`'é'`) parse without error at the token level, but the actual `char` value produced from byte-slicing a multi-byte UTF-8 grapheme was not verified — flagged as a follow-up, not a closed finding.
- `combinator/{composite,proc,route,automation,startup,types}.rs` parsing themselves — no bugs found; every failure surfaced by round-trip testing traced back to the pretty-printer (§1.7-1.9), not the parser combinators.

### Open questions
- Neither §1.1 nor §1.2 are mentioned in `RAIL_LANGUAGE.md`, `RAIL_SYNTAX.md`, or `GAP_REGISTER.md`. Worth checking whether `loco-core/tests/` integration tests already exercise these shapes (and whether CI is actually green on them) before filing.
- §1.7/§1.8: was the pretty-printer ever actually exercised end-to-end (parse → print → reparse), even manually? Given every multi-statement/tail-value body fails, it's hard to see how this passed any round-trip-shaped check. Worth confirming whether it's only used for AST debugging/snapshots today (lower severity) or whether anything downstream (an LSP formatter, a future `railc fmt`) feeds its output back through the parser (much higher severity).

---

## 2. Name Resolution & Environment

**Files covered:** `env/{mod,declare,imports,builtins}.rs`, `check/{module_tree,namespace,resolve,rib,store}.rs`, `stdlib.rs`; follow-up pass added `check/rib.rs` internals and a re-read of `declare.rs`/`imports.rs`.
**Not reached:** `optimizer/`, `codegen/`, `typechecker.rs`/`builder.rs` in depth (touched only tangentially).

### 2.1 [UPDATE — see §2.10] BUG (crash) — composite named after a builtin device type panics

`env/declare.rs:162`, `env/builtins.rs:93-139`. `register_builtins()` pre-populates every file's type namespace (`turnout → Ty::Device`, etc.) before `declare()` runs. If user code declares `composite turnout { ... }`, `declare()` correctly detects the name collision and emits a diagnostic *without* inserting anything — but `define()` unconditionally processes every composite item anyway, and `define_composite`'s `let Ty::Composite(comp_id) = composite_ty else { panic!(...) }` fires because the namespace still maps `turnout` to `Ty::Device`. Confirmed live — crashes with `internal error: composite's name mapped to non composite type`. Any of `turnout`/`signal`/`sensor`/`loco`/`roster` as a composite name crashes the compiler instead of producing the diagnostic that was already correctly generated.

### 2.2 [UPDATE — see §2.10] BUG (crash/silent corruption) — duplicate `startup {}` blocks

`env/declare.rs:90-93,133-144`, `check/builder.rs:101-107`, `core/id_vec.rs:99-107`. Nothing prevents two `startup {}` blocks in one file; `declare()` silently overwrites `module.startup_proc` on the second one, but `define()`/`HirBuilder::build` still iterate *every* `Startup` AST item, calling `define_proc`/`proc_bodies.insert` twice on the same (already-overwritten) id. `IdVec::assign`'s duplicate-assignment guard is debug-only: **debug builds panic** (`IdVec::assign: slot N already assigned`), **release builds silently drop one of the two startup bodies** with zero diagnostic, and which one wins depends on iteration order.

### 2.3 [FIXED 2026-07-22] BUG — top-level `let` bindings aren't forward-visible, unlike procs/composites

**Fix:** two changes, since forward-visibility for bindings has both a name-resolution half and a type-checking half. (1) `check/resolve.rs`'s `Resolve::resolve` now pre-scans each module's top-level items for `ProgramItem::Binding` before walking anything, pre-allocating a `BindId` and inserting it into the rib immediately, so a `let` declared later in the file is already in scope when an earlier proc references it (`walk_bind` now looks up the pre-allocated id instead of allocating a fresh one). (2) `check/typechecker.rs`'s `check_module` splits its single pass into two: all `ProgramItem::Binding`s are type-checked first (defining their `BindDef` types), then everything else — otherwise a proc referencing a later binding would resolve the *name* fine but still panic looking up its *type* (the same underlying `IdVec` "never assigned" panic as §3.2, just via ordering instead of a type error). Regression test: `check::resolve::tests::top_level_binding_is_forward_visible`.

`env/declare.rs` (no `ProgramItem::Binding` arm), `check/resolve.rs:41-90,158-176,304-338`. Procs/composites/routes get two-phase resolution via `declare()`; top-level `let` bindings don't — they're only inserted into scope as `Resolve::resolve` walks items in source order. Confirmed live: a proc referencing a device declared *later* in the same file fails to resolve (`cannot find \`t\` in this scope`), while the reverse order works. Every existing fixture happens to declare devices before use, which is why this has gone unnoticed — and the error message gives no hint that order is the actual cause.

### 2.4 [FIXED 2026-07-22] BUG — `ImportKind::Selected` not enforced for type imports (confirms `RAIL_LANGUAGE.md`'s lead)

**Fix:** `lookup_type_path`'s `Selected(names)` arm now gates the lookup on `names.contains(&name)`, mirroring the already-correct pattern in `resolve_proc`'s `Selected` handling. Regression test: `check::namespace::tests::selected_type_import_does_not_leak_other_types`.

`check/namespace.rs:165-169`. The `Selected(_names)` arm never consults `_names` — behavior is identical to `Wildcard`. Confirmed live with a two-module repro: importing only `Selected` from a helper module still allows referencing `NotSelected` with zero diagnostic.

### 2.5 [FIXED 2026-07-22] BUG — `Visibility::Private` on procs is effectively unenforced

**Fix:** both holes closed in `resolve_proc` (`check/namespace.rs`). Wildcard-import branch now checks `lookup_proc_visibility` after a successful lookup and rejects `Private`. The multi-segment (qualified-path) branch, for the direct 2-segment case (`module::proc()`), now resolves+checks visibility explicitly at that call site instead of blindly recursing into the target module's own single-segment branch (which can't distinguish "genuinely local, same-module call" — where `Private` is fine — from "reached via an external qualified path" — where it isn't). Depended on §2.11 landing first, since that bug could otherwise mask some of the same qualified-path test cases by resolving to a local instead of ever reaching this code. Regression tests: `check::namespace::tests::wildcard_import_does_not_expose_private_proc`, `qualified_path_does_not_expose_private_proc`.

`check/namespace.rs:75-139`, `env/imports.rs:44-67`. Two independent holes, both confirmed live:
- Wildcard imports (`import helper::*`) never check visibility at all — a private proc is callable.
- Selected imports' privacy check only fires at the literal selected names, at import-declaration time — a **qualified path** (`helper::private_proc()`) bypasses it entirely, because the qualified-resolution branch discards import-kind information when it recurses.

Net effect: nothing currently prevents calling a private proc from another module, through either import style, as long as *some* import of that module exists.

### 2.6 [FIXED 2026-07-22] Anti-pattern — qualified path resolution is transitive; unqualified wildcard resolution isn't

**Fix:** `resolve_through_module`'s `ModuleKind::File` branch (`namespace.rs`) no longer recurses into the target file's own `resolve_proc`/imports when more path segments remain — it now returns `None`, matching single-segment resolution's already-correct non-transitive behavior. `ModuleKind::Folder`'s recursion (§2.13, arbitrary-depth folder nesting — a directory of `.rail` files, not an import re-export chain) is unrelated and untouched. Regression test: `namespace::tests::qualified_path_through_file_import_is_not_transitive` (A imports B, B imports C; `b::c::baz()` from A must not resolve).

`check/namespace.rs:93-98` vs `:109-138`. Single-segment wildcard/selected resolution only saw names a module declares *directly*; multi-segment qualified resolution recursed arbitrarily deep through the target's own imports. The more "restricted"-looking syntax (`a::b::c::proc()`) was actually the one with zero access control (compounds §2.5).

### 2.7 GAP (confirmed with certainty) — `stdlib.rs` prelude injection is entirely dead code

Repo-wide grep for `PRELUDE_SOURCE`/`TURNOUT_SOURCE`/etc. outside their own definitions: zero hits. `Env::build` never touches `stdlib.rs` at all — built-in devices come entirely from the hardcoded `DEVICE_TYPES` table in `builtins.rs`. This is total absence, not partial wiring; `stdlib.rs`'s doc comment and `CLAUDE.md`'s description of prelude injection are both stale.

### 2.8 [FIXED 2026-07-22] Minor anti-pattern — dead "shadowing not allowed" branch

**Fix:** the dead guard removed from `register_builtins()`. Real builtin-vs-user collision detection is unaffected — it already lives correctly in `declare()`'s `ProgramItem::Composite` arm. Separately investigated whether `let`-vs-`let` shadowing (a different mechanism, `RibStack` in `rib.rs`) should be disallowed: decided to keep it permitted by design (matches Rust's own shadowing behavior, and disallowing it would need new diagnostic infrastructure disproportionate to this cleanup) — documented explicitly in `RAIL_LANGUAGE.md` §3.3, closing the "no stated intent" gap.

`env/builtins.rs:136-139`. The `if module.namespace.lookup_type(name).is_some() { continue; }` guard was unreachable for its stated purpose, since `register_builtins()` runs before any user declarations exist. Actual shadow-prevention happens later in `declare()`, which is where §2.1's panic originates.

### 2.9 [FIXED 2026-07-22] GAP — import re-exports are non-transitive, undocumented

**Fix:** same code change as §2.6 makes this genuinely, always non-transitive (previously it was "non-transitive for single-segment resolution, transitive for qualified paths" — an inconsistency, not a settled design). Documented explicitly in `RAIL_SYNTAX.md` §4.1 (Import): importing a file exposes only that file's own items, never what it itself imported; folder-nesting is the one (unrelated) exception that legitimately descends to arbitrary depth.

`check/namespace.rs:93-98`. Likely intentional, but nothing documented or tested the boundary — a "diamond" re-export silently didn't work and could have been mistaken for a bug.

### Follow-up pass — `rib.rs` internals, and root-causing §2.1/§2.2

### 2.10 [FIXED 2026-07-22] BUG (crash, confirmed) — any duplicate top-level name (not just startup/builtin collisions) is a systemic crash

**Fix:** `FileModule` (`semantic/check/module_tree.rs`) gained a `duplicate_items: HashSet<usize>` field — positional (indexed into `program.items`) rather than `NodeId`-keyed, since `ProgramItem::Startup`'s payload (`&Block`) has no `NodeId` of its own, and positional indexing is the one identity uniform across all five duplicatable variants. `declare()` now inserts the duplicate item's index into this set at the exact point it already emits the "duplicate ..." diagnostic; `define()` now skips any index present in the set before processing it. The `Startup` arm in `declare()` also gained a duplicate check + diagnostic — previously it silently overwrote `module.startup_proc` on a second `startup {}` block with **no diagnostic at all**, a related gap not previously itemized. Regression tests (`semantic::env::declare::tests`): `duplicate_proc_name_does_not_crash`, `duplicate_startup_block_does_not_crash`, `composite_named_after_builtin_device_does_not_crash` — run and passing in both debug and `--release` profiles, confirming both the debug-panic and release-mode silent-corruption paths are closed.

**Related discovery while verifying the release-mode path:** `core/id_vec.rs`'s `Slot::fill`/`filled()` used `if cfg!(debug_assertions) { self.assigned }` — a runtime `if`, still type-checked in every build profile — to access `assigned`, a field that's actually behind `#[cfg(debug_assertions)]` on the struct itself. This meant **`cargo build --release` for loco-core has never compiled**, in any state of this codebase, independent of this session's changes (confirmed via `git stash` against the pre-session commit). Fixed by using proper `#[cfg(debug_assertions)]`/`#[cfg(not(debug_assertions))]` attributes on two separate `filled()` impls instead, matching how the struct field itself is already correctly gated. Not previously itemized anywhere in this review — added here since it was found investigating §2.10.

Original finding, tracing §2.1 and §2.2 to their root: `declare()` (lines 34-96) correctly detects a duplicate `composite`/`proc`/`route`/`automation` name and emits a diagnostic — but leaves the *first* declaration's namespace entry and `Id` untouched, never marking the duplicate item as "skip me." `define()` (lines 102-149) then unconditionally iterates **every** `ProgramItem` in source order, including duplicates, looks up the name (which still resolves — to the first item's `Id`), and calls `store.define_proc`/`define_comp` on that same `Id` a second time. The double-assignment guard in `IdVec::assign` is `#[cfg(debug_assertions)]`-only.

Confirmed with two more repros beyond the original two: two identically-named top-level `proc foo()`s in one file panics (`IdVec::assign: slot N already assigned`) *despite* `declare()` having already pushed a correct "duplicate proc `foo`" diagnostic — the diagnostic is generated and then the pipeline crashes before it can ever be returned to the caller. Same for a duplicate non-builtin composite name.

**This means §2.1 and §2.2 are two symptoms of one gap, not two separate bugs**: `Env::build` never checks `diags.is_empty()` between the `declare()` and `define()` passes (only once, at the very end, after `Resolve::resolve` has also already run) — so *any* top-level duplicate name in a Rail file crashes in debug / silently corrupts (last-definition-wins) in release, not merely the two specific cases originally found. **Fix direction:** either track a set of node-ids flagged as duplicates during `declare()` and skip them in `define()`, or short-circuit to bail out after `declare()` if `diags` is non-empty.

### 2.11 [FIXED 2026-07-22] BUG — qualified-path resolution ignores all but the first path segment when a local binding shadows it

**Fix:** exactly the suggested fix direction — the rib-lookup fast path in `resolve_path` is now gated on `path.segments.len() == 1`. Regression test: `check::resolve::tests::qualified_path_not_shadowed_by_same_named_local_binding`.

`check/resolve.rs:304-338`, `resolve_path`. Step 1 ("check rib stack") only inspects `path.segments[0].name` — if *any* local binding (param, `let`, or the synthetic `loco` implicitly bound into every proc/route/automation/startup body, per `RAIL_LANGUAGE.md` §3.3) shares a name with a path's first segment, the whole path resolves to that single local binding and returns immediately, silently discarding every remaining segment — the namespace/qualified-path branch is never reached. Confirmed live: `let helper = 5; let y = helper::bar();` (with `helper` also a legitimately imported module) resolves `helper::bar()` as if it were just the local `Int` variable — `Env::build` succeeds with zero diagnostics. It's caught one stage later at type-checking as a misleading `NotCallable { found: Int }` error that gives no hint the real cause is a shadowing/path-resolution bug. Given `loco` is auto-bound into every body, this is a live hazard for the very plausible case of a module or import named `loco`, `sensor`, etc. **Fix direction:** only take the rib-lookup fast path when `path.segments.len() == 1`.

### 2.12 GAP — multi-segment/qualified *type* paths are entirely unimplemented

`check/namespace.rs`, `lookup_type_path`'s `segments.len() > 1` branch is a literal stub (`// Multi-segment type resolution would go here (future); None`). This is more basic than §2.4 (which is about single-segment `Selected` imports leaking wildcard visibility) — **any** qualified type reference (`x: other_module::SomeComposite`) fails today, regardless of import kind. Not found in `GAP_REGISTER.md` — worth adding.

### 2.13 [FIXED 2026-07-22] BUG — folder imports can never support qualified proc calls into their contents

**Fix:** `Namespace.imports` (`check/namespace.rs`) now carries the import's bound name alongside its `ImportKind` (`HashMap<ModuleId, (Spur, ImportKind)>`, was `HashMap<ModuleId, ImportKind>`), populated by `resolve_imports` (`env/imports.rs`) using the last path segment of the `import` statement. `resolve_proc`'s multi-segment branch now matches on this bound name first, then delegates to a new recursive helper, `resolve_through_module`, which handles both module kinds: for `ModuleKind::File`, it bottoms out directly (checking `Visibility::Private` the same way the original single-segment logic did) or recurses through the file's own imports for re-export chains; for `ModuleKind::Folder`, it peels one more path segment via `children` and recurses. Each recursion step consumes exactly one path segment, so it terminates at arbitrary folder-nesting depth — `sub::helper::bar()` and `sub::deeper::helper::bar()` both now resolve. Regression test: `qualified_call_through_folder_import_resolves` (`check/namespace.rs`).

Original finding: `check/namespace.rs`, `resolve_proc`'s multi-segment branch filtered imports with `let ModuleKind::File(imported) = &modules[*imported_id] else { continue; }` — an import that resolved to a **Folder** module (e.g. `import sub` where `sub/` is a directory of `.rail` files — `env/imports.rs` happily resolves this with no error) was silently skipped by every qualified lookup through it. Confirmed live: `import sub` (folder) + `sub/helper.rail` with `pub proc bar()`, referenced as `sub::helper::bar()` → failed with `"cannot find \`sub\` in this scope"`, even though `sub` was genuinely imported and `bar` was `pub`. No project layout that grouped `.rail` files into subdirectories could use qualified calls into them.

### 2.14 [FIXED 2026-07-22] Anti-pattern — qualified-path module matching is by file-stem string equality, not resolved `ModuleId`

**Fix:** `insert_import` (`check/namespace.rs`) now detects the collision instead of silently overwriting via `HashMap::insert`: it scans `self.imports` for an existing entry bound to the same `name` under a *different* `ModuleId` and, if found, returns `Some(existing_module_id)` instead of inserting — re-binding the same `ModuleId` under the same name is not a collision and still succeeds silently. `env/imports.rs`'s `resolve_imports` (the only call site) checks this return value and emits a diagnostic via the existing `emit_span` helper (same pattern already used for "is private and cannot be imported" / "module not found in import path" in that file) — no new `Diagnostic`/`CompileError` variant needed, since this is a name-resolution-stage error, same category as those. Regression test: `duplicate_import_binding_name_rejected` (`check/namespace.rs`) — two files in different subdirectories (`a/sub.rail`, `b/sub.rail`) both imported as `sub` now produce a clean diagnostic instead of a `HashMap`-iteration-order-dependent silent pick.

Original finding: `check/namespace.rs:108-124`. Matching looped over `self.imports: HashMap<ModuleId, ImportKind>` in unspecified hash order, comparing the *string* module name against each import's file stem — rather than re-resolving through the folder tree the way import-time resolution does. If two different files sharing a stem (e.g. two `helper.rail` in different subdirectories) were both wildcard-imported into one module, which one a qualified call resolved to depended on `HashMap` iteration order. Lower confidence than §2.10-2.13 (not empirically reproduced at the time — HashMap ordering isn't reliably forceable from a test), but the code path was real.

### 2.15 Anti-pattern — `RibStack::insert`/`insert_synthetic` silently no-op on an empty stack

`check/rib.rs:58-68`. `if let Some(rib) = self.stack.last_mut() { rib.insert(...) }` silently drops the binding if called before any rib is pushed, rather than panicking/erroring. Every current call site in `resolve.rs` always pushes a rib first, so this isn't reachable today — but it's a footgun for a future contributor adding a new binding-insertion call site.

### Open questions
- §2.10 (was §2.1/§2.2): should duplicate/colliding top-level names be a clean diagnostic-then-skip, or is some other recovery intended? Either way, the current "diagnose but still crash" behavior needs the `define()` gate described above regardless of policy.
- §2.5: is `Visibility::Private` meant to be enforced yet, or is it aspirational (like `#[intrinsic]` and `stdlib.rs`)? If aspirational, it should be documented as such rather than half-implemented.
- §2.13: [RESOLVED 2026-07-22] answered by implementation — folder-level `import` now recursively exposes qualified calls into its contents (`sub::helper::bar()`), to arbitrary nesting depth.

---

## 3. Type Checker & HIR Construction

**Files covered:** `typechecker.rs`, `builder.rs`, `ctx.rs`, `store.rs`, `resolve.rs`, `namespace.rs`, `builtins.rs`, `error.rs`, `codegen/lower/expr.rs` (cross-check), `optimizer/passes/const_fold.rs` (cross-check), `semantic/ir/{ty,program,value}.rs`, `core/id_vec.rs`.
**Not reached:** `rib.rs` internals, `env/{define,declare}.rs` internals, `optimizer/passes/{specialize,dce,inline}.rs` internals, `codegen/render/*`, parser combinators.

### 3.1 [FIXED 2026-07-22] BUG — reachable panic: condition method used outside `if` position

**Fix:** rejected at type-check time instead of panicking at lowering. Added `CompileErrorKind::ConditionOutsideIf` (`error.rs`). `typechecker.rs`'s `infer_block` now checks the inferred type at its two statement-level sinks — `Stmt::Expr` and `Stmt::Binding` — and errors if it's `Ty::Condition`; `check_binding` (top-level `let`) gets the same check. `infer_binary`'s `Eq`/`Ne` handling also gained a check (see §3.3 note below) since `Ty::Condition == Ty::Condition` was a *separate*, worse silent leak (zero errors, not just a confusing one). `infer_if`'s own `cond`/`then`/`else_` handling is untouched — `cond` remains the one legitimate sink, and nested if-as-expression composition through `then`/`else_` still works since `Ty::Condition` passes through blocks/nested-ifs transparently until it terminates at one of the two guarded sinks or the `if`-cond exemption — no separate handling needed for nesting. Traced concretely: the panic in this bug always fired at the `let`/statement line itself (since `HirStmt::Binding`/`HirStmt::Expr` unconditionally lower their expression regardless of downstream use), never at a later `if` — so guarding just these two sinks is fully sufficient, closing the `unreachable!()` in `codegen/lower/expr.rs` for good (see §5.4). Regression tests (`typechecker.rs`): `condition_method_in_let_binding_rejected`, `condition_method_as_bare_statement_rejected`, `condition_method_in_binary_op_rejected`; `if_with_condition_method` (pre-existing) confirms the one legitimate use is still accepted.

### 3.2 [FIXED 2026-07-22] BUG — reachable panic: referencing a binding whose initializer type-errored

**Fix:** `check_binding` and `infer_block`'s `Stmt::Binding` arm (`typechecker.rs`) now call `ctx.define_bind` unconditionally, storing `Ty::Error` when the initializer type-errored, instead of skipping the call and leaving the slot empty. This matches `Ty::Error`'s established role elsewhere in this file as the "stop the cascade, keep going" sentinel — a later reference now resolves to `Ty::Error` (no panic, no second diagnostic) instead of hitting `IdVec::get`'s "was never assigned" panic. `try_bind`/`store.bind()`/`IdVec::get` were deliberately left untouched — their panic-on-empty-slot behavior remains a valid invariant check for a genuinely different bug class (forgetting to call `define_bind` at all). Regression test: `reference_to_error_typed_binding_does_not_panic`.

Original finding: `resolve.rs:239-244` allocates a `BindId` for every `let` during name resolution, before type-checking. `typechecker.rs:146-154,417-420` only calls `ctx.define_bind` if the initializer's type isn't `Ty::Error`. A later reference to that binding calls `ctx.try_bind` → `store.bind()` → `IdVec::get`, which panics ("was never assigned"). Repro:
```rail
proc f() {
    let x = 1.foo;   // FieldAccessOnNonComposite -> Ty::Error, x's slot never assigned
    x + 1;           // panics
}
```

### 3.3 [FIXED 2026-07-22] BUG — duplicate diagnostics for one binary expression when both operands share a disqualifying type

**Fix:** `infer_binary`'s `Add|Sub`, `Lt|Gt|Le|Ge`, and `And|Or` fallback arms (`typechecker.rs`) each independently tested and pushed a separate `BinaryOpType` error per operand side — generalized to the `Eq|Ne` arm's already-correct shape (one condition, one push): `Add|Sub` collapsed its two-way branch (mismatched-types push vs. both-individually-wrong push) into a single "any non-error pair reaching this fallback is one error" check; `Lt|Gt|Le|Ge` likewise. For `And|Or`, additionally added the same `Condition`-escape short-circuit the `Eq|Ne` arm already has — the review's literal repro, `s1.is_red() and s2.is_green()`, is two `Condition`-typed operands (same misuse class as `Eq`/`Ne` on `Condition`), so it now gets the specific `ConditionOutsideIf` diagnostic instead of a generic doubled `BinaryOpType`. No new `CompileErrorKind` variant — `BinaryOpType{op,lhs,rhs}` already names both concrete types, sufficient without a bespoke per-arm message. (The pre-existing `{op:?}`/`{lhs:?}`/`{rhs:?}` Debug-formatting in `Display for CompileErrorKind` is a separate, crate-wide inconsistency affecting most variants — left out of scope.) Regression tests: `binary_op_add_both_sides_wrong_produces_one_error`, `binary_op_comparison_both_sides_wrong_produces_one_error`, `binary_op_and_or_condition_operands_rejected`.

Original finding: `typechecker.rs`'s `infer_binary` fallback arms (lines ~336-372) checked `lhs` and `rhs` independently, pushing a separate `BinaryOpType` error per side. `s1.is_red() and s2.is_green()` (Rail uses `and`/`or` keywords, not `&&`/`||`) produced **two** identical "cannot be applied to types `Condition` and `Condition`" errors instead of one, and neither explained that `Bool` specifically was required.

### 3.4 [FIXED 2026-07-22] Anti-pattern bordering on bug — device method names hand-duplicated across three tables with no consistency check

**Fix:** added `every_device_type_method_name_has_a_device_method` (`env/builtins.rs`), which iterates every method name in `DEVICE_TYPES` and asserts `DeviceMethod::from_name` has a matching arm, with a failure message pointing at the exact silent-drop-then-panic failure mode described below. This won't catch a name added to `codegen/lower/expr.rs`'s match arms but missing from the other two tables (the third leg of the triangle) — a genuine reverse-direction test would need its own hand-maintained name list, which defeats the purpose — but it does catch the specific, previously-undetected failure class this finding described (`DEVICE_TYPES` and `DeviceMethod::from_name` drifting apart), turning a three-files-removed crash into a same-PR test failure for that case. All 18 current names pass.

Original finding: `env/builtins.rs:25-77` (`DEVICE_TYPES`), `semantic/ir/ty.rs:178-200` (`DeviceMethod::from_name`), `codegen/lower/expr.rs:187-312` (lowering match arms) must all agree by hand. A name present in the first table but missing from the second was silently skipped by `infer_method_call` (no `ResolvedKind` inserted, no error) and later panicked in `HirBuilder::build_expr_kind:381` (`panic!("MethodCall must resolve to MethodCall or DeviceMethodCall")`). All 18 current names lined up, so this wasn't live — but it was one unreviewed edit away from a three-files-removed crash. (§3.1 was this same failure mode, already realized via the third table.)

**Addendum [2026-07-22]: the "third leg" this test explicitly declined to close is now closed structurally, not just by a partial test.** `DeviceMethod` (the table-2 leg) and `IntrinsicCall` (the table-3 leg, formerly a hand-written 20-variant enum that had to mirror `DeviceMethod` name-for-name) are now both generated from one `macro_rules!` table in a new `semantic/ir/device_method.rs` — the two can't drift apart because there's only one place either is written down. The `DeviceMethod → IntrinsicCall` construction match that used to be the actual 20-arm hand-duplicated bridge (`builder.rs`, previously the concrete mechanism by which this bug could occur) is now a single generic call (`IntrinsicCall::from_method(...)`). Separately, `codegen/lower/expr.rs`'s `lower_intrinsic_call` — the consumer that used to silently swallow unhandled variants via a trailing `_ => unreachable!(...)` wildcard — now spells out all 20 `DeviceMethod`-derived variants explicitly with no wildcard, so a 21st device method added without updating that match is a **compile error** (non-exhaustive match), not a silent gap surfacing as a runtime panic. Together this means the failure mode this finding described (a name landing in one table but not another) can no longer happen for the `DeviceMethod`/`IntrinsicCall`/lowering leg of the triangle — only `DEVICE_TYPES`'s own leg remains a distinct, hand-maintained table (by necessity — it's organized by device type/fields, a genuinely different shape), still guarded by the original `every_device_type_method_name_has_a_device_method` test.

### 3.5 [FIXED 2026-07-22] Anti-pattern — type-level acceptance guaranteed to fail two stages later with a worse error

**Fix:** added `Ty::is_comparable()` (`semantic/ir/ty.rs`), returning `true` only for `Int|Float|Bool|String|Char` — the types with actual `Eq`/`Ne` support somewhere downstream (neither `const_fold_binary` nor `lower_expr` has an arm for `Composite`/`Proc`/`Device`, so accepting them at type-check time only deferred the failure to a less clear `UnlowerableExpression` at codegen). Wired into `infer_binary`'s `Eq|Ne` arms (built on top of §3.3's now-deduplicated fallback): the fast-path guard's `l != Ty::Condition` was replaced outright with `l.is_comparable()` (which already excludes `Condition`, so this is a straight swap); the fallback's mismatch check gained an `|| !l.is_comparable()` clause, which is what actually catches `Device(id) == Device(id)` — same `Id`, so the old `l != r` check alone never fired for it, since that's the exact bug. Reuses `BinaryOpType`, no new variant (same reasoning as §3.3). Regression tests: `device_equality_rejected_at_type_check`, `composite_equality_rejected_at_type_check` (`typechecker.rs`) — confirmed via exploration that two separate `new signal {}` bindings share one `Ty::Device(id)` (`Id<DeviceDef>` is allocated once per type name in `register_builtins`, not per instance), so comparing two distinct device bindings genuinely exercises the fast-path fix rather than trivially comparing a binding to itself.

Original finding: `infer_binary`'s `Eq`/`Ne` arm accepted `Ty::Device == Ty::Device` / `Ty::Composite == Ty::Composite`, but neither `const_fold_binary` nor `lower_expr` had an arm for comparing devices/composites — `d1 == d2` type-checked cleanly, then died at lowering with a generic `UnlowerableExpression` instead of being rejected up front with a clear message.

### 3.6 Dead `CompileErrorKind` variants
`TypeMismatch` is never constructed by the type checker (only in a `compile.rs` test); `BindingTypeAnnotationMismatch` is never constructed anywhere, implying a `let x: Type = ...` annotation-check was never built (the grammar has no such annotation slot).

### Ruled out
- `compile.rs`'s `TcSnapshot`/`Env` borrow-splitting across pipeline stages is sound.
- No non-exhaustive `match` over `Ty` found in the reviewed files — Rust's exhaustiveness checking already guards this.

### Open question
Whether a `let ok = sensor.is_active(); if ok { ... }` (a `BindRef` to a condition value used later) hits the same panic as §3.1 or degrades to a `LowerError` wasn't fully traced — worth confirming directly.

---

## 4. Optimizer Passes & HW Allocation

*(User-flagged as highest priority — "a lot of issues with current passes.")*

**Files covered:** `optimizer/{driver,mod}.rs`, `optimizer/passes/{const_fold,specialize,inline,dce,allocate}.rs`, `codegen/hw/{allocator,config}.rs`, `compile.rs` stages 4-5; follow-up pass added a full read of `codegen/lower/{expr,sequence}.rs` and `codegen/hw/{mod,config}.rs`.
**Not reached:** none of significance — the follow-up pass closed the remaining gaps.

### 4.1 [FIXED 2026-07-22] BUG (severe) — DCE computes liveness in the wrong direction

**Fix:** `dce_block` now walks `block.stmts` in reverse to accumulate liveness (the terminator is still processed first, correctly, since it's last in execution order) — a binding's uses, which always occur later in source order, are now seen before the binding itself is judged live/dead. The `IntrinsicCall` arm now uses `IntrinsicCall::for_each_child` (from the prior session's device-method consolidation) to recurse into its operands, always marking them live regardless of the call's own `used` flag (an intrinsic call standing alone as a statement is visited with `used = false`, but its operands are still genuinely needed). New tests in `dce.rs` (previously zero): a binding used only by a later statement survives, a binding used only as an `IntrinsicCall` operand survives, a genuinely dead binding is still removed, liveness propagates through a nested block's tail.

With those two fixed, the deeper gap this review originally surfaced — `let s = spd + 1; loco1.forward(s);` being unlowerable, since `spd` is a proc parameter never resolved to a constant — turned out **not to need real inlining** after all. Two more issues were found and fixed to close it fully: (1) `specialize.rs`'s `expr_compute_keys` generated a fresh `MonoKey` for *every* call, including zero-arg calls — and since a specialized call's args are always rewritten to `[]`, this meant every already-specialized call site kept re-specializing itself every optimizer iteration, forever (previously invisible, masked by §4.7's 20-iteration cap). Fixed by skipping zero-arg calls in key computation (nothing to specialize on). (2) Once specialization correctly substitutes `spd → Const(10)` and iterates to a fixed point, the original *un-specialized* generic `drive` proc is left orphaned in `proc_bodies` with no callers — but `lower_all_procs` still lowers every proc unconditionally, so this dead generic body (with its unresolved `spd`/`s`) still failed to lower even though nothing calls it. Fixed by adding proc-level dead-code removal to `dce::apply` (`remove_dead_procs`), which sweeps for reachability from `startup`/event handlers/any surviving `Call`/`Launch`/`Fork`/`Send` and drops the rest — needed a new `IdMap::remove`. End-to-end regression test: `compile::tests::compile_let_bound_intrinsic_arg_from_specialized_param`, asserting the fully-folded `XFWD(3, 11)` in the rendered output.

`optimizer/passes/dce.rs:20-51` (`dce_block`), `:77-131` (`dce_expr`). Liveness is inherently a backward analysis (a use marks a binding live for everything *before* it), but `dce_block` processes the terminator first, then statements in **forward** order — so an early binding is checked against `live` before any later use has populated it. This is compounded by `IntrinsicCall`'s arm (`dce.rs:99`, `_ => false`) never recursing into its operands at all (unlike the `Call` arm right above it), so a binding used only as an intrinsic-call argument is never marked live regardless of statement order. The wrong-direction liveness bug is real and should still be fixed.

**Resolution (follow-up pass, empirically confirmed):** the originally-feared "dangling `BindRef`" outcome does **not** happen — DCE only ever removes entries from `HirBlock::stmts`, never from the `IdVec<HirExpr>` a `BindRef` actually indexes through, and downstream lowering (`eval_int_i64` in `codegen/lower/expr.rs:321-326`) only resolves a `BindRef` via `Const`-folding or a device bind-map — it has no way to dereference a "deleted" binding that would crash. Constructing the exact post-DCE HIR shape and calling `lower_to_exrail` returns a clean `Err(LowerError { kind: FieldError, .. })`, which `compile.rs` correctly propagates as a compile failure — no panic, no silent wrong output.

The real, broader issue underneath: `eval_int_i64` and the parallel device-ID resolution helpers can only resolve a literal `Const` or a device-instance `BindRef` — **any non-constant `let`-bound integer used as an intrinsic argument is unlowerable today, independent of DCE.** (E.g. the `let s = spd + 1; loco1.set_speed(s);` repro fails identically whether or not DCE deletes `s`'s binding — `s` depends on proc parameter `spd`, which const-fold can never have a value for, so it was never lowerable in the first place.) DCE running actually removes one *extra* duplicate error, it doesn't introduce new breakage. **Verdict: not a crash, but confirms a separate, broader lowering gap** (see §4.2 for the mechanism — proc parameters, including device ones, never propagate into lowering without real inlining/specialization).

### 4.2 [FIXED 2026-07-22] [UPDATE — resolved, upgraded to live/severe] BUG — `optimizer/passes/inline.rs` is a stub wired in as if real, and this is a live silent-miscompile, not just latent

**Fix:** `specialize.rs`'s `expr_compute_keys`/`find_specialization` now resolve a `BindRef` call argument to its `Value` when the binding is a top-level device declaration (looked up via `init_bodies`, same pattern `read_loco_id`/`read_vpin` already use), not just literal `Const`. Device identity is static, so it's just as specializable as a literal — calls with device-typed arguments (`launch`/`fork`/`send` targets, or any `proc f(l: loco)`) now get a distinct specialized proc per distinct device, instead of silently defaulting to id 1. `inline.rs` itself remains an unused stub — this was fixed at the specialization layer, not by implementing real inlining. Regression test: `optimizer::passes::specialize::tests::device_typed_call_args_specialize_per_binding`.

`inline.rs:4-6`: `pub fn apply(_: &mut HirProgram) -> bool { false }`. Wired into both `driver.rs` and `passes/mod.rs::run_all` as a full pass; its module doc still claims it "replaces call sites with callee bodies when profitable."

**Resolution (follow-up pass, empirically confirmed):** the original review's circumstantial read ("probably fine, calls don't seem to need inlining") does not hold. Traced the full chain: `const_fold.rs` deliberately never folds a device-typed `BindRef` into `Const` (device identity must survive to lowering); `specialize.rs`'s `expr_compute_keys` only specializes a call when **every** argument is `Const` — so any call passing a device argument (always a `BindRef`) is never specialized, and with `inline` doing nothing, there is no other mechanism to bind a callee's device parameter to the caller's actual argument. The callee is lowered exactly once, generically, with its parameter's `BindId` never present in any of the `bind_turnout_map`/`bind_signal_map`/`bind_loco_map`/`bind_sensor_map` tables (populated *exclusively* from top-level device declarations in `init_bodies`, never from proc parameters). `codegen/lower/ctx.rs`'s `read_loco_id`/`read_turnout_id`/`read_signal_id` then resolve a miss via `.get(bind_id).copied().unwrap_or_else(|| XxxId::new_checked(1))` — **with no error pushed**. Empirically confirmed: a proc `set(loco1: Loco) { loco1.stop(); }` whose parameter is never a top-level device declaration compiles successfully, and the lowered command always carries `LocoId(1)` regardless of which locomotive was actually passed in.

**Verdict: this is a live bug today**, not merely latent — correctness of any call to a proc with a device-typed parameter genuinely depends on real inlining (or equivalent argument substitution) happening, and since it never does, the compiler silently generates EXRAIL that controls the wrong device, with zero diagnostic. Worse than a panic, since it compiles and ships wrong hardware behavior. Calls whose arguments are all literal constants (`Int`, etc.) are unaffected — only device-typed parameters are broken.

### 4.3 [FIXED 2026-07-22] BUG (confirmed) — HW allocation errors never gate the pipeline, and two failure classes behave inconsistently

**Fix:** `compile.rs` now checks `!allocation.errors.is_empty()` right after constructing `allocation`, before Stage 5 (optimizer) runs, returning `PipelineError::LowerErrors` wrapping each message as `LowerErrorKind::AllocationFailed` — the same variant already used for the device-pin case, so no new error type was needed. This also fixes the "precise message discarded" half: a device-pin failure's specific message now reaches the caller directly instead of being silently replaced by the generic downstream `UnallocatedPin` message. Regression test: `compile::tests::compile_fails_on_board_allocation_error`.

`compile.rs:186-192` never checks `allocate_result.errors.is_empty()`, despite `allocate.rs`'s own doc comment mandating a hard error ("per D-02"). Tracing both error sources to their actual fate:
- **Device-pin allocation failures** *do* eventually abort the pipeline — but only because the unassigned `Value::UnallocatedPin` placeholder survives into lowering and trips a second, unrelated check there (`LowerErrorKind::UnallocatedPin`). This works, but **discards the original precise diagnostic** ("no board with compatible DigitalOut pins available") in favor of a generic "device pin was never assigned a VPIN" message.
- **Board-level allocation failures** (duplicate I2C address, out-of-range address, VPIN overflow) have no such secondary safety net — a board that fails allocation is just dropped from the list, and if no device happens to need one of its pins, **`Session::compile` returns `Ok(...)` with a silently-misconfigured hardware setup** and zero indication to the caller.

### 4.4 [FIXED 2026-07-22] GAP (confirmed) — shared `for_children_mut` visitor is missing a `Block` arm; one of its four callers doesn't compensate

**Fix:** the shared `for_children`/`for_children_mut` visitors are intentionally left alone (most callers need custom nested-block handling; implicit recursion there would break them, not fix anything). Fixed the one non-compensating caller instead — `allocate.rs`'s `walk_init_body` now has its own explicit `HirExprKind::Block` handling (a new `walk_init_block` helper), mirroring the pattern the other three callers (`const_fold.rs`, `specialize.rs` ×2) already use. No `Block` expression can actually appear inside an `InitBody` tree under the current grammar, so this is a consistency fix rather than a fix for an observed crash — added defensively so this caller no longer silently assumes coverage it wasn't getting. Regression test: `optimizer::passes::allocate::tests::allocate_finds_device_nested_in_block_tail`.

`semantic/ir/program.rs`: the immutable `for_children` has an explicit `Block` arm; the mutable `for_children_mut` falls through to a catch-all no-op for blocks. Three of four callers (`const_fold.rs`, `specialize.rs` ×2) have their own explicit `Block` handling alongside the shared call, compensating for the gap — but `allocate.rs`'s `walk_init_body` did not. A device `MakeComposite` nested inside a block-form `if`/block expression (reachable, since `FieldValue::Expr` allows arbitrary expressions) was silently never visited for pin allocation, surfacing later only as the generic `UnallocatedPin` error from §4.3, having lost which device/why.

### 4.5 [FIXED 2026-07-22] Anti-pattern — dead, unbounded-loop entry point

**Fix:** deleted — `driver.rs::optimize`'s cap was removed as part of §4.7, making it structurally identical to this dead duplicate, so the duplicate was removed rather than kept alongside it.

`optimizer/passes/mod.rs::run_all` mirrored `driver.rs::optimize`'s 4-pass loop but had no iteration cap (driver.rs capped at 20). Zero call sites anywhere in the crate — dead code, but if ever wired up it had no non-termination protection.

### 4.6 Anti-pattern — silent `u8` truncation in board address counting

`codegen/hw/allocator.rs:139`: `if (available.len() as u8) < actual_count`. For a board type spanning the full `u8` address range (0-255), `available.len()` is 256, which truncates to `0u8` — producing a spurious "not enough free addresses" error even when the entire range is free.

### 4.6b [FIXED 2026-07-22] BUG (severe, new — follow-up pass) — VPIN-overflow handling silently double-allocates every subsequent board

**Fix:** both sites now `break` (via labeled loops, `'phase1`/`'phase2`) out of the *entire* allocation pass on overflow, not just skip the one board — stopping across all remaining instances/board types, not only the current one, since VPIN space exhaustion has no valid range left for anyone. **Caveat found while writing the regression test: this exact overflow condition is very likely unreachable today** given `HardwareConfig`'s u8-bounded fields — `address_range` spans at most 256 distinct addresses and `pins.count`/`BoardInstance.count` are `u8` (max 255), so the largest possible allocation is 256×255=65280 vpins, which never crosses `u16::MAX` (65535). The fix is still correct defensive code (protects against any future widening of those field types), but the regression test (`codegen::hw::allocator::tests::max_realistic_allocation_has_no_overlapping_vpin_ranges`) can only exercise the boundary just below overflow, confirming the fix doesn't false-positive there — not the actual overflow branch, which remains untested because it can't be triggered through valid config values.

`codegen/hw/allocator.rs:118-121,159-162`. On `next_vpin.checked_add(...)` overflow, the code pushes an error string but **doesn't `continue`/`break`** — `next_vpin` is left unchanged, so the loop proceeds to the next board and assigns it the **same stale `vpin_offset`** as the previous board (and every board after that, since `next_vpin` never advances again once maxed out). Once VPIN space is exhausted, every following board silently gets a duplicate/overlapping VPIN range instead of being rejected — a real double-allocation, not just a spurious error like §4.6. Reachable with a hardware config whose cumulative `pins.count` across boards exceeds `u16::MAX`.

### 4.6c Anti-pattern (new — follow-up pass) — `count` silently ignored when `address` is also set on a `BoardInstance`

`codegen/hw/allocator.rs:132-136`. Nothing rejects a `BoardInstance` that sets both an explicit `address` and `count > 1`; `actual_count` is forced to `0` whenever `address.is_some()`, so a user-authored `count = 5` alongside a fixed `address` silently allocates only the one board and drops the other 4 — no error, no warning.

### 4.7 [FIXED 2026-07-22] Anti-pattern — magic iteration cap, no non-convergence logging

**Fix:** cap removed — `driver.rs::optimize` is now an unbounded `loop { ... if !changed { break; } }`. This surfaced a real, previously-masked non-convergence bug in `specialize.rs` (see §4.1's fix note: zero-arg calls were being endlessly re-specialized) — fixing that was a prerequisite, since removing the cap without it would have turned "20x proc bloat" into an infinite loop on any program calling a proc with a resolvable-value argument (i.e. almost any program). Smarter non-convergence detection/diagnostics (which pass/node caused it) is explicitly deferred to a future round — this fix only removes the arbitrary bound.

`driver.rs:23`: `for _ in 0..20`, unnamed constant, no warning/log if the fixed point isn't reached. Given §4.2 (inline is dead) and the specialize/DCE interaction risk the passes' own docs mention, silent non-convergence was a real (if rare) possibility with no visibility.

### Follow-up pass — additional notes
`codegen/hw/mod.rs` and `codegen/hw/config.rs` were read in full: no bugs found (trivial re-exports; `deserialize_u8_hex`/`_opt` correctly use `u8::try_from` with proper error propagation — not a truncation sibling). Address-range and cross-board-type overlap detection in `allocator.rs` is otherwise sound: the `claimed: HashSet<u8>` is genuinely global, and range-membership/`available()` math is correctly inclusive with no off-by-one beyond §4.6/§4.6b.

### 4.8 [FIXED 2026-07-22] Anti-pattern — four near-identical hand-rolled block/stmt walkers instead of a shared visitor

**Fix:** new `optimizer/passes/walk.rs` with `walk_block`/`walk_block_mut` — one shared traversal (recurses into nested `HirStmt::Block`, then visits the block's own terminator) that `const_fold_block` and all three of `specialize.rs`'s walkers (`block_compute_keys`, `block_subst_binds`, `block_subst_calls`) now call, passing only their per-leaf logic via a `WalkItem::{Stmt, Terminator}` callback. This also fixes an inconsistency the four originals had: three of `specialize.rs`'s walkers never visited the block's terminator at all (a silent missed-optimization gap for tail expressions) — the shared walker always does. `dce.rs`'s walker was deliberately *not* folded in — it needs reverse-order traversal and a per-statement removal decision (§4.1) that doesn't fit this shape, so it keeps its own bespoke structure. `allocate.rs`'s new `walk_init_block` (§4.4) also wasn't folded in, since its device-`MakeComposite` rewrite logic doesn't fit the leaf-callback shape either — the duplication reduction here specifically targeted the three truly-identical `HirStmt`-descent copies in `const_fold`/`specialize`.

`const_fold.rs`, `specialize.rs` (three separate walker families in one file), `dce.rs`, and `allocate.rs` each re-implemented the same `HirStmt`/`HirExprKind` descent independently. This duplication was the direct cause of §4.4 — three of four call sites happened to patch around the shared helper's gap, one didn't.

### Open questions — both resolved by the follow-up pass, see §4.1/§4.2 update notes above
- ~~Exact downstream symptom of §4.1's dangling `BindRef`~~ — resolved: degrades cleanly to `LowerError`, no crash.
- ~~Whether `launch`/`fork`/`send loco` genuinely never need real inlining for correctness~~ — resolved: they (and any proc call) genuinely do, for device-typed parameters specifically, and its absence is a live silent-miscompile bug today, not a latent one.

---

## 5. EXRAIL Lowering & Rendering

**Files covered:** `codegen/ir.rs`, `codegen/types.rs`, `codegen/lower/{mod,ctx,device,expr,sequence}.rs`, `codegen/render/{mod,definitions,events,statements}.rs`, `codegen/mod.rs`, cross-checked line-by-line against the updated `exrail/{SPEC,RUNTIME,QUIRKS}.md`; follow-up pass added `codegen/hw/*` in full (see §4.6-4.6c).
**Not reached:** none of significance remaining.

### 5.1 [FIXED 2026-07-22, corrected same day] BUG — critical: explicit-loco commands render fabricated dot-syntax that cannot compile

**Fix (final):** a device-bound loco (`let l = new loco {..}; l.forward(80);`) is an *explicit* loco reference — it must not disturb whatever loco is implicitly "current" for the task (another concurrently-running task's `SETLOCO`, or a future ambient-loco feature). An earlier version of this fix used `SETLOCO(addr)` + the bare implicit-form command for all six methods; that was wrong for the same reason the original bug was wrong (touching shared task state), just less obviously so. Corrected to:
- `forward/reverse/function_on/function_off` → `RemoteLocoCommand::Fwd/Rev/Fon/Foff` → real `XFWD(cab,speed)`/`XREV(cab,speed)`/`XFON(cab,func)`/`XFOFF(cab,func)` (SPEC.md §2.2/§9.5) — no `SETLOCO`, no shared-state side effect.
- `stop/set_speed` → **unsupported**, by design. EXRAIL has no `XSTOP`/`XSPEED` (confirmed against the full opcode list, SPEC.md §9.5/§3.6) — the only way to affect a specific cab's stop/speed is `SETLOCO(addr)` + bare `STOP`/`SPEED`, which overwrites the task's current loco. Worse, tasks execute **one opcode per `loop()` call with a full round-robin task switch in between** (RUNTIME.md §1.5/§6.7) — there is no way to bracket `SETLOCO`+`STOP` with a save/restore (e.g. `STASH`/`PICKUP_STASH`) that's safe under concurrency, since another task can run its own `STASH`/`PICKUP_STASH` on the same slot in between any two of your opcodes. Rather than emit something silently racy, `loco.stop()`/`loco.set_speed()` on a device binding now push a `LowerError(NotYetSupported)` at compile time.

`RemoteLocoCommand`'s render arms (`codegen/render/statements.rs`) were also fixed — `REMOTELOCO({}).FWD({})` etc. was the same fabricated-dot-syntax bug, just on previously-unreachable code that became reachable once this fix started constructing it. `ExplicitLocoCommand`'s other variants (`SpeedUp/SlowDown/SpeedRel/Momentum/Invert/SaveSpeed/RestoreSpeed/Forget/EStop`) remain unreachable and unfixed — no current Rail syntax constructs them. Regression tests: `codegen::lower::tests::lower_loco_forward_emits_xfwd_no_setloco`, `lower_loco_function_on_emits_xfon`, `lower_loco_stop_is_unsupported`, `lower_loco_set_speed_is_unsupported`.

`codegen/render/statements.rs:76-90,97-103`. `ExplicitLocoCommand`/`RemoteLocoCommand` render `LOCO({}).FWD({})`, `LOCO({}).STOP()`, `REMOTELOCO({}).FWD({})`, etc. **EXRAIL has no such syntax** — it's a set of C-preprocessor macros, not objects with methods. Real explicit/remote-loco control is only `XFWD(cab,speed)`/`XREV`/`XFON`/`XFOFF`/`XFTOGGLE`/`XSAVE_SPEED`/`XRESTORE_SPEED` — there is no X-prefixed `STOP`/`SETSPEED`/`SPEEDREL`/`MOMENTUM`/`INVERT` at all.

Worse: `codegen/lower/expr.rs:215-275` shows every `loco.forward()/reverse()/stop()/set_speed()` call — i.e. the *only* reachable path for controlling a locomotive from Rail — lowers exclusively to `ExplicitLocoCommand`. The correctly-shaped implicit-loco `LocoCommand` variant is never constructed anywhere (confirmed by grep) — dead code. **Every locomotive-movement program this compiler can currently produce emits C++ that fails to compile as an Arduino sketch.**

### 5.2 [FIXED 2026-07-22] BUG — critical: `SIGNAL` definition renders a Rust `Debug` string as a C++ token, wrong arity

**Fix:** `SignalKind` deleted entirely (its only user was this one variant, and nothing constructs `SignalH`/`Servo`/`Virtual`/`DCC` through it — those already have their own dedicated `ExrailDefinition` variants). `ExrailDefinition::Signal` now carries three VPINs (`red`/`amber`/`green`) instead of `kind`+one `vpin`. The `signal` builtin device's field list (`semantic/env/builtins.rs`) changed from one `pin: Ty::Pin` to `red_pin`/`amber_pin`/`green_pin` (all `Ty::Pin`) — **this is a breaking change to Rail source syntax**: `new signal { pin: N }` must become `new signal { red_pin: N, amber_pin: N, green_pin: N }`. Lowering (`codegen/lower/device.rs`) extracts all three fields; the signal's `id` stays derived from the red pin. Render emits `SIGNAL(red, amber, green)`. The crate's own wrong test (`render/mod.rs`) — the one asserting the bug's own output — rewritten. Regression tests: `codegen::render::tests::render_signal_definition`.

`codegen/render/definitions.rs:20-22`: `writeln!(w, "SIGNAL({:?}, {})", kind, vpin)?` — `{:?}` on `SignalKind` emits the Rust variant name literally (`Standard` is not an identifier in scope in the generated C++ — guaranteed compile failure). The crate's own test (`render/mod.rs:117`) asserts `output.contains("SIGNAL(Standard, 25)")`, proving this has never been checked against real output. Separately: real `SIGNAL(redpin, amberpin, greenpin)` takes **three** VPINs; both the IR (`ExrailDefinition::Signal`) and the built-in `signal` device (single `pin: Ty::Pin` field) only ever carry **one** — a 3-pin traffic-light signal cannot be expressed at all without a deeper IR/language change, not just a formatting fix.

### 5.3 [FIXED 2026-07-22] BUG — opcode-spelling mismatches (expands significantly on `QUIRKS.md §5`)

**Fix:** every row in the table below was corrected in `render/statements.rs` (text-only fixes except where noted). `WaitCommand::WaitAmber`/`WaitGreen` were deleted outright (no real opcode exists). `IfCondition::All`/`Any` changed from `Vec<IfCondition>` (arbitrary heterogeneous sub-conditions, not a real EXRAIL feature) to a flat `Vec<VPin>`, matching real `IF_ALL`/`IF_ANY`; the now-unreachable `render_if_condition_inline` helper (only ever used for the old nested-sub-condition rendering) was deleted. `DccCommand::Activate` gained a `subaddr: DccSubaddr` field (arity 1→2, matching real `ACTIVATE`). `ConsistCommand::Build` dropped `trail_id` (arity 2→1, matching real `BUILD_CONSIST`). All confirmed dead code (zero HIR-construction paths) before this fix, so no live behavior changed — just corrected opcode text/shape before the P1 gaps that would make them live land on top of wrong opcodes. Regression tests: `codegen::render::tests::render_wait_while_red_correct_name`, `render_speed_rel_correct_name`, `render_play_track_correct_name`, `render_stash_opcodes_correct_names`, `render_lcc_opcodes_correct_names`, `render_dcc_activate_correct_arity`, `render_dcc_read_loco_correct_name`, `render_pom_correct_arity`, `render_route_opcodes_correct_names`, `render_consist_opcodes_correct_arity`, plus the pre-existing `render_ifall_condition` updated for the new `Vec<VPin>` shape.

Tracing every emitted opcode string in `render/statements.rs` against `SPEC.md` turned up many mismatches beyond the ones already flagged during doc verification:

| Emitted | Correct | Location |
|---|---|---|
| `IFALL(...)` / `IFANY(...)` | `IF_ALL(...)` / `IF_ANY(...)` | statements.rs:245,253,291,299 |
| `PLAYTRACK`/`PLAYREPEAT`/... (all 9 PLAY* opcodes) | `PLAY_TRACK`/`PLAY_REPEAT`/... (underscored) | statements.rs:189-197 |
| `PICKUPSTASH`/`CLEARSTASH`/`CLEARALLSTASH`/`CLEARANYSTASH` | `PICKUP_STASH`/`CLEAR_STASH`/`CLEAR_ALL_STASH`/`CLEAR_ANY_STASH` | statements.rs:155-158 |
| `LCC_SEND(...)` / `LCC_ACCON`/`LCC_ACCOFF` | `LCC(event)`/`LCCX(sender,event)`/`ACON(event)`/`ACOF(event)` — `LCC_SEND` doesn't exist | statements.rs:200-203 |
| `DCC({})` (1 arg) | `ACTIVATE(addr, subaddr)` (2 args) — `DCC` isn't a real macro | statements.rs:182 |
| `READLOCO` | `READ_LOCO` | statements.rs:183 |
| `WAITRED(...)` (×2) | `WAIT_WHILE_RED(...)` | statements.rs:58,129 |
| `WAITAMBER(...)`/`WAITGREEN(...)` | **don't exist** — no amber/green blocking wait in EXRAIL at all | statements.rs:130-131 |
| `SPEEDREL(...)` | `SPEED_REL(...)` | statements.rs:68,84 |
| `ROUTE(id).ACTIVE()/.INACTIVE()/...` | `ROUTE_ACTIVE(id)`/etc. — dot-syntax fabricated again | statements.rs:161-165 |
| `CONSIST(lead,trail)`/`CONSIST_BREAK` | `BUILD_CONSIST(loco_id)` (single arg)/`BREAK_CONSIST` | statements.rs:168-169 |

Most of these (LCC/sound/stash/consist/route-state) are currently **dead code** — grep confirms zero HIR-construction paths reach them, consistent with `GAP_REGISTER.md`'s notes that RESERVE/FREE and ROUTE/AUTOMATION lowering aren't wired up yet. **These are latent, not live — but they'll detonate the moment someone implements the P1 lowering the gap register already calls for**, since nothing currently tests the render layer against real EXRAIL syntax. (Confirms: Route-state `IfCondition` variants are unreachable from any current Rail syntax today.)

Also worth flagging: `IfCondition::All`/`Any` model arbitrary heterogeneous sub-conditions (mixing `ACTIVE`/`CLOSED`/`RED` checks), but real `IF_ALL`/`IF_ANY` only ever accept a flat list of VPINs — fixing the opcode name alone wouldn't make this valid; the modeling itself doesn't correspond to a real EXRAIL feature.

### 5.4 [FIXED 2026-07-22] BUG — `unreachable!()` reachable from valid Rail code

Fixed as part of §3.1 — the type checker now rejects `Ty::Condition` outside `if`-condition position, so `codegen/lower/expr.rs`'s wildcard `unreachable!()` is unreachable for real this time (nothing that could construct a condition-method `IntrinsicCall` outside `if` position now survives type-checking).

Same finding as [§3.1](#31-fixed-2026-07-22-bug--reachable-panic-condition-method-used-outside-if-position), confirmed independently from the codegen side: `codegen/lower/expr.rs:312`'s catch-all panics for any condition-method call not in `if`-condition position, and nothing in the type checker restricts it to that position.

### 5.5 [FIXED 2026-07-22] BUG — `ONTIME`/`ONCLOCKTIME` argument counts are transposed

**Fix:** swapped the IR shapes to match — `OnTime { minute_of_day: u16 }` (one arg) and `OnClockTime { hours: u8, minutes: u8 }` (two args), with matching render arms. Confirmed dead code (event-handler lowering isn't wired up at all — bodies always render as a `// TODO` stub per §5.10) — no live behavior changed. Regression tests: `codegen::render::tests::render_ontime_correct_arity`, `render_onclocktime_correct_arity`.

`ir.rs`'s `EventTrigger::OnTime{hours,minutes}` / `OnClockTime{minutes}`, rendered at `render/events.rs:18-19`. Real `ONTIME(minute_of_day)` takes **one** argument; real `ONCLOCKTIME(hours, minutes)` takes **two**. The variants' shapes are swapped relative to the real macros.

### 5.6 [FIXED 2026-07-22] BUG — `ROSTER` rendered with wrong arity/types

**Fix:** `ExrailDefinition::Roster` changed from `{ id, address: u64, name: Option<String> }` to `{ id, name: String, functions: String }` — dropped the redundant numeric address (the `id`/cab number already is the address everywhere else a loco is referenced) and added the previously-missing `functions` string (DCC-EX function-label definition, e.g. `"Headlight/Bell*/Horn"`). Rail has no syntax to specify `functions` yet (tracked separately as GAP_REGISTER P3 "ROSTER labels"), so it's always empty for now — not a feature addition, just correct arity/types. Fixed both lowering sites in `codegen/lower/device.rs`: the live path (every `new loco { addr: N }` declaration auto-generates a `ROSTER` entry) and the `roster` builtin device's dedicated path. Regression tests: `codegen::lower::tests::lower_loco_roster_with_address` (updated), `codegen::render::tests::render_all_definition_kinds` (updated).

`render/definitions.rs:32-34` emits `ROSTER(id, address, "name")` (numeric 2nd arg). Real grammar is `ROSTER(loco_id, string_literal, string_literal)` — two *string* arguments, no numeric address (the id itself is the address), and a required 3rd string this renderer omits entirely.

### 5.7 [FIXED 2026-07-22] BUG — `VPin` newtype can't represent every VPIN EXRAIL allows, and silently produces the wrong one at the boundary

**Fix:** `VPin` (`codegen/types.rs`) changed from `checked_int!(VPin, u16, 65535, ...)` to `checked_int!(VPin, i16, 32767, ...)`, matching the real EXRAIL `int16_t` range exactly (full domain, no in-range value rejected). `codegen/hw/allocator.rs`'s Phase 1/Phase 2 VPIN allocation loops now check `next_vpin.checked_add(pin_count) <= 32767` **before** pushing a board, not after — a check-after-push ordering (my own first attempt) could let the last board pushed before an overflow have a range extending past 32767, so the check now gates the push itself. Three call sites broken by the type change (`SensorId::new_checked(vpin.get())`/`SignalId::new_checked(...)` in `codegen/lower/device.rs`, expecting `u16`) now go through `u16::try_from(...).unwrap_or_else(|_| { push a LowerError; use 0 })` — reasoning that a device's own identity pin is always allocator-assigned (non-negative) in practice, so a negative value there indicates a real bug worth reporting rather than a case to silently wrap. `read_vpin_from_fields` (`codegen/lower/ctx.rs`) similarly switched from `u16::try_from` to `i16::try_from`. Regression tests: `vpin_represents_negative_values`, `vpin_accepts_full_i16_range`, `vpin_rejects_nothing_in_i16_range` (`codegen/types.rs`); existing allocator test `max_realistic_allocation_has_no_overlapping_vpin_ranges` updated for the new ceiling (128×255=32640 boards, was 255×255=65025); new test `vpin_overflow_triggers_at_32767_not_65535` confirms the ceiling moved.

**Known remaining boundary, out of scope for this fix:** there's currently no Rail-level syntax to author a negative pin at all — every `Ty::Pin` field is allocator-managed and always non-negative — so full inverted-read support (a user actually writing a negative VPIN) would need `SensorId`/`SignalId` to become signed too, which is a deeper feature than this range-correctness fix. `VPin` itself can now represent the value; a device's own identity-pin derivation still can't consume one.

Original finding: `codegen/types.rs:80`: `checked_int!(VPin, u16, 65535, ...)`.
- Could not represent negative VPINs (inverted-sensor-read semantics per `SPEC.md §4.3`) at all — `lower/device.rs`/`lower/ctx.rs` both did `u16::try_from`, which failed for any negative value, so the inverted-read feature was unreachable by construction.
- Accepted 32768-65535, which aren't valid EXRAIL VPINs (the real type is `int16_t`, max 32767) — a VPin in that range rendered as a plain positive decimal, but the real `V()` macro casts to `int16_t` first, silently wrapping it to a *negative* value at the C++ level — an unintended inverted-read sensor, produced with no warning. `codegen/hw/allocator.rs`'s `u16` allocation counter only errored at 65536, not 32768, so this was reachable given a large-enough hardware config, not just theoretical.

### 5.8 [FIXED 2026-07-22] BUG — `POM` given the same explicit-ID-in-wrong-macro treatment as loco movement

**Fix:** dropped `loco_id` from `DccCommand::Pom` (now `{ cv, value }`, 2 args matching real `POM(cv, value)`, which applies to the currently-`SETLOCO`'d loco). Did **not** add `XPOM` (per-cab programming) — that would be new functionality, not a bug fix, and nothing constructs `DccCommand::Pom` today anyway (confirmed dead code). Regression test: `codegen::render::tests::render_pom_correct_arity`.

`statements.rs:186`: `DccCommand::Pom{loco_id,cv,value}` renders as `POM(loco_id, cv, value)` (3 args). Real `POM(cv, value)` (2 args) applies to the currently-selected loco; per-cab programming needs `XPOM(cab, cv, value)`. Same bug class as §5.1.

### 5.9 [FIXED 2026-07-22] Anti-pattern / security-relevant gap — no string escaping anywhere in the renderer

**Fix:** added `escape_c_string(s: &str) -> String` (new module `codegen/render/escape.rs`), escaping backslash, double-quote, newline, carriage return, and tab to their standard C escape sequences, plus any other C0 control character to a `\xNN` hex sequence — returns an owned, unquoted string, so every existing `"\"{}\""`-shaped call site just wraps its interpolated value (`escape_c_string(text)` in place of `text`), no format-string restructuring needed. Applied at all 13 string-interpolation points across `codegen/render/definitions.rs` (`ROSTER`'s `name`/`functions`) and `codegen/render/statements.rs` (`ROUTE`/`AUTOMATION` descriptions, `ROUTE_CAPTION`, `PRINT`/`SERIAL`/`BROADCAST`/`WITHROTTLE`/`LCD`/`SCREEN`/`MESSAGE`/`PARSE` text, `PLAY_EQ`). Regression tests: 4 unit tests inline in `escape.rs` (`escapes_backslash_and_quote`, `escapes_newline_cr_tab`, `passes_through_plain_text`, `escapes_other_control_chars`), plus 2 render-level tests in `render/mod.rs` (`print_text_with_quote_and_backslash_is_escaped`, `roster_name_with_newline_does_not_emit_raw_newline_in_literal`) confirming the fix holds end-to-end through the real render path, not just the helper in isolation.

Original finding: none of `PRINT`/`SERIAL`/`BROADCAST`/`LCD`/`SCREEN`/`MESSAGE`/`PARSE`/`WITHROTTLE`, `ROUTE(...).CAPTION(...)`, `PLAY_EQ`, or `ROSTER`'s name field escaped `"`/`\`/newlines before interpolating text into a C string literal. Given `STEALTH`/`ZTEST` (documented in `QUIRKS.md`) let arbitrary C++ execute from inside the generated header, a crafted string in a user-controlled description/name field was a genuine code-injection surface into the compiled Arduino sketch — not merely cosmetic.

### 5.10 [FIXED 2026-07-22] GAP — event handler bodies were always stubbed

**Fix:** implemented real `on <condition> { body }` event handlers end to end — new grammar (`parser/combinator/event_handler.rs`), AST node (`EventHandlerDecl`), name resolution (a dedicated `FileModule.event_handlers` side-table, since the existing `proc_refs` map turned out to be fully rebuilt by `Resolve::resolve` and would have silently dropped anything stored there at declare-time), typecheck-time gating (new `CompileErrorKind::EventTriggerNotCondition` — stricter than `if`'s gate, requiring specifically one of the six condition-returning device methods, matching real EXRAIL's single-fixed-identity-opcode constraint), HIR (`HirEventHandler`, condition built into the same expression pool as the body), and lowering (`codegen/lower/events.rs`, sharing device-id-extraction logic with `if`-condition resolution via a new `resolve_device_condition` helper — see §3.4's addendum). `render/events.rs` now renders the real body block before `DONE` instead of the old unconditional stub. Confirmed end-to-end manually (`loco-cli build` on a project using `on sensor.is_active() { turnout.throw(); }` produces real `ONSENSOR(0) THROW(1) DONE` output) and via a dedicated `compile_event_handler_end_to_end` regression test.

**Scope, deliberately limited**: only the 6 condition-returning device methods (`signal.is_red/is_green/is_amber()`, `turnout.is_closed/is_thrown()`, `sensor.is_active()`) can be used as a trigger, mapping 1:1 to 6 of `EventTrigger`'s 22 variants (`OnRed`/`OnGreen`/`OnAmber`/`OnClose`/`OnThrow`/`OnSensor`). The other 16 variants (time/clock/bitmap/block-enter/LCC/etc.) have no Rail-level syntax to construct them and remain unimplemented — tracked in `GAP_REGISTER.md`, not a bug in this fix.

Original finding: `render/events.rs:32-35` emitted a literal `// TODO: handler body` comment followed by `DONE` for **every** `ON*` trigger, unconditionally — every event handler in generated output was a no-op. This was additionally unreachable from real source at all — there was no `on <condition> { body }` grammar; the only pre-existing `on` keyword use was inside the unrelated, equally-dead actor-transition syntax.

### Open questions
- Whether a `BindRef` to a condition-returning call (rather than the call inline) hits §3.1/§5.4's panic or degrades more gracefully — not fully traced.
- Whether `ExrailDefinition::Sensor`'s render arm (emits a non-existent `SENSOR(id, vpin)` macro) is genuinely unreachable in all cases — no counter-example found, but not exhaustively traced.

---

## 6. CLI, Orchestration & Core Infrastructure

**Files covered:** `compile.rs`, `core/{id,id_vec,id_map}.rs`, `shared/{diagnostic,interner}.rs`, `error.rs`, `unit.rs`, `loco-cli/src/{main,commands/{init,check,build,config}}.rs`.

### 6.1 [FIXED 2026-07-22] BUG — reachable panic on malformed `hardware.toml`

**Fix:** extracted the `doc[key].or_insert(...).as_array_of_tables_mut()...push(...)` logic into a pure helper, `push_into_array_of_tables(doc, array_key, entry) -> Result<(), String>` (`config.rs`), used by both `cmd_board_add`'s `[[board]]` insert and `cmd_instance_add`'s `[[instance]]` insert. On a malformed section it now returns a descriptive `Err` instead of panicking; both call sites handle it with the file's existing `eprintln!("{} {e}", ...); process::exit(1);` idiom, so the CLI still exits non-zero but with a clean message instead of a raw Rust panic. Being a pure `Result`-returning function (no I/O), it's directly unit-testable — unlike the interactive `dialoguer`-based flow around it (see test-coverage note below). Regression tests (`config.rs`, new `#[cfg(test)] mod tests`): `push_into_array_of_tables_creates_array_when_absent`, `push_into_array_of_tables_appends_to_existing_array`, `push_into_array_of_tables_errors_on_malformed_section`.

Original finding: `loco-cli/src/commands/config.rs:159-163,234-238`. `doc["board"].or_insert(...).as_array_of_tables_mut().unwrap()` panicked if `board`/`instance` already existed as a non-array-of-tables TOML item (an easy hand-edit typo: `[board]` instead of `[[board]]`). `railc config board add` then panicked with a raw Rust message instead of a diagnostic. Zero test coverage existed for `config.rs` at all.

### 6.2 [FIXED 2026-07-22] BUG — invalid numeric CLI input silently coerced to a default, not rejected

**Fix:** extracted a pure helper, `parse_count(field_label, input) -> Result<i64, String>` (`config.rs`), used for both pin-count (`cmd_board_add`) and instance-count (`cmd_instance_add`) parsing. Unparseable input now returns a descriptive `Err` (naming the field and the raw input), handled at each call site with `eprintln!`+`process::exit(1)` instead of silently substituting a default and writing it to disk. Regression tests: `parse_count_accepts_valid_number`, `parse_count_rejects_non_numeric_input`.

**Test-coverage note:** `config board add`/`config instance add` are interactive (`dialoguer::Input`/`Select`), and `dialoguer` refuses to run at all when stdin isn't a real TTY ("IO error: not a terminal") — confirmed by writing piped-stdin subprocess tests in `cli_tests.rs` and observing both scenarios (malformed TOML, invalid numeric input) fail identically at the very first prompt, unrelated to the fix's correctness. Full end-to-end CLI coverage of these two commands isn't viable without a pty-emulation dependency this crate doesn't have — §6.1/§6.2 are instead unit-tested directly against the pure, `Result`-returning helpers above, which is why the fix was structured as an extraction rather than an inline change.

Original finding: `config.rs:155,228`: `pin_count.parse().unwrap_or(16)` / `count_input.parse().unwrap_or(1)` silently replaced unparseable input with a default and wrote it to disk with no warning — a mistyped value was silently ignored, and the user had no way to know their input wasn't honored.

### 6.3 Anti-pattern — `CompileErrorKind`'s `Display` dumps raw `Debug` output for the most common real-world error case

`error.rs:206-263` vs. `Ty`'s own `Display` (`semantic/ir/ty.rs:34-51`). For any `Ty::Composite`/`Ty::Proc`/`Ty::Device`, both `Ty::Display` and `CompileErrorKind::Display` fall back to `{id:?}`, printing the internal `Id<T>` struct shape (index + phantom marker) instead of the type's name. This affects most of `CompileErrorKind`'s variants (`TypeMismatch`, `MethodNotFound`, `CallArgType`, etc.) — meaning a type error on any user-defined composite or device (the most common real-world case) shows noise instead of a name.

### 6.4 Anti-pattern — inconsistent project-directory discovery across CLI subcommands

`check`'s `manifest_path` defaults to literal `"."` with no walk-up; `build`'s falls back to `find_project_dir()`'s walk-up when omitted; `config.rs` has its own **independent duplicate copy** of the same walk-up logic. Running `railc check` from a subdirectory fails while `railc build` from the same directory succeeds via auto-discovery — same tool, contradictory UX, plus drift risk from the duplicated logic (one copy has already drifted).

### 6.5 Anti-pattern — config subcommand dispatch discards the matched action

`config.rs:22-23`: `ConfigAction::Board { action: _ } => cmd_board_add(...)` ignores the bound action entirely. Harmless today (only `Add` exists), but adding `Remove`/`Edit` later would silently route to the wrong handler rather than failing to compile, since a wildcard already "handles" any future variant.

### 6.6 Anti-pattern — inconsistent interactive-prompt failure handling

Every `Confirm::new()...unwrap_or(false)` treats a prompt I/O failure as "answered no" silently; every `Input::new()...interact_text()` failure prints an error and hard-exits. Same failure class, two different behaviors depending on which dialoguer widget happened to be used.

### 6.7 [FIXED 2026-07-22] Anti-pattern — documented "rich diagnostics via ariadne" pipeline doesn't exist

**Fix:** built the pipeline the doc comment already claimed existed. Every span in the compiler (lexer through `PipelineError`) now carries its originating file as part of the span value itself (`shared::span::Span`, threaded through the parser via a generic span-context type parameter so no existing test needed rewriting — see the multi-file regression test `compile_error_in_imported_file_carries_that_files_span`). New `loco_core::diagnostics` module (`SourceCache` + `render_diagnostics`) renders `Diagnostic`s as real `ariadne::Report`s, wired into `loco-cli`'s `check`/`build` commands in place of the old `eprintln!` byte-offset dumps. Verified manually across all four pipeline stages (parse, name resolution, type checking, lowering) — confirmed each renders a correct source snippet against the right file; along the way, found and fixed a real gap where parse-stage errors specifically were still being flattened to plain strings (losing their span) before reaching `Diagnostic`.

Original finding: `shared/diagnostic.rs:1-18` explicitly documented that the CLI "converts diagnostics into ariadne `Report`s for rich terminal display." `ariadne` was a real dependency in `loco-core/Cargo.toml` but was never `use`d anywhere in either crate (`loco-cli` didn't even depend on it). Actual CLI output was raw `eprintln!("error: {msg} (at {start}..{end})")` byte-offset dumps — no source snippet, no highlighting.

### 6.8 Anti-pattern — `lasso`'s `multi-threaded` feature is unused overhead

`loco-core/Cargo.toml` configures `lasso`'s `multi-threaded` feature (`ThreadedRodeo`), but there's no concurrency anywhere in the workspace — `Session::compile` runs single-threaded per invocation. Every intern/resolve call pays sharded-lock synchronization cost for a guarantee that's never exercised.

### 6.9 Anti-pattern — duplicate hand-synced structs

`AllocateResult` and `AllocationResult` are field-for-field identical; `compile.rs` manually reconstructs one from the other purely to rename the type.

### 6.10 GAP — config subcommand tree has no `Remove`/`Edit`, only `Add`

A user who misconfigures a board/instance has no CLI-driven way to fix it short of hand-editing or deleting `hardware.toml` — reads as an incomplete feature (no comment/doc marks it as deliberately scoped out), but this is a genuine uncertainty, not a confirmed intent.

### 6.11 GAP — `unit.rs` is an empty placeholder, not "test utilities"

Contrary to its module doc in `lib.rs`, `unit.rs` is 8 lines of comments exporting nothing, referenced nowhere in the workspace. Should either be removed or clearly marked as scaffolding for a future milestone.

### 6.12 [PARTIALLY FIXED 2026-07-22] GAP — no test coverage for the `config` or `init` CLI subcommands

`loco-cli/tests/cli_tests.rs` still covers only `check`/`build` — the interactive `config`/`init` commands remain untestable end-to-end (see the test-coverage note under §6.2). As of the §6.1/§6.2 fix, the pure logic those commands rely on (`parse_count`, `push_into_array_of_tables` in `config.rs`) is unit-tested directly, so the two specific bugs originally called out here no longer ship unnoticed — but subcommand-level integration coverage is still absent.

### Ruled out
- No non-exhaustive `match` risk found in `core/id*.rs`; the typed-ID guarantee looked properly enforced everywhere checked.
- `PipelineError`'s `From<Vec<_>>` impls are dead in production code (only exercised by one unit test) — harmless, not a bug.

### Open questions
- Is the missing config `Remove`/`Edit` (§6.10) intentional thesis scope-limiting, or known-incomplete?
- Is `unit.rs` (§6.11) meant to be filled in during a later codegen milestone, or vestigial and safe to delete now?

---

## Summary table (all findings, severity-sorted within stage)

| Stage | # | Finding | Severity |
|---|---|---|---|
| Cross-cutting | 0 | Locomotive control emits uncompilable EXRAIL | **[FIXED] bug (critical)** |
| Cross-cutting | 0 | `SIGNAL` renders `Debug` string, wrong arity | **[FIXED] bug (critical)** |
| Cross-cutting | 0 | Dead `inline` pass causes silent wrong-device control (device params) | **[FIXED] bug (severe, live)** |
| Cross-cutting | 0 | Condition-method call outside `if` panics compiler | **[FIXED] bug** |
| Cross-cutting | 0 | Any duplicate top-level name is a systemic crash/data-loss bug | **[FIXED] bug (crash, systemic)** |
| Parser | 1.7/1.8 | Pretty-printer drops tail exprs and required `;` — can't round-trip any non-trivial block | **[FIXED] bug (critical)** |
| Name resolution | 2.10 | Any duplicate top-level name (proc/composite/route/automation) crashes/corrupts | [FIXED] bug (crash, root cause of former 2.1/2.2) |
| Type checker | 3.2 | Reference to type-errored `let` binding panics | [FIXED] bug (crash) |
| Name resolution | 2.11 | Qualified path silently shadowed by same-named local binding | [FIXED] bug |
| Name resolution | 2.13 | Folder imports can never support qualified proc calls into their contents | bug |
| Optimizer | 4.6b | VPIN-overflow handling silently double-allocates every subsequent board | [FIXED, see note] bug (severe) |
| Parser | 1.1 | Constructor field values truncate on identifier-led expressions | bug |
| Parser | 1.2 | Nested block can't carry non-final tail value | bug |
| Name resolution | 2.3 | Top-level `let` not forward-visible | [FIXED] bug |
| Name resolution | 2.4 | `Selected` type imports leak all types | [FIXED] bug |
| Name resolution | 2.5 | Proc `Visibility::Private` unenforced | [FIXED] bug |
| Type checker | 3.3 | Duplicate diagnostics for shared-type binary op errors | bug |
| Type checker | 3.5 | Device/composite `==` type-checks then fails at lowering | anti-pattern/bug |
| Optimizer | 4.3 | HW allocation errors don't gate the pipeline | [FIXED] bug |
| Codegen | 5.3 | Numerous opcode-spelling mismatches (mostly dead code today) | [FIXED] bug (latent) |
| Codegen | 5.5 | `ONTIME`/`ONCLOCKTIME` arity transposed | [FIXED] bug |
| Codegen | 5.6 | `ROSTER` wrong arity/types | [FIXED] bug |
| Codegen | 5.7 | `VPin` can't represent negative VPINs, silently wraps at 32768+ | bug |
| Codegen | 5.8 | `POM` wrong arity | [FIXED] bug |
| Parser | 1.3 | Unary `not`/`-` nesting asymmetric | bug |
| CLI | 6.1 | Malformed `hardware.toml` panics `config` command | bug |
| CLI | 6.2 | Invalid numeric CLI input silently defaulted | bug |
| Codegen | 5.9 | No string escaping in renderer (code-injection surface) | anti-pattern (security) |
| Optimizer | 4.4 | `for_children_mut` missing `Block` arm, one caller uncompensated | gap |
| Name resolution | 2.12 | Qualified/multi-segment type paths entirely unimplemented | gap |
| Parser | 1.9 | `#[intrinsic(...)]` attribute silently dropped by pretty-printer | bug (minor) |
| (many) | — | See full sections above for anti-patterns and gaps not listed here | — |

---

## Consolidated open questions for the human

1. **§2.10** (was §2.1/§2.2) — duplicate/colliding top-level names: reject cleanly with a diagnostic-then-skip, or some other recovery? Either way the `declare()`→`define()` gate needs to exist.
2. **§2.5** — is `Visibility::Private` meant to be enforced yet, or aspirational like `#[intrinsic]`/`stdlib.rs`?
3. **§2.13** — is folder-level `import` meant to recursively expose qualified calls into its contents, or is "one `import` per `.rail` file" the intended design? If the latter, document it — the current error looks exactly like a typo.
4. **§6.10** — is the missing config `Remove`/`Edit` intentional scope-limiting or a known gap?
5. **§6.11** — is `unit.rs` a placeholder for future work, or vestigial?
6. **§1.7/§1.8** — was the pretty-printer ever exercised end-to-end (parse → print → reparse)? Determines whether this is a dormant-tooling bug or something already silently corrupting output somewhere downstream (LSP formatter, a future `railc fmt`).
7. General — several parser bugs (§1.1, §1.2) aren't mentioned in any existing doc; worth checking whether `loco-core/tests/` already covers these shapes and whether CI is green on them.

**Resolved by the follow-up pass** (previously open, now answered — see §4.1/§4.2 update notes): DCE's dangling-binding concern degrades cleanly to a `LowerError`, no crash; and `launch`/`fork`/`send loco`/ordinary calls to device-parameterized procs *do* genuinely need real inlining for correctness — its absence is a live, silent, wrong-device-control bug today.

## Coverage gaps remaining after the follow-up pass

Everything originally listed here has been covered. Only very targeted gaps remain, none blocking:
- Parser: multi-byte char literal *value* correctness (`'é'`-style) — parses without error, but the actual produced `char` value was never asserted (§1, "Investigated and ruled out").
- Name resolution: §2.14's `HashMap`-iteration-order risk for same-file-stem module matching — real code path, but not empirically reproduced (ordering isn't reliably forceable from a test).
- CLI/infra: no further gaps identified; section 6 was reviewed in full in the original pass.
