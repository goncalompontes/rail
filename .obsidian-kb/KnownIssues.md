# Known Issues

## Dead Code

Several components are defined but never consumed:

| Component | File | Status |
|---|---|---|
| `stdlib.rs` | `loco-core/src/stdlib.rs` | 5 `include_str!` constants (loco.rail, prelude.rail, sensor.rail, signal.rail, turnout.rail) defined but never referenced |
| `#[intrinsic]` attribute | `parser/ast.rs` | Parsed and stored on `ProcDef.intrinsic` but never read by any pass |
| `inline::apply()` | `optimizer/passes/inline.rs` | No-op stub — always returns `false`; causes silent wrong-hardware behavior for device-typed proc params |
| `passes::mod::run_all()` | `optimizer/passes/mod.rs` | Unbounded-loop entry point never called from production code |
| `loco` binding type | `semantic/env/builtins.rs` | Injected as `Ty::Unit` placeholder (never `Ty::Loco`) |
| `CompileErrorKind::TypeMismatch` | `error.rs` | Never constructed by type checker (only in a test) |
| `CompileErrorKind::BindingTypeAnnotationMismatch` | `error.rs` | Never constructed anywhere — grammar has no annotation-check |

## Known Bugs

Documented in `share/docs/COMPILER_REVIEW.md`:

| Bug | Impact |
|---|---|
| Loco commands render `LOCO(id).FWD()` | Fabricated dot-syntax that cannot compile in real EXRAIL |
| Signal definitions render Rust `Debug` strings | Invalid C++ tokens emitted |
| `DONE` terminators may be missing | Sequences may not terminate correctly |
| Condition methods outside `if` panic | Runtime crash during lowering |
| Duplicate top-level names | Crashes in debug, silently corrupts in release |
| Pretty-printer drops tail expressions | Debug output is inaccurate |
| Pretty-printer omits required semicolons | Output is unparseable or silently reinterpreted |
| Multiple opcode spelling mismatches | Emitted EXRAIL doesn't match real macro names |
| Actors parsed but never analyzed | Actor state machines silently ignored |
| Several `panic!()` code paths | Reachable panics, not proper errors |
| `let` bindings not forward-visible (unlike procs/composites) | Forward references to later `let` bindings fail with misleading error |
| `ImportKind::Selected` not enforced for type imports | Selective imports leak unlisted types |
| `Visibility::Private` on procs not enforced | Wildcard imports and qualified paths bypass privacy |
| Qualified type paths unimplemented | `other_module::SomeComposite` type annotation always fails |
| HW allocation errors never hard-stop pipeline | Board-level failures produce `Ok(...)` with silently misconfigured output |
| VPIN overflow silently double-allocates subsequent boards | After VPIN space exhaustion, every subsequent board gets overlapping range |
| POM command uses wrong argument shape | `POM(cab, cv, value)` should be `POM(cv, value)` with loco context |
| `ONTIME`/`ONCLOCKTIME` argument counts transposed | IR models `ONCLOCKTIME` as single-arg, `ONTIME` as two-arg — real macros are the opposite |
| `ROSTER` rendered with wrong arity | Emits `ROSTER(id, address, "name")` but real grammar is `ROSTER(id, "name", "funcmap")` |
| Event handler bodies always stubbed | Every `ON*` handler emits `// TODO: handler body` and `DONE` — no wiring exists |
| `VPin` newtype cannot represent negative VPINs | `u16` type rejects inverted-sensor-read semantics; values >32767 silently wrap to negative at C++ level |

## Feature Gaps

Tracked in `share/docs/GAP_REGISTER.md` (P0–P3 prioritization):

| Priority | Gap |
|---|---|
| P0 | Loco command rendering broken (invalid C++ output) |
| P0 | `AT(vpin)` — blocking sensor wait not implemented |
| P0 | `AFTER(vpin, ms)` — non-blocking sensor not implemented |
| P0 | `launch`/`fork` → `START`/`START_SHARED` lowering |
| P0 | `send` → `SENDLOCO` lowering |
| P1 | Inline pass is a stub (device-typed params may alias wrong devices) |
| P1 | HW allocation errors not treated as hard pipeline stops |
| P1 | `RESERVE`/`FREE` block reservation |
| P1 | `FOLLOW` sequence looping |
| P1 | `ROUTE`/`AUTOMATION` WiThrottle integration |
| P2 | Multiple opcode/definition spelling mismatches |
| P2 | Signal definition rendering broken |
| P2 | `IF(vpin)`/`LATCH`/`DELAYRANDOM`/`IFGTE` condition variants |
| P3 | Actor system unimplemented beyond parsing |
| P3 | No `loco` context / roster management |

## Known Gaps Not Yet in GAP_REGISTER.md

| Gap | Impact |
|---|---|
| `for`/`impl`/`layout`/`pin` are reserved-but-inert keywords | Using them as identifiers fails; `pin` especially collides with natural field names |
| `Condition` type cannot be combined with `and`/`or` | `s.is_red() and t.is_closed()` type-errors even though EXRAIL supports compound conditions |
| `-not x` fails to parse (asymmetric unary nesting) | `not -x` works but `-not x` doesn't |
| Constructor field values >1 token after identifier fail | `new S { addr: get_addr() }` fails — only bare names or simple literals after identifier |
| Bare nested block as non-final statement fails | `{ { 42 } true; }` fails to parse |
| `PinTurnout`/`DccTurnout`/`ServoTurnout`/etc. device variants are never produced | `DEVICE_TYPES` in builtins.rs only registers 5 root kinds; the variant sub-types are dead enum entries |
| `ResolvedKind`/`TcSnapshot` design not documented anywhere | New contributors must reverse-engineer the side-table pattern from code |
| Multi-byte char literals untested | `'é'` parses but byte-slicing a multi-byte UTF-8 grapheme behavior is unchecked |
