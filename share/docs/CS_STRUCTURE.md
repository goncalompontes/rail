# CommandStation-EX Codebase Map — EXRAIL Focus

> **Generated:** 2026-07-03  
> **Repository:** [DCC-EX/CommandStation-EX](https://github.com/DCC-EX/CommandStation-EX)  
> **Branch:** master (HEAD: `23df5ae`)  
> **Last EXRAIL commit:** Part of ongoing development by Chris Harlow, Neil McKechnie, Colin Murdoch, Harald Barth, Morten Nielsen

---

## 1. Repository Overview

### Size & Composition
- **Total files:** 259
- **Repository size:** 16 MB
- **Languages:** C++ (61 `.cpp`, 112 `.h`), Markdown (20), Python (1), INI (1), JSON (1)
- **License:** GPL v3

### Build System: **PlatformIO** (with Arduino framework)

| Target Platform | Board | Framework |
|---|---|---|
| AVR (Arduino) | Mega2560, Uno, Nano | Arduino |
| ESP32 | ESP32 Dev Module | Arduino (IDF v4.4.7) |
| STM32 | Nucleo-F411RE, F446RE, F429ZI, etc. | Arduino |
| SAMD21 | Sparkfun SAMD21, Zero | Arduino |
| Teensy | 3.2, 3.5, 3.6, 4.0, 4.1 | Arduino |

**Build config:** `platformio.ini` — `src_dir = .` (flat source), `include_dir = .`

**Key build flags:** `-std=c++17`, `-Wall -Wextra`

**Dependencies:**
- Arduino framework (core)
- `arduino-libraries/Ethernet` + `SPI` (for Mega/UNO with Ethernet)
- `stm32duino/STM32Ethernet` + `STM32duino LwIP` (for STM32 with Ethernet)
- Various WiFi libraries (conditionally included per target)

### Entry Point
- `CommandStation-EX.ino` — Arduino sketch entry point

### Documentation System
- **Sphinx** (`docs/conf.py`, `docs/Makefile`) for general docs
- **Doxygen** (`docs/DoxyfileEXRAIL`) for EXRAIL-specific API docs
- EXRAIL macro documentation is extracted from `///` triple-slash comments in `EXRAIL2MacroBase.h`

---

## 2. EXRAIL-Focused Directory Tree

```
CommandStation-EX/
├── CommandStation-EX.ino          # Arduino entry point
├── platformio.ini                 # Build configuration
├── config.example.h               # User configuration template
├── myAutomation.example.h         # Example EXRAIL automation script
│
├── EXRAIL.h                       # Main EXRAIL header (conditional on EXRAIL_ACTIVE)
├── EXRAIL2.h                      # VM opcodes, RMFT2 class, LookList, SIGNAL_DEFINITION
├── EXRAIL2.cpp                    # Runtime executor (loop2, begin, kill, signals, events)
├── EXRAIL2Parser.cpp              # Command filter & /-command parser (runtime command interceptor)
├── EXRAIL2MacroBase.h             # ALL macro stubs with triple-slash docs (the "grammar" definition)
├── EXRAIL2MacroReset.h            # Undefines all macros between passes
├── EXRAILMacros.h                 # Multi-pass macro engine (the "compiler" — C preprocessor based)
├── EXRAILAsserts.h                # Compile-time assertions for script validation
├── EXRAILSensor.h                 # Debounced EXRAIL sensor monitoring (ONBUTTON, ONSENSOR)
├── EXRAILSensor.cpp               # Sensor state machine implementation
├── EXRAILTest.h                   # Test suite (written in EXRAIL itself)
│
├── KeywordHasher.h                # Compile-time string hasher for keyword matching (_hk)
├── IODevice.h                     # Virtual pin I/O abstraction layer
├── IODevice.cpp                   # I/O device registry and dispatch
├── Turnouts.h / Turnouts.cpp      # Turnout management (called by EXRAIL opcodes)
├── Turntables.h / Turntables.cpp  # Turntable management
├── Stash.h / Stash.cpp            # Stash/loco storage mechanism
├── DCC.h                          # DCC packet generation (locomotive throttle, functions)
├── DCCEXParser.h / .cpp           # Command parser (<> protocol), EXRAIL filter hook
│
├── DIAG.h                         # Diagnostics/logging
├── FSH.h                          # Flash string helpers (PROGMEM abstractions)
├── defines.h                      # Platform-specific defines
├── StringFormatter.h / .cpp       # String formatting utility
│
├── docs/
│   ├── DoxyfileEXRAIL             # Doxygen config for EXRAIL
│   ├── conf.py                    # Sphinx config
│   ├── index.rst                  # Documentation index
│   └── ...
│
├── Release_Notes                  # Release notes
├── README.md                      # Project README
└── * (50+ other files: HW HAL, WiFi, display, IO drivers, etc.)
```

### Out-of-Scope Files (noted but excluded from analysis)

| Category | Files |
|---|---|
| **HAL/IO Device Drivers** | `IO_*.h`, `IO_*.cpp` (MCP23017, PCA9685, Servo, etc.) |
| **DCC Signal Generation** | `DCCWaveform.cpp`, `DCCWaveform.h`, `DCC.cpp`, `DCC.h`, `DCCPacket.h` |
| **WiFi/Network** | `WifiESP32.*`, `WifiInterface.*`, `EthernetInterface.*`, `Websockets.*` |
| **Display** | `Display.*`, `DisplayInterface.*`, `SSD1306Ascii.*`, `LiquidCrystal_I2C.*` |
| **Timers** | `DCCTimer*.cpp` (AVR, ESP, SAMD, STM32, Teensy variants) |

---

## 3. File Inventory Table

### Core EXRAIL Files

| File | Purpose | Key Symbols | Component |
|---|---|---|---|
| `EXRAIL.h` | Conditional include gate. Wraps EXRAIL in `#ifdef EXRAIL_ACTIVE`. Provides `RMFT` class as thin wrapper around `RMFT2`. | `RMFT` (delegates to `RMFT2`), dummy RMFT when inactive | Bootstrap |
| `EXRAIL2.h` | **Central header.** Defines the VM opcode enum (`OPCODE`), task class (`RMFT2`), lookup tables (`LookList`), signal definitions, flag system, and all static data structures. | `OPCODE` (130+ values), `RMFT2` class (main executor), `LookList` (fast lookup), `SIGNAL_DEFINITION`, `thrunger` enum, `BlinkState`, `FEATURE_*` flags, `MAX_FLAGS`, `MAX_STACK_DEPTH` | Core |
| `EXRAIL2.cpp` | **Runtime executor (1784 lines).** Implements the bytecode VM: `begin()` (init, create lookups, define hardware), `loop()` -> `loop2()` (dispatch opcodes), `RMFT2` constructor/destructor (task lifecycle), `skipIfBlock()` (IF/ELSE/ENDIF nesting), `doSignal()` (signal state machine), event dispatch (`turnoutEvent`, `activateEvent`, `blockEvent`, etc.), `thrungeString()` (output routing), `manageRouteState()` | `RMFT2::begin()`, `RMFT2::loop2()`, `RMFT2::RMFT2()` (ctor), `~RMFT2()` (dtor), `LookList::*`, `skipIfBlock()`, `doSignal()`, `thrungeString()`, `killBlinkOnVpin()`, `startNonRecursiveTask()` | Runtime |
| `EXRAIL2Parser.cpp` | **Command filter (370 lines).** Intercepts `<>` commands to implement EXRAIL-specific diagnostics and runtime control (`<D EXRAIL ON>`, `</> STATUS`, `</ PAUSE>`, `</ KILL>`, etc.), LCC discovery protocol, and JMRI route info queries (`<JA>`). | `RMFT2::ComandFilter()`, `RMFT2::parseSlash()` | Parser / Runtime |
| `EXRAIL2MacroBase.h` | **Macro API reference (952 lines).** Defines ALL EXRAIL script macros as empty stubs with triple-slash `///` doxygen comments. This is the canonical "grammar" — every EXRAIL keyword is documented here. Every macro that appears in `myAutomation.h` must have a corresponding entry. | ~130 macro definitions: `ROUTE()`, `AUTOMATION()`, `SEQUENCE()`, `IF()`, `ELSE()`, `ENDIF()`, `AT()`, `AFTER()`, `DELAY()`, `CALL()`, `FOLLOW()`, `RETURN()`, `DONE()`, `THROW()`, `CLOSE()`, `SET()`, `RESET()`, `RED()`, `GREEN()`, `AMBER()`, `START()`, `FWD()`, `REV()`, `SPEED()`, `STOP()`, `ESTOP()`, `FON()`, `FOFF()`, `SAVE_SPEED()`, `RESTORE_SPEED()`, etc. | Grammar Definition |
| `EXRAIL2MacroReset.h` | **Macro cleanup (256 lines).** `#undef`s every EXRAIL macro, then re-includes `EXRAIL2MacroBase.h` for fresh stubs. Used between multi-pass phases in `EXRAILMacros.h`. | — (undefs only) | Build Support |
| `EXRAILMacros.h` | **The "compiler" (782 lines).** Multi-pass C preprocessor engine that includes `myAutomation.h` ~20 times, each pass redefining macros to extract different data. Passes: (1) ALIAS expansion, (1g) STEALTH_GLOBAL, (1h) HAL setup1, (1s) servos/sensors, (1c) compile features detection, (2) route/automation ID lists, (3) route descriptions, (4) PRINT/THRUNGE messages, (5) turnout descriptions, (6) roster IDs, (7) roster names, (8) signal definitions, (9) LCC lookups, (LAST) RouteCode byte array. Each visit redefines macros to emit the right data. | `V(val)` helper (splits int16 into 2 bytes), `RouteCode[]` (the compiled bytecode), `compileFeatures`, `routeIdList[]`, `automationIdList[]`, `rosterIdList[]`, `SignalDefinitions[]`, `rosterNameCount`, `countLCCLookup`, `printMessage()`, `getRouteDescription()`, `getTurnoutDescription()`, `getRosterName()`, `getRosterFunctions()` | Compiler |
| `EXRAILAsserts.h` | **Compile-time validation (186 lines).** Validates the EXRAIL script at build time: duplicate sequence numbers, invalid CALL/FOLLOW targets, pin conflicts with motor shield, speed range checking (0-127), flag range (0-255), LATCH/FREE/RESERVE bounds. Uses `static_assert` and `constexpr` functions. | `seqCount()` constexpr, `unsafePin()` constexpr, `compileTimeSequenceList[]`, `compileTimePinBlackList[]` | Compiler (Validation) |
| `EXRAILSensor.h` / `.cpp` | **Debounced sensor monitor (52+104 lines).** Linked-list of sensors that trigger EXRAIL tasks on state change (ONBUTTON, ONSENSOR, ONBITMAP). Implements debounce with configurable `minReadCount` and `cycleInterval`. | `EXRAILSensor` class, `checkAll()` static, `check()` per-sensor state machine | Runtime |
| `EXRAILTest.h` | **EXRAIL self-tests (292 lines).** Test routes written in EXRAIL that validate features: route state management, WAIT_WHILE_RED, FREEALL, START_SHARED/SEND, SAVE/RESTORE_SPEED, RANDOM_CALL/FOLLOW, CONSIST, bitmap ops, IFLOCO, IF_ANY, IF_ALL, IFSTASHED_HERE, ESTOP_PAUSE/RESUME, ZTEST unit tests. | Routes 7000-9001, `ZTEST()` macros wrapping C++ unit tests | Test |

### Supporting Files (EXRAIL Adjacent)

| File | Purpose | Relevance to EXRAIL |
|---|---|---|
| `KeywordHasher.h` | Compile-time string hasher producing `int16_t` hash values via `_hk` user-defined literal. Used in parser for keyword matching. | Used by `EXRAIL2Parser.cpp` for `"EXRAIL"_hk`, `"ON"_hk`, etc. |
| `IODevice.h` / `.cpp` | Virtual pin I/O abstraction. `read()`, `write()`, `readAnalogue()`, `writeAnalogue()`, `configureInput()`, `configureAnalogIn()`, `isBusy()`. | Every hardware interaction in EXRAIL goes through IODevice. |
| `Turnouts.h` / `.cpp` | Turnout abstraction. `Turnout::setClosed()`, `Turnout::isThrown()`, `Turnout::get()`. | EXRAIL OPCODE_THROW/CLOSE/TOGGLE_TURNOUT/IFTHROWN/IFCLOSED dispatch here. |
| `Turntables.h` / `.cpp` | Turntable abstraction. `Turntable::setPosition()`, `Turntable::getPosition()`, `Turntable::ttMoving()`. | EXRAIL OPCODE_ROTATE/WAITFORTT/IFTTPOSITION dispatch here. |
| `Stash.h` / `.cpp` | Loco ID storage (linked list of stash_id -> loco_id mappings). | Used by EXRAIL STASH/PICKUP_STASH/CLEAR_STASH/IFSTASH/IFSTASHED_HERE opcodes. |
| `DCC.h` | DCC locomotive control. `setThrottle()`, `setFn()`, `getThrottleSpeed()`, `estopAll()`, `writeCVByteMain()`, `saveSpeed()`, `restoreSpeed()`, `forgetLoco()`. | Every loco control opcode (FWD, REV, SPEED, FON, FOFF, POM, etc.) dispatches here. |
| `DCCEXParser.h` / `.cpp` | `<>` command parser. Holds `setRMFTFilter()` hook that EXRAIL registers `ComandFilter` on. | Bridge between serial command parsing and EXRAIL. |
| `CommandDistributor.h` / `.cpp` | Broadcast/message routing to all connected clients. | EXRAIL uses for BROADCAST, MESSAGE, WITHROTTLE output. |
| `DCCConsist.h` / `.cpp` | Consist (multi-loco) management. | EXRAIL OPCODE_CONSIST dispatches here. |
| `defines.h` | Platform definitions, `LONG_ADDR_MARKER`, `HIGHEST_SHORT_ADDR`, `VPIN` type, `TRACK_MODE` enum, `POWERMODE` enum. | Type definitions used by EXRAIL. |
| `FSH.h` | Flash string helpers. `GETHIGHFLASH`, `COPYHIGHFLASH`, `HIGHFLASH`, `HIGHFLASH3` macros for PROGMEM access on AVR vs 32-bit. | EXRAIL `RouteCode[]` is stored in HIGHFLASH3 (far PROGMEM on AVR). |

---

## 4. Key Data Structures & Architecture

### 4.1 The EXRAIL Virtual Machine

EXRAIL is **not compiled to native code**. It is compiled to a custom **bytecode** that runs on a **register-free, stack-light virtual machine** in `RMFT2::loop2()`.

#### Bytecode Format

```
Instruction: [OPCODE (1 byte)] [Operand_LSB (1 byte)] [Operand_MSB (1 byte)]
Total: 3 bytes per instruction
```

- All opcodes are 3 bytes (including 2-byte operand).
- Multi-operand instructions use `OPCODE_PAD` (padding) for subsequent parameters.
- This wastes a byte but ensures operands can never be confused with opcodes during scanning.
- The `V(val)` macro in `EXRAILMacros.h` converts an `int16_t` value to LSB/MSB byte pair.

#### The RouteCode Array

```cpp
const HIGHFLASH3 byte RMFT2::RouteCode[] = {
    OPCODE_ROUTE, V(100),        // ROUTE(100, "description")
    OPCODE_SET, V(42), OPCODE_PAD, V(1),   // SET(42)
    OPCODE_DELAYMS, V(500),      // DELAY(500)
    OPCODE_ENDTASK, 0, 0,        // DONE
    OPCODE_ENDEXRAIL, 0, 0       // terminator
};
```

- Stored in **PROGMEM** (Flash) — on AVR this is far flash (`HIGHFLASH3`), on 32-bit it's just `const`.
- Generated at compile time by the C preprocessor in `EXRAILMacros.h`.
- The array is terminated by `OPCODE_ENDEXRAIL`.

#### Program Counter

- `progCounter` (instance field of `RMFT2`) is a **byte offset** into `RouteCode[]`.
- `GET_OPCODE` macro: `GETHIGHFLASH(RMFT2::RouteCode, progCounter)`
- `SKIPOP` macro: `progCounter += 3`
- `getOperand(n)` reads bytes at `progCounter + 1 + (n * 3)` — i.e. operand `n` is at offset `n*3` from the start of the current instruction's operand field.

### 4.2 OPCODE Enum (130+ Values)

Defined in `EXRAIL2.h`. Organized into categories:

| Category | Opcodes | Count |
|---|---|---|
| **Turnout Control** | `THROW`, `CLOSE`, `TOGGLE_TURNOUT` | 3 |
| **Loco Control** | `FWD`, `REV`, `SPEED`, `SPEEDUP`, `SLOWDOWN`, `SPEED_REL`, `MOMENTUM`, `INVERT_DIRECTION`, `ESTOPALL`, `FORGET`, `CONSIST` | 11 |
| **Function Control** | `FON`, `FOFF`, `FTOGGLE`, `XFON`, `XFOFF`, `XFTOGGLE`, `XFWD`, `XREV` | 8 |
| **Speed Save/Restore** | `SAVE_SPEED`, `RESTORE_SPEED`, `XSAVE_SPEED`, `XRESTORE_SPEED` | 4 |
| **Signal Control** | `RED`, `GREEN`, `AMBER`, `DRIVE`, `WAIT_WHILE_RED`, `ASPECT`, `DCCACTIVATE` | 7 |
| **Output Control** | `SET`, `RESET`, `BLINK`, `SERVO`, `NEOPIXEL`, `ANOUT` (=SERVO), `FADE` (=SERVO), `BITMAP_AND/OR/XOR/INC/DEC` | 10+ |
| **Sensor Wait** | `AT`, `ATGTE`, `ATLT`, `AFTER`, `AFTEROVERLOAD`, `ATTIMEOUT1`, `ATTIMEOUT2` | 7 |
| **Timing** | `DELAY`, `DELAYMINS`, `DELAYMS`, `RANDWAIT` | 4 |
| **Flow Control** | `IF`, `IFNOT`, `IFGTE`, `IFLT`, `IFRANDOM`, `IFRED`, `IFAMBER`, `IFGREEN`, `IFCLOSED`, `IFTHROWN`, `IFLOCO`, `IFSTASH`, `IFSTASHED_HERE`, `IFTIMEOUT`, `IFRESERVE`, `IFRE`, `IFBITMAP_ALL/ANY`, `IF_ROUTE_ACTIVE/INACTIVE/HIDDEN/DISABLED`, `IFTTPOSITION`, `IF_ALL`, `IF_ANY`, `ELSE`, `ENDIF` | 24+ |
| **Subroutine** | `FOLLOW` (goto), `CALL`, `RETURN`, `RANDOM_FOLLOW`, `RANDOM_CALL` | 5 |
| **Task Management** | `START`, `START_SHARED`, `START_SEND`, `SENDLOCO`, `SETLOCO`, `SETFREQ`, `ENDTASK`, `KILLALL`, `PAUSE`, `RESUME`, `AUTOSTART` | 11 |
| **Section Control** | `RESERVE`, `FREE`, `FREEALL`, `LATCH`, `UNLATCH` | 5 |
| **Stash** | `STASH`, `CLEAR_STASH`, `CLEAR_ALL_STASH`, `CLEAR_ANY_STASH`, `PICKUP_STASH` | 5 |
| **Power/Track** | `POWERON`, `POWEROFF`, `SET_POWER`, `SET_TRACK`, `JOIN`, `UNJOIN` | 6 |
| **DCC Programming** | `POM`, `XPOM`, `READ_LOCO1`, `READ_LOCO2` | 4 |
| **Event Catchers** | `ONCLOSE`, `ONTHROW`, `ONACTIVATE`, `ONDEACTIVATE`, `ONRED`, `ONAMBER`, `ONGREEN`, `ONCHANGE`, `ONTIME`, `ONCLOCKTIME`, `ONROTATE`, `ONOVERLOAD`, `ONBLOCKENTER`, `ONBLOCKEXIT`, `ONRAILSYNCON/OFF`, `ONLCC`, `ONACON`, `ONACOF`, `ONBUTTON`, `ONSENSOR`, `ONBITMAP` | 21+ |
| **Definitions** | `ROUTE`, `AUTOMATION`, `SEQUENCE`, `TURNOUT`, `SERVOTURNOUT`, `PINTURNOUT`, `DCCTURNTABLE`, `EXTTTURNTABLE`, `TTADDPOSITION`, `SIGNAL`, `SIGNALH`, `DCC_SIGNAL`, `DCCX_SIGNAL`, `SERVO_SIGNAL`, `NEOPIXEL_SIGNAL`, `VIRTUAL_SIGNAL`, `ROSTER`, `LCC`, `LCCX`, `ACON`, `ACOF`, `STEALTH_GLOBAL` | 20+ |
| **Output** | `PRINT`, `BROADCAST`, `PARSE`, `SERIAL[1-6]`, `MESSAGE`, `WITHROTTLE`, `LCN`, `LCD`, `SCREEN` | 10+ |
| **Other** | `PAD` (padding), `ENDEXRAIL` (terminator), `STEALTH` (raw C++ embed) | 3 |

**IF-type opcodes** are placed after `IF_TYPE_OPCODES` marker so `skipIfBlock()` can identify them as nesting-level incrementers by the check `opcode > IF_TYPE_OPCODES`.

### 4.3 The RMFT2 Task System

Each running EXRAIL program is an `RMFT2` instance (a "task"). Tasks form a **circular linked list** (ring buffer):

```
loopTask ──> Task A ──> Task B ──> Task C ──> Task A (ring)
```

**Key fields per task instance:**

| Field | Type | Purpose |
|---|---|---|
| `next` | `RMFT2*` | Next task in ring |
| `progCounter` | `int` | Byte offset into `RouteCode[]` |
| `loco` | `uint16_t` | Loco DCC address (0 = none) |
| `invert` | `bool` | Invert FWD/REV direction flag |
| `taskId` | `byte` | Unique task ID (index into flags[], 0-255) |
| `delayStart` / `delayTime` | `unsigned long` | Non-blocking delay mechanism |
| `blinkPin` / `blinkState` | `VPIN` / `BlinkState` | Blink task state machine |
| `stackDepth` | `byte` | CALL stack depth (max 4) |
| `callStack[4]` | `int` | Return addresses for CALL/RETURN |
| `onEventStartPosition` | `int` | PC of event handler (for recursion detection) |
| `pauseSpeed` | `byte` | Saved speed for PAUSE/RESUME |
| `timeoutStart` / `waitAfter` | `unsigned long` | Timing for ATTIMEOUT/AFTER |

**Task lifecycle:**
1. `new RMFT2(progCounter, loco, invert)` — created, chained into ring, task flag allocated
2. `loop()` → calls `loopTask->loop2()` in round-robin — one task per `loop()` call
3. `kill()` — `delete this;` removes from ring, releases task flag, estops loco
4. `~RMFT2()` — destructor handles cleanup

**Event handler tasks** (ONTHROW, ONCLOSE, ONSENSOR, etc.) are created via `startNonRecursiveTask()` which prevents duplicate handlers for the same (event, loco) pair.

**Pausing:** When `PAUSE` is executed, `pausingTask` is set. Only that task gets service; all others have their locos stopped. `RESUME` restores all speeds.

### 4.4 The Flag System

A flat array of 256 bytes:

```cpp
static byte flags[MAX_FLAGS];  // 256 bytes
```

Each byte is a bitmask:

| Bit | Flag | Purpose |
|---|---|---|
| 0x80 | `SECTION_FLAG` | Block/section reserved |
| 0x40 | `LATCH_FLAG` | Sensor latched (stays "on" until unlatched) |
| 0x20 | `TASK_FLAG` | Task ID in use |
| 0x0C | `SIGNAL_MASK` | Signal state (RED=0x08, AMBER=0x0C, GREEN=0x04) |

**Note:** Flags serve **multiple purposes** depending on context — section reservation, latch state, task ID allocation, and signal state tracking. This is a memory optimization for constrained AVR devices.

### 4.5 LookList — Event Dispatch Tables

```cpp
class LookList {
    int16_t m_size;          // capacity
    int16_t m_loaded;        // current count
    int16_t * m_lookupArray; // event IDs
    int16_t * m_resultArray; // program counter offsets
    LookList* m_chain;       // for chaining (overflow/extensions)
};
```

Built in `RMFT2::begin()` by scanning `RouteCode[]` for event-catcher opcodes. Supports chaining for lookups that exceed initial allocation.

**Lookup tables created at startup:**

| Lookup | Opcodes | Purpose |
|---|---|---|
| `routeLookup` | ROUTE, AUTOMATION, SEQUENCE | Find PC from route ID (for START, CALL, FOLLOW) |
| `signalLookup` | Signal IDs from SignalDefinitions[] | Find signal slot from signal VPIN |
| `onThrowLookup` | ONTHROW | Event: turnout thrown |
| `onCloseLookup` | ONCLOSE | Event: turnout closed |
| `onActivateLookup` | ONACTIVATE | Event: DCC accessory activated |
| `onDeactivateLookup` | ONDEACTIVATE | Event: DCC accessory deactivated |
| `onRedLookup` | ONRED | Event: signal turns red |
| `onAmberLookup` | ONAMBER | Event: signal turns amber |
| `onGreenLookup` | ONGREEN | Event: signal turns green |
| `onChangeLookup` | ONCHANGE | Event: sensor changes |
| `onClockLookup` | ONTIME / ONCLOCKTIME | Event: fastclock time match |
| `onOverloadLookup` | ONOVERLOAD | Event: track overload |
| `onBlockEnterLookup` | ONBLOCKENTER | Event: loco enters block (optional) |
| `onBlockExitLookup` | ONBLOCKEXIT | Event: loco exits block (optional) |
| `onRotateLookup` | ONROTATE | Event: turntable rotates (optional) |
| `onRailSyncOnLookup` | ONRAILSYNCON | Event: booster signal received (optional) |
| `onRailSyncOffLookup` | ONRAILSYNCOFF | Event: booster signal lost (optional) |
| `onLCCLookup[]` | ONLCC | Event: LCC message (separate mechanism) |

### 4.6 Signal System

```cpp
enum SignalType {
    sigtypeVIRTUAL,        // No hardware, software-only signal
    sigtypeSIGNAL,         // 3-pin LED signal, LOW = on
    sigtypeSIGNALH,        // 3-pin LED signal, HIGH = on
    sigtypeDCC,            // DCC accessory packet (short address)
    sigtypeDCCX,           // DCC extended accessory (aspect-based)
    sigtypeSERVO,          // Servo-driven signal
    sigtypeNEOPIXEL,       // Neopixel RGB signal (2 slots = RG + B)
    sigtypeContinuation,   // Second slot for neopixel blue channel
    sigtypeNoMoreSignals   // Terminator
};

struct SIGNAL_DEFINITION {
    SignalType type;
    VPIN id;
    VPIN redpin, amberpin, greenpin;  // Meanings vary by type
};
```

- Signals are defined in a `SIGNAL_DEFINITION[]` table generated at compile time.
- Signal state is tracked in `flags[]` using `SIGNAL_MASK` bits (RED/AMBER/GREEN).
- `doSignal()` dispatches to the right hardware handler and fires ONRED/ONAMBER/ONGREEN events.

### 4.7 The "Compiler" — Multi-Pass Preprocessor Engine

This is the most unusual part of the architecture. `EXRAILMacros.h` includes `myAutomation.h` **~20 times**, each time redefining the macros to extract different information:

| Pass # | What it Extracts | Data Structure |
|---|---|---|
| 1 | ALIAS definitions (numeric constants) | const int definitions |
| 1g | STEALTH_GLOBAL code | Raw C++ injected in global scope |
| 1h | HAL device creation | `exrailHalSetup1()` function |
| 1s | CONFIGURE_SERVO, JMRI_SENSOR groups | `exrailHalSetup2()` function, `SensorGroup::doExrailSensorGroup()` |
| 1c | Compile-time feature detection | `compileFeatures` bitmask |
| 2 | Route/Automation IDs | `routeIdList[]`, `automationIdList[]` |
| 2a | Automation IDs (separate) | `automationIdList[]` |
| 3 | Route/Automation descriptions | `getRouteDescription()` switch |
| 4 | PRINT/BROADCAST/MESSAGE/LCD/SERIAL/IFLOCO/IF_ALL/IF_ANY text + STEALTH/ZTEST code | `printMessage()` switch |
| 5 | Turnout descriptions | `getTurnoutDescription()` switch |
| 5b | Turntable descriptions | `getTurntableDescription()` switch |
| 5c | Turntable position descriptions | `getTurntablePositionDescription()` switch |
| 6 | Roster IDs | `rosterNameCount`, `rosterIdList[]` |
| 7 | Roster names | `getRosterName()` switch |
| 7b | Roster functions | `getRosterFunctions()` switch |
| 8 | Signal definitions | `SignalDefinitions[]` array |
| 9 | LCC event count | `countLCCLookup`, `onLCCLookup[]` |
| **LAST** | **RouteCode bytecode** | `RouteCode[]` — the compiled program |

Between each pass, `EXRAIL2MacroReset.h` is included to `#undef` all macros and restore the base stubs.

### 4.8 Compile-Time Validation (EXRAILAsserts.h)

All validation happens at compile time via `static_assert`. Checks include:

- **Duplicate sequence IDs** — constexpr `seqCount()` scans `compileTimeSequenceList[]`
- **Invalid CALL/FOLLOW/START targets** — target must exist in sequence list
- **Pin conflicts** — `unsafePin()` checks against `compileTimePinBlackList[]` (motor shield pins + defaults)
- **Speed range** — FWD/REV/SPEED: 0-127; SPEEDUP/SLOWDOWN: 0-127; SPEED_REL: 1-500
- **Flag range** — LATCH/UNLATCH/RESERVE/FREE/IFRESERVE: 0-255
- **DCC address range** — ASPECT: address <= 2044

### 4.9 The Stash System

`Stash` is a simple linked list of `(stash_id, loco_id)` pairs:

```cpp
class Stash {
    static Stash* first;
    Stash* next;
    int16_t stashId;
    int16_t locoId;
};
```

- Used by EXRAIL opcodes `STASH(id)` / `PICKUP_STASH(id)` / `CLEAR_STASH(id)` / `IFSTASH(id)` / `IFSTASHED_HERE(id)`
- Maximum stash ID is `maxStashId` (from `RMFT2`).
- `Stash::get(stash_id)` returns the loco ID (negative = invert flag encoded by caller).

### 4.10 Threading Model

- **Single-threaded** cooperative multitasking within the Arduino `loop()`.
- `RMFT2::loop()` calls `EXRAILSensor::checkAll()` once per cycle to poll debounced sensors.
- Then calls `loopTask->loop2()` on one task per `loop()` invocation (round-robin via `loopTask=loopTask->next`).
- Each `loop2()` call executes **one instruction** (one `switch` case). If the instruction blocks (e.g. `AT`, `DELAY`), the method returns early via `delayMe()` + `return;` — the program counter stays unchanged.
- No preemption. No interrupts for EXRAIL execution. Sensor polling is time-sliced across cycles.

---

## 5. Architecture Observations

### Key Insight: Not a Traditional Compiler

EXRAIL does not perform parsing in the traditional sense. There is:
- **No lexer** — the C preprocessor tokenizes the script
- **No parser** — the C preprocessor provides the syntactic structure
- **No AST** — the `RouteCode[]` byte array IS the "IR", generated directly by macros
- **No separate compilation target** — the entire "compilation" happens during C++ compilation

The "EXRAIL language" is a set of C preprocessor macros. A user writes `myAutomation.h` using these macros. The C preprocessor, invoked by the C++ compiler, expands them into bytecode and metadata tables embedded in the firmware binary.

### Memory Constraints-Driven Design

The entire architecture is shaped by Arduino AVR constraints (2KB RAM, 256KB Flash):
- RouteCode in PROGMEM (Flash), not RAM
- LookList uses RAM but is sized at startup by scanning PROGMEM
- 256-byte flag array serves multiple roles (section, latch, task ID, signal state)
- Ring buffer of tasks avoids dynamic allocation per dispatch
- No heap fragmentation issues from task creation (RMFT2 is fixed size, linked list)

### Event System is PC-Based, Not Callback-Based

Event handlers (ONTHROW, ONCLOSE, etc.) don't register function pointers. They register **program counter offsets** into `RouteCode[]`. When an event fires, `startNonRecursiveTask()` creates a new `RMFT2` task at that PC. This means event handlers are full EXRAIL programs that run in their own task context.

### Feature Flag System

Compile-time features are detected in pass 1c and OR'd into `compileFeatures`:

```cpp
const byte RMFT2::compileFeatures = 0
    | FEATURE_SIGNAL   // if any SIGNAL macro used
    | FEATURE_LCC      // if any LCC macro used
    | FEATURE_ROSTER   // if any ROSTER macro used
    | FEATURE_ROUTESTATE // if any ROUTE_ACTIVE/INACTIVE/HIDDEN used
    | FEATURE_BLINK    // if any BLINK used
    | FEATURE_SENSOR   // if any ONBUTTON/ONSENSOR used
    | FEATURE_BLOCK    // if any ONBLOCKENTER/EXIT used
;
```

This allows the runtime to skip feature code entirely when the feature isn't used, saving Flash on constrained devices.

### Registration of "Built-in Commands"

There are no "built-in commands" in the traditional sense. Every EXRAIL operation is an opcode in the VM. Macros expand to opcodes directly:

```cpp
// User writes:
THROW(42)

// Macro expands to:
OPCODE_THROW, V(42),

// Runtime executes:
case OPCODE_THROW:
    Turnout::setClosed(operand, false);
    break;
```

The "command dispatch" is the `switch` statement in `RMFT2::loop2()` — 130+ cases implementing every opcode.

### Script Entry Points

The user's EXRAIL script is in `myAutomation.h`. This file is:
1. Included ~20 times by `EXRAILMacros.h` during compilation
2. Each pass redefines macros to extract different facets
3. The user creates this file (or copies `myAutomation.example.h`)

The actual "compilation" is triggered by including `EXRAILMacros.h` from `EXRAIL.h`, which is guarded by `#ifdef EXRAIL_ACTIVE`.

---

## Files to Read Before Modifying EXRAIL

If extending the EXRAIL language, you need:

1. **`EXRAIL2MacroBase.h`** — Add the new macro stub with docs
2. **`EXRAIL2MacroReset.h`** — Add `#undef` for the new macro
3. **`EXRAILMacros.h`** — Add the code-generation macro definition (at least in the LAST pass)
4. **`EXRAIL2.h`** — Add new OPCODE enum value
5. **`EXRAIL2.cpp`** — Add `case OPCODE_NEW:` to the `loop2()` switch
6. **`EXRAIL2Parser.cpp`** — If a runtime command is needed
7. **`EXRAILAsserts.h`** — Add compile-time validation for the new macro if applicable

---

*End of codebase map.*
