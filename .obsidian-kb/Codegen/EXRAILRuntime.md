# EXRAIL Runtime

**Files:** `share/docs/exrail/SPEC.md`, `share/docs/exrail/RUNTIME.md`, `share/docs/exrail/SYNTAX_NOTES.md`, `share/docs/exrail/QUIRKS.md`

EXRAIL is the runtime target of the Rail compiler. It is a C++ macro library embedded in the DCC-EX CommandStation firmware.

## What EXRAIL Is

EXRAIL is **not** a standalone runtime or interpreter. It is:

1. A set of C preprocessor macros (`TURNOUT`, `SENSOR`, `SIGNAL`, `SEQUENCE`, etc.)
2. A bytecode VM embedded in CommandStation that executes the macro-generated arrays
3. An event system for reacting to layout changes

## Compilation Flow

```
Rail source → Rail compiler → myAutomation.h
                                    ↓
                         Arduino IDE / PlatformIO
                                    ↓
                         CommandStation firmware (.hex)
                                    ↓
                         Upload to Arduino Mega/ESP32
                                    ↓
                         EXRAIL VM boots, loads bytecode
                                    ↓
                         Layout automation executes
```

## Memory Layout

The EXRAIL VM allocates device IDs and sequence slots in fixed ranges:

| Resource | ID Range | Total |
|---|---|---|
| Sequences | 1–32767 | 32767 |
| Turnouts | 1–32767 | 32767 |
| Signals | 1–32767 | 32767 |
| Sensors | 1+ | 32767 |
| Virtual Pins | 0–65535 | 65536 |
| Blocks | 0–255 | 256 |
| Stash Slots | 0–255 | 256 |
| DCC Functions | 0–28 | 29 |
| DCC Addresses | 1–511 | 511 |

## Device Definitions

Before use, devices must be declared:

```c++
TURNOUT(id, throw_pin, close_pin);     // Solenoid turnout
SENSOR(id, pin);                        // Occupancy sensor
SIGNAL(id, pin);                        // Signal aspect
```

These macros register the device in the CommandStation's device table and assign physical I/O pins.

## Sequence Execution

```c++
SEQUENCE(1) {
    TURNOUT(1, THROW);         // Immediate
    DELAY(1000);                // Block for 1 second
    TURNOUT(1, CLOSE);         // After delay
    DONE;                       // Free sequence slot
}
```

- Each sequence runs concurrently in its own VM context
- `DELAY` blocks only the current sequence — other sequences and DCC operations continue
- `DONE` frees the sequence slot (max 32767 concurrent sequences)

## Event System

Events are hardware-triggered callbacks:

```c++
ONCHANGE(SENSOR, 1) {
    IF(ACTIVE(SENSOR, 1)) {
        TURNOUT(2, THROW);
    }
    DONE;
}
```

**Supported triggers:** `ONCHANGE`, `ONBUTTON`, `ONCLOSE`, `ONTHROW`, `ONRED`, `ONAMBER`, `ONGREEN`, `ONSENSOR`, `ONACTIVATE`, `ONDEACTIVATE`, `ONTIME`, `ONCLOCKTIME`.

## If Conditions

EXRAIL supports rich conditionals (22+ variants):

`ACTIVE`, `NOTACTIVE`, `CLOSED`, `THROWN`, `RED`, `AMBER`, `GREEN`, `GTE`, `LT`, `RANDOM`, `TIMEOUT`, `RESERVED`, `LOCO`, `STASH`, `STASHEDHERE`, `BITMAPALL`, `BITMAPANY`, `ROUTEACTIVE`, `ROUTEINACTIVE`, `ROUTEHIDDEN`, `ROUTEDISABLED`, `TTPOSITION`, `ALL(...)`, `ANY(...)`.

## Known Quirks

From `share/docs/exrail/QUIRKS.md`:

- **VS Code + C/C++ extension:** EXRAIL macros cause false-positive squigglies. The `#include` approach avoids this.
- **Arduino IDE:** Direct `.ino` inclusion works but recompiles the entire firmware on every Rail change.
- **Sequence IDs:** 0 is reserved for startup. Sequence IDs must be unique across all SEQUENCE/ROUTE/AUTOMATION blocks.
- **DONE is mandatory:** Every sequence, route, automation, and event handler must end with `DONE;` to free its slot.
- **DELAY resolution:** 10ms minimum. `DELAY(0)` causes undefined behavior.
- **CALL semantics:** `CALL(seq_id)` suspends the current sequence until the called sequence completes. Sequences are not re-entrant.

## Related Documentation

- `share/docs/CS_STRUCTURE.md` — DCC-EX CommandStation codebase map (479 lines)
- `share/docs/CONTROLLER_INTEGRATION.md` — EX-Controller/WebThrottle research (307 lines)
- `share/docs/exrail/SPEC.md` — EXRAIL language specification (derived from C++ source)
- `share/docs/exrail/RUNTIME.md` — EXRAIL bytecode VM deep-dive analysis
- `share/docs/exrail/QUIRKS.md` — Undocumented behaviors and cross-check with Rail codegen
- `share/docs/exrail/SYNTAX_NOTES.md` — Preliminary EXRAIL language research notes
- [[Codegen/EXRAIL]] — The EXRAIL IR types used by the Rail compiler
