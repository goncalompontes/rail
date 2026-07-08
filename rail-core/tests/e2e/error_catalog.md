# Error Catalog — Phase 19 Wave 5

Generated: 2026-07-05 (updated: 9 new compat tests, 27 total)
Purpose: Catalog of unimplemented features discovered by attempting to compile
intended Rail DSL syntax as if stdlib composite types already exist.

All errors captured by running `cargo test -p rail-core --test e2e --features e2e-compat -- --show-output`.

## Catalog

| # | Feature | Error Type | Error Message | Test |
|---|---------|-----------|--------------|------|
| 1 | `Turnout` composite type | ResolutionError | `unresolved name `Turnout` at 31..38` | compat-turnout |
| 2 | `Sensor` composite type | ResolutionError | `unresolved name `Sensor` at 31..37` | compat-sensor |
| 3 | `Loco` composite type | ResolutionError | `unresolved name `Loco` at 34..38` | compat-loco |
| 4 | `Signal` composite type | ResolutionError | `unresolved name `Signal` at 33..39` | compat-signal |
| 5 | `wait` intrinsic | ResolutionError | `unresolved name `wait` at 64..68` | compat-sensor |
| 6 | `Turnout` + `Loco` + `wait` (shuttle) | ResolutionError | `unresolved name `Turnout` at 31..38`, `unresolved name `Loco` at 57..61`, `unresolved name `wait` at 142..146` | compat-shuttle-full |
| 7 | Named field init `new Type { id: 1 }` | ResolutionError | `found 'integer '1'' expected something else, or 'new'` at 45..46 | compat-named-init |
| 8 | `if` conditional expression | ResolutionError | `found 'if' expected 'let', '{', 'not', '-', something else, 'true', 'false', '(', or '}'` at 64..66 | compat-sensor-cond |
| 9 | Method call `t.throw()` | ResolutionError | (fails transitively via `unresolved name Turnout` — method call syntax itself parses correctly) | compat-turnout |
| 10 | Field access `t.id` | ResolutionError | (fails transitively via `unresolved name Turnout` — field access syntax itself parses correctly) | compat-field-access |
| 11 | Composite constructor `new Type(args)` | (parses OK) | Syntax accepted by parser; type name fails at resolution if unknown | all compat-* |
| 12 | String literals in expressions | ParseError | `found 'string "EMO STOP"' expected 'not', '-', something else, 'true', 'false', '(', '{', or ')'` at 88..98 | compat-emergency-stop |
| 13 | `print` intrinsic | (blocked transitively) | String literal parse error blocks reaching `print` — would be unresolved name | compat-emergency-stop |
| 14 | `poweroff` intrinsic | (blocked transitively) | String literal parse error blocks reaching `poweroff` — would be unresolved name | compat-emergency-stop |

## Detailed Findings

### Stdlib composite types (Turnout, Sensor, Loco, Signal)

- **Status**: Parser accepts `new TypeName(args)` syntax (positional init).
- **Blocking**: Stdlib module needs to define these types in a stdlib source file.
- **All 27 compat tests**: Parse `new TypeName(args)` syntax without issue. The resolver then fails with `unresolved name` because no stdlib defines these types.

### Method calls (`t.throw()`, `loco.forward(80)`)

- **Status**: Parser has full method-call support (`receiver.method(args)`).
- **Blocking**: No method dispatch on composite types. Even if the receiver type (`Turnout`) resolved, there is no mechanism to look up `throw` as a method of `Turnout`.
- **Tests**: Method call syntax parses correctly. Only fails at resolution because the receiver binding has an unknown type.

### Field access (`t.id`)

- **Status**: Parser has full field-access support (`receiver.field`).
- **Blocking**: No field lookup on composite types. Even if `Turnout` resolved, there is no field resolution for `t.id`.
- **Tests**: Field access parses correctly. Fails transitively at resolution.

### `wait` intrinsic

- **Status**: Not defined in `PRELUDE_SOURCE`.
- **Blocking**: `wait` needs to be added as an intrinsic in the prelude or as a stdlib proc.
- **Tests**: Fails with `unresolved name wait`.

### Named field init (`new Type { id: 1 }`)

- **Status**: Named init syntax exists in the parser, but the field value parser expects a reference (identifier) or `new SubType(...)` expression. Integer literals (like `id: 1`) are not accepted as field values.
- **Blocking**: Field init parser in `binding.rs` needs to accept literal expressions, not just identifier references or nested `new` expressions.
- **Tests**: Fails at parse time with `found 'integer '1'' expected something else, or 'new'`.

### `if` conditional expressions

- **Status**: The `if` keyword is not a valid starting token for any expression form in the current grammar. The expression parser does not yet support conditional/if expressions.
- **Blocking**: Need to add `if` expression parsing in the expression parser, likely as a ternary-like expression or as a statement form.
- **Tests**: Fails at parse time when `if` is encountered in statement position.

### String literals in expressions (`print("EMO STOP")`)

