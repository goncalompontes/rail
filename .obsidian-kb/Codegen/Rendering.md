# Rendering — EXRAIL IR to C++ Header

**File:** `loco-core/src/codegen/render/mod.rs`

The renderer produces a complete `myAutomation.h` file from [[Codegen/EXRAIL|ExrailProgram]].

```mermaid
flowchart LR
    subgraph Input["Input"]
        ep["ExrailProgram"]
    end

    subgraph Render["write_to_file()"]
        guard["#ifndef MYAUTOMATION_H"]
        include['#include "EXRAIL2.h"']
        defs["Device definitions"]
        seq["SEQUENCE blocks"]
        routes["ROUTE blocks"]
        autos["AUTOMATION blocks"]
        handlers["ON* event handlers"]

        guard --> include --> defs --> seq
        seq --> routes
        routes --> autos
        autos --> handlers
    end

    subgraph Wiring["Wiring Report"]
        wr["wiring_report.txt"]
    end

    ep --> defs
    ep --> seq
    ep --> routes
    ep --> autos
    ep --> handlers
    handlers --> h_file
    ep -.-> wr

    subgraph Output["Output"]
        h_file["myAutomation.h"]
    end

    style Render fill:#4a6fa5,color:#fff
```

## Output Structure

```c++
#ifndef MY_AUTOMATION_H
#define MY_AUTOMATION_H

#include "EXRAIL2.h"

// Device definitions
TURNOUT(1, 2, 3);
SENSOR(1, 4);
// ...

// Sequences / Routes / Automations
SEQUENCE(1) {
    // ... instructions ...
    DONE;
}

// Event handlers
ONCHANGE(SENSOR, 1) {
    // ... instructions ...
}

#endif
```

## Sub-Modules

| Module | Responsibility |
|---|---|
| `render/definitions.rs` | `ExrailDefinition` → C++ macro invocation |
| `render/events.rs` | `EventTrigger` → `ON*` macro |
| `render/statements.rs` | `ExrailStmt` → instruction macro |

## Formatting Details

- `#ifndef` guard derived from project name
- Definitions sorted by kind (turnouts, sensors, signals, etc.)
- Each sequence/route/automation ends with `DONE;`
- Event handlers are placed last

## Second Output: Wiring Report

Alongside `myAutomation.h`, the build command produces `wiring_report.txt` — a human-readable summary of which devices are connected to which board/pin. This is generated from `AllocationResult` data.

## Known Rendering Bugs

From `share/docs/COMPILER_REVIEW.md`:

| Bug | Impact |
|---|---|
| Loco commands render `LOCO(id).FWD()` | Fabricated dot-syntax — not valid EXRAIL |
| Signal definitions render Rust `Debug` strings | `SIGNAL(Standard, 25)` emits Rust enum name as C++ token |
| Multiple opcode spelling mismatches | `IFRESERVED`/`IFSTASHEDHERE`/`IFBITMAPALL` vs correct `IFRESERVE`/`IFSTASHED_HERE`/`IFBITMAP_ALL` |
| `POM` mismatches real macro shape | Emits `POM(cab, cv, value)` but real EXRAIL has `POM(cv, value)` (uses current loco) |
| `ROSTER` wrong arity/types | Emits `ROSTER(id, address, "name")` — real grammar is `ROSTER(id, "name", "funcmap")` |
| `ONTIME`/`ONCLOCKTIME` args transposed | IR has `ONCLOCKTIME` as single-arg, `ONTIME` as two-arg — the real macros are the opposite |
| Event handler bodies always stubbed | Every `ON*` trigger emits `// TODO: handler body` followed by `DONE` |
| No string escaping | Device names/descriptions interpolated directly into C string literals — potential injection surface |
