# Runtime Behaviour

The Rail compiler does **not** produce a standalone executable. It produces a C++ header file (`myAutomation.h`) that is compiled into the DCC-EX CommandStation firmware.

## Execution Model

```mermaid
flowchart LR
    rail["Rail source (.rail)"]
    compiler["loco compiler"]
    header["myAutomation.h"]
    ide["Arduino IDE / PlatformIO"]
    firmware["DCC-EX firmware (.hex/.bin)"]
    mega["Arduino Mega"]
    vm["EXRAIL VM"]

    rail --> compiler
    compiler --> header
    header --> ide
    ide --> firmware
    firmware -->|"upload"| mega
    mega --> vm

    style vm fill:#e67e22,color:#fff
```

```mermaid
sequenceDiagram
    participant Loop as Arduino loop()
    participant VM as EXRAIL VM
    participant Seq as SEQUENCE(task)
    participant Event as Event System

    loop each cycle
        Loop->>VM: check all tasks (max 48)

        loop each active task
            VM->>Seq: fetch instruction at PC

            alt DONE
                Seq-->>VM: return to free pool
            else DELAY
                Seq-->>VM: park until expiry
            else GOTO / CALL
                VM->>Seq: update task PC
            else IF condition
                Seq-->>VM: selected branch
            end
        end

        Loop->>Event: check ON* triggers
        alt trigger fired
            Event->>VM: launch handler task
        end
    end
```

## DCC-EX CommandStation

DCC-EX is an open-source model railroad command station firmware for Arduino-compatible boards (Mega 2560, ESP32, etc.). It generates DCC signals on the track and provides:

- **Track power** (main + programming)
- **DCC packet generation** (address, speed, functions)
- **Sensor input** (occupancy detection)
- **Turnout/signal control** (accessory decoders)
- **WiThrottle protocol** (Wi-Fi throttle control)
- **EXRAIL bytecode VM** (user-programmable automation)

## EXRAIL Bytecode VM

EXRAIL is both a C++ macro language **and** a bytecode virtual machine embedded in CommandStation. The compilation flow:

```
EXRAIL macros (myAutomation.h)
  → C preprocessor expands to bytecode array definitions
  → Arduino compiler produces firmware binary
  → On boot, CommandStation loads bytecode arrays
  → EXRAIL VM executes instructions in sequence
```

The EXRAIL VM is a simple bytecode interpreter with:
- 32767 sequence slots (SEQUENCE 1..32767)
- 32767 device entries each for turnouts, signals, sensors
- Virtual pin system (0-65535) mapping to physical I/O
- Event-driven execution (sensor changes, timeouts, etc.)
- CALL/START/START_SHARED for sub-sequence invocation

## Device Lifecycle

1. **Compile time:** VPINs assigned by [[HardwareAllocation]]
2. **Firmware boot:** Definitions (`TURNOUT(1, 2, 3)`) register hardware bindings
3. **Firmware boot:** `SEQUENCE(0)` (startup) runs once
4. **Runtime:** Event handlers (`ONCHANGE`) fire on sensor/input changes
5. **Runtime:** Sequences, routes, automations execute in their allocated slots
6. **Runtime:** `DONE` terminates a sequence; `FOLLOW` loops it

## Sequence Execution Model

```
SEQUENCE(1) {
    TURNOUT(1, THROW);      // Executes immediately
    DELAY(1000);             // Blocks sequence, not other sequences
    TURNOUT(1, CLOSE);      // Executes after 1 second
    DONE;                    // Terminates sequence
}
```

- Each sequence runs concurrently in its own VM context
- `DELAY` blocks only the current sequence (not other sequences or the main command station loop)
- `DONE` frees the sequence slot
- `CALL` suspends the current sequence until the called sequence completes

## Event System

Events are hardware-triggered callbacks that execute a sequence:

```c++
ONCHANGE(SENSOR, 1) {
    IF(ACTIVE(SENSOR, 1)) {
        TURNOUT(2, THROW);
    }
    DONE;
}
```

Supported triggers (from [[EXRAIL#If Conditions]]): `ONCHANGE`, `ONBUTTON`, `ONCLOSE`, `ONTHROW`, `ONRED`, `ONAMBER`, `ONGREEN`, `ONSENSOR`, `ONACTIVATE`, `ONDEACTIVATE`, `ONTIME`, `ONCLOCKTIME`.

## Loco Control Model

The current implementation has known issues with loco commands (see [[KnownIssues]]):

- **Issue:** Loco movement commands render fabricated dot-syntax (`LOCO(id).FWD()`) that does not compile in real EXRAIL. The correctly-shaped `LocoCommand` variant (implicit loco) is never constructed by any code path — dead code.
- **Issue:** The synthetic `loco` binding injected into every proc body is typed `Ty::Unit` (never `Ty::Loco`), so it provides no device methods.
- **EXRAIL actual syntax:** `FWD(speed)` (implicit after `SETLOCO`), or `XFWD(cab, speed)` (explicit/remote)
- **Proposed fix:** Loco Context design proposal in `share/docs/LOCO_CONTEXT.md`

The proposed model treats loco as **ambient context** flowing through lexical scopes (like `await` in async Rust), with two codegen strategies:

| Strategy | Used When | EXRAIL Output |
|---|---|---|
| **Implicit** | AUTOMATION, route, init SEQUENCE | `SETLOCO(addr)` then `FWD(s)` |
| **Explicit** | ON* handlers | `XFWD(addr, s)` (fully qualified) |

See `share/docs/LOCO_CONTEXT.md` for the full design proposal (870 lines).

## Startup Procedure

1. CommandStation boots, initializes EXRAIL
2. `SEQUENCE(0)` runs (single execution)
3. Device definitions (TURNOUT, SENSOR, etc.) are registered
4. Event handlers are registered
5. Main loop runs: handle DCC, poll inputs, fire events, advance sequences
6. WiThrottle server accepts throttle connections