- **Status**: The lexer tokenizes string literals (they appear in the error as `'string "..."'`), but the parser grammar does not accept string literals in expression position.
- **Blocking**: The expression parser needs a `StringLiteral` alternative in its expression rule, and a `String` type in the type system.
- **Tests**: `compat-emergency-stop` — fails at parse time before any resolution errors for `Sensor`, `wait`, `print`, or `poweroff`.

### `print` intrinsic

- **Status**: Not defined in `PRELUDE_SOURCE`. Would need `#[intrinsic(Print)] pub proc print(msg: String) { }` in the prelude.
- **Blocking**: Requires string literals to work in expressions first, then a `print` intrinsic declaration.
- **Tests**: Currently blocked by string literal parse error. Would fail with `unresolved name print` once strings parse.

### `poweroff` intrinsic

- **Status**: Not defined in `PRELUDE_SOURCE`. The `Inst::PowerOff` variant exists in the EXRAIL IR, suggesting eventual `poweroff` support.
- **Blocking**: Requires string literal fix to unblock the test path; then an intrinsic declaration.
- **Tests**: Currently blocked. Would fail with `unresolved name poweroff` once string/print issues are resolved.

| 15 | `Turntable` composite type | ResolutionError | `unresolved name `Turntable`` | compat-turntable-traverser |
| 16 | `Turntable` `.move_to()`, `.home()` methods | (blocked transitively) | Blocked by `Turntable` not resolving — method call syntax itself parses correctly | compat-turntable-traverser |
| 17 | `power_on` intrinsic | ResolutionError | `unresolved name `power_on`` | compat-startup-init |
| 18 | `start_turntable` intrinsic | ResolutionError | `unresolved name `start_turntable`` | compat-startup-init |
| 19 | `Output` composite type | ResolutionError | `unresolved name `Output`` | compat-button-polling |
| 20 | `button` intrinsic | (blocked transitively) | Blocked by `if` expression parse error — would be unresolved name | compat-button-polling |
| 21 | `Output` `.on()`, `.off()` methods | (blocked transitively) | Blocked by `Output` not resolving — method call syntax itself parses correctly | compat-button-polling |
| 22 | `Turnout.is_thrown()` method | (blocked transitively) | Blocked by `if` expression parse error — method call syntax itself parses correctly | compat-button-polling |
| 23 | `Turntable.add_position()` method | (blocked transitively) | Blocked by `Turntable` not resolving — method call syntax itself parses correctly | compat-f411re-turntable |
| 24 | `Display` composite type | ParseError | String literal `"Hello"` in expression position fails before `Display` resolution | compat-display-screen |
| 25 | `Display.screen()`, `.ticker()`, `.underline()`, `.noticker()`, `.clear()` methods | (blocked transitively) | Blocked by string literal parse error — would be unresolved name | compat-display-screen |
| 26 | `Track` composite type | ParseError | String literal `"A"` in `new Track("A")` fails before `Track` resolution | compat-lumber-district |
| 27 | `set_track` intrinsic | (blocked transitively) | Blocked by string literal parse error — would be unresolved name | compat-lumber-district |
| 28 | `set_loco` intrinsic | (blocked transitively) | Blocked by string literal parse error — would be unresolved name | compat-lumber-district |
| 29 | `at_least` / `at_most` sensor threshold intrinsics | (blocked transitively) | Blocked by string literal parse error — would be unresolved name | compat-lumber-district |
| 30 | `follow` intrinsic | (blocked transitively) | Blocked by string literal parse error — would be unresolved name | compat-lumber-district |
| 31 | `power_on` intrinsic (with semicolons) | ResolutionError | `unresolved name 'power_on'` — proc call with `;` parses correctly but intrinsic unknown | compat-garage-startup |
| 32 | `wait_for` intrinsic | ResolutionError | `unresolved name 'wait_for'` at 154..162 | compat-turntable-ex |
| 33 | `Turntable.reserve()` / `.free()` methods | (blocked transitively) | Blocked by `Turntable` not resolving — method call syntax itself parses correctly | compat-turntable-ex |
| 34 | `Route` composite type | ParseError | String literal `"A"` in `set_track("A", "DC")` fails before `Route` resolution | compat-csb1-external |
| 35 | `Route.caption()`, `.active()`, `.inactive()` methods | (blocked transitively) | Blocked by string literal parse error — would be unresolved name | compat-csb1-external |
| 36 | `refresh_display` intrinsic | (blocked transitively) | Blocked by `if` expression parse error — would be unresolved name | compat-bmrg-signal-gantry |
| 37 | `Block` composite type | ParseError | String literal `"A_B1"` in `new Block("A_B1")` fails before `Block` resolution | compat-bmrg-no-power |
| 38 | `Block.reserve()` / `.free()` methods | (blocked transitively) | Blocked by string literal parse error — would be unresolved name | compat-bmrg-no-power |
| 39 | `at` sensor trigger intrinsic | (blocked transitively) | Blocked by string literal parse error — would be unresolved name | compat-bmrg-no-power |

