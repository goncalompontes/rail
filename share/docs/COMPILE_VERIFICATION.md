# EXRAIL Compile Verification

The Rust test suite (`cargo test --workspace`) checks that this compiler produces
the *shapes* of EXRAIL and HAL constructs it intends to — it never checks that the
generated `myAutomation.h` actually compiles as a real Arduino/PlatformIO sketch
against real CommandStation-EX firmware. `share/scripts/verify-exrail-compiles.sh`
closes that gap: it's a local developer/maintainer tool that runs the real
toolchain against generated output.

## Usage

```bash
loco-cli build --manifest-path my-project --output-dir build
share/scripts/verify-exrail-compiles.sh build/myAutomation.h
```

The script:
1. Ensures PlatformIO (`pio`) is available — installing it into an isolated venv
   if a plain `pip install --user` isn't possible (e.g. PEP 668-managed systems
   like Arch Linux).
2. Clones (or updates a cached, shallow clone of) `DCC-EX/CommandStation-EX`.
3. Copies the generated header into the cached tree as `myAutomation.h`.
4. Runs `pio run` for a representative board target and reports the real
   compiler's pass/fail and output verbatim.

### Environment overrides

| Variable | Default | Purpose |
|---|---|---|
| `COMMANDSTATION_EX_REF` | `master` | git ref to check out |
| `RAIL_VERIFY_CACHE` | `~/.cache/rail/CommandStation-EX` | cached firmware checkout |
| `RAIL_VERIFY_BOARD` | `mega2560` | PlatformIO environment/board target |
| `RAIL_VERIFY_VENV` | `~/.cache/rail/venv` | venv used for the PlatformIO fallback install |

Run `pio run -d <cache-dir> --list-targets` (or check the cloned repo's own
`platformio.ini`) for the full list of available environments if you need a
different board target — CommandStation-EX (as of this writing) also supports
`uno`, `nano`, `mega2560-eth`, `ESP32`, several Teensy/Nucleo variants, and more.

## What this verified

This script was run against real generated output for all three HAL drivers this
compiler currently emits, confirming the `HAL(driver, firstVpin, numPins,
i2cAddress)` argument shape is correct for each:

- `HAL(MCP23017, 100, 16, 0x20)`
- `HAL(PCF8574, 100, 8, 0x38)`
- `HAL(PCA9685, 108, 16, 0x40)`

alongside ordinary EXRAIL output (`PIN_TURNOUT`, `SEQUENCE`/`THROW`/`DONE`),
all compiling cleanly against upstream `CommandStation-EX` (`master`) for the
`mega2560` target.

**Correction (2026-07-22, found via `examples/fuzz_exrail_ir.rs`):** an
earlier revision of this document (and the compiler's own `HalDriver`
mapping) claimed `HAL(Servo_PCA9685, ...)` as the verified PCA9685 servo
driver form. That identifier does not exist anywhere in
`DCC-EX/CommandStation-EX` — the real class is `PCA9685`
(`PCA9685::create(...)`, see `IO_Servo.h`) — and a real compile attempt
against current `master` fails with `'Servo_PCA9685' has not been
declared`. Whatever the earlier claim was based on, it didn't hold up
against a fresh, reproducible real-firmware compile; `HalDriver::macro_name()`
and this table are now corrected to `PCA9685`. Two more real bugs were
found and fixed the same way in the same session: the renderer's servo
profile strings were uppercase (`MEDIUM`) instead of the real
`PCA9685::ProfileType`'s PascalCase (`Medium`), and `ExrailDefinition::Sensor`
rendered a completely fabricated `SENSOR(id, vpin)` macro — real EXRAIL has
no sensor declaration macro at all (sensors are referenced directly by
VPIN in `AT`/`AFTER`/`IF`); the closest real equivalent, `JMRI_SENSOR(vpin)`,
is used now. This is exactly the failure mode this script (and the fuzzer
built on top of it) exists to catch — all three had passed every existing
unit test, since those only checked for a plausible-looking rendered
string, never a real compile.

## Deferred: direct ecosystem integration

This is deliberately a standalone script today, not wired into `loco-cli` or CI —
running a full Arduino toolchain is a heavier dependency than this project wants
to impose on every `cargo test` or push. Two natural next steps, not implemented
in this round:

- **A `loco-cli verify`/`loco-cli flash` subcommand** wrapping this exact
  workflow directly, so a user never has to leave the CLI to confirm their
  generated output actually compiles (or, eventually, to flash it).
- **Wrapping DCC-EX's own EX-Installer** (`https://github.com/DCC-EX/EX-Installer`)
  for a complete compile-and-flash experience. `share/docs/CONTROLLER_INTEGRATION.md`
  already notes EX-Installer accepts a `myAutomation.h` during its configuration
  workflow and supports saving/restoring configs (see its
  `EX-Installer-Configs` companion repo) — `loco-cli` could eventually drive
  EX-Installer the same way this script drives PlatformIO directly, giving
  users a single command from Rail source to flashed hardware. EX-Installer's
  internal CLI/config schema isn't documented in this repo; that would need its
  own research pass before implementation.

A CI job running this script on every push was considered and explicitly not
adopted yet — it adds real C++ toolchain cost (a full AVR toolchain + firmware
clone) to every push, which the project isn't ready to commit to. Revisit this
once the harness has proven itself over more local runs.