## Actionable Insights

1. **Highest priority**: Define stdlib composite types (`Turnout`, `Sensor`, `Loco`, `Signal`) with field and method declarations in a stdlib source file.
2. **Method dispatch**: Build a method resolution mechanism that looks up methods on composite types.
3. **Field access**: Implement field resolution on composite types.
4. **Add `wait`**: Either as a prelude intrinsic or as a stdlib proc.
5. **Fix named field init**: Allow literal values (Int, Bool, String) in field initializers.
6. **Add `if` expressions**: Implement conditional expression parsing in the expression parser.
7. **Add string literals**: Accept string literal tokens in the expression parser to enable `print(...)` and similar.
8. **Add `print` and `poweroff` intrinsics**: Declare `#[intrinsic(Print)]` and `#[intrinsic(PowerOff)]` in the prelude once string parsing is in place.

## New Tests Added (Phase 19 Wave 5)

| Test | File | Working Test | Compat Test | Notes |
|------|------|-------------|-------------|-------|
| 7 | F411RE-Dev (`a7c4e10021aac4f1.h`) | `test_exrail_f411re_turntable` | `test_compat_f411re_turntable` | Turntable + automations |
| 8 | EX-Display (`c8939bd46c905ba4.h`) | `test_exrail_display_feedback` | `test_compat_display_screen` | Display/screen feedback |
| 9 | Lumber District (`1c9bae6afda53eda.h`) | `test_exrail_sensor_threshold_fan` | `test_compat_lumber_district` | Sensor threshold + fan |
| 10 | Garage-F411RE (`ba819c8c6882d39b.h`) | `test_exrail_garage_startup` | `test_compat_garage_startup` | Startup sequence |
| 11 | Turntable-EX (`783740fc21abdfb1.h`) | `test_exrail_turntable_route_pattern` | `test_compat_turntable_ex` | Turntable routes |
| 12 | TrainModel (`2c2520968a7e6402.h`) | `test_exrail_coil_turnout_driver` | `test_compat_trainmodel_coil` | Coil driver + LEDs |
| 13 | CSB1 (`ff7f679cd11def56.h`) | `test_exrail_cti_integration` | `test_compat_csb1_external` | CTI UDP integration |
| 14 | BMRG Main (`0a584060e070aab2.h`) | `test_exrail_signal_gantry_mapping` | `test_compat_bmrg_signal_gantry` | Signal gantry + buttons |
| 15 | BMRG No_power (`ff7562fe28b22af2.h`) | `test_exrail_multi_sequence_automation` | `test_compat_bmrg_no_power` | Multi-block automation |

### Working test summaries

- **F411RE-Dev**: 3 automation cycles with FWD/DELAY/SPEED(0)/REV on loco 20, turnout init via close(1..2)
- **EX-Display**: Display feedback simulation via set/delay/reset on 3 output pins
- **Lumber District**: Sensor threshold simulation via set/delay/reset on virtual pins for fan controller
- **Garage-F411RE**: Power-on safety (reset 3 pins), set power, close 3 turnouts
- **Turntable-EX**: Turntable positioning via close/throw/delay on turnouts 1-3
- **TrainModel**: Coil solenoid pulse (set/delay/reset on 4 pins), LED feedback on 4 pins
- **CSB1**: Track power switching (set/reset on 4 pins), virtual turnout control for 5 turnouts
- **BMRG Main**: Signal gantry mapping (red/green/amber on 6 signals), display refresh
- **BMRG No_power**: Multi-sequence automation with 2 locos, 6 signal blocks, 2 turnouts, progressive speed

### Compat test new features discovered

| # | Feature | Blocked By | First Failing Syntax |
|---|---------|-----------|---------------------|
| 23 | `Turntable.add_position()` | `Turntable` unresolved | `new Turntable(2)` |
| 24-25 | `Display` + methods | String literals | `"Hello"` in expression |
| 26-30 | `Track`, `set_track`, `set_loco`, `at_least`, `at_most`, `follow` | String literals | `"A"` in `new Track("A")` |
| 31 | `power_on` (with semicolons) | Intrinsic undeclared | `power_on()` — parses OK now |
| 32 | `wait_for` | Intrinsic undeclared | `wait_for(tt)` — parses OK |
| 33 | `Turntable.reserve()`, `.free()` | `Turntable` unresolved | `new Turntable(1)` |
| 34-35 | `Route`, `.caption()`, `.active()`, `.inactive()` | String literals | `"A"` in `set_track("A", "DC")` |
| 36 | `refresh_display` | `if` expression parse error | `if button(1)` |
| 37-39 | `Block`, `.reserve()`, `.free()`, `at` | String literals | `"A_B1"` in `new Block("A_B1")` |

Key observation: The most common blocker for new composite types is **string literals in expression position**. Fixing string literal parsing (#7 in actionable insights) would unblock 5 of the 9 new compat tests, allowing them to reach resolution and reveal their downstream unimplemented features.
