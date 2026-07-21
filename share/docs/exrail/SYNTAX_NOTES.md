# EXRAIL Language — Syntax and Semantics Research Notes

**Date**: 2025-07-03
**Status**: Wave 1 — Web Discovery (preliminary)
**Next**: Wave 2 — Community & Real-World Scripts; Wave 3 — C++ Source Code Verification
**Updated**: 2026-07-21 — re-verified against the current compiler and GAP_REGISTER.md. This file's `SERVO_SIGNAL(vpin,
redpos, amberpos, greenpos)` signature (line 425/689, no separate id) turned out to be *correct* — it was SPEC.md
(the later, supposedly more authoritative Wave 5 doc) that had introduced an erroneous 5-parameter form; SPEC.md
has now been fixed to match this file. No other changes made here.

---

## Sources Consulted

1. **Official DCC-EX EXRAIL Command Reference** — https://dcc-ex.com/exrail/exrail-command-reference.html
2. **Official EXRAIL Overview** — https://dcc-ex.com/exrail/overview.html
3. **Sequences Introduction** — https://dcc-ex.com/exrail/getting-started.html
4. **Example Objects and Sequences** — https://dcc-ex.com/exrail/examples.html
5. **Objects Introduction** — https://dcc-ex.com/exrail/creating-elements.html
6. **Tips and Techniques** — https://dcc-ex.com/exrail/tips.html
7. **Cookbook: CALL and RETURN** — https://dcc-ex.com/exrail/cookbooks/editing-tricks/using-call-return.html
8. **Cookbook: Using C++ Macros** — https://dcc-ex.com/exrail/cookbooks/editing-tricks/using-macros.html
9. **New MkDocs Command List** — https://dcc-ex.com/mkdocs-test/products/ex-commandstation/exrail/command-list/
10. **DCC-EX CommandStation-EX GitHub**: EXRAIL2.h (opcode definitions), EXRAILMacros.h, myAutomation.example.h
11. **Legacy EXRAIL Command Reference** — https://dcc-ex.com/legacy-docs/exrail/exrail-command-reference.html

---

## 1. Language Overview

**EXRAIL** = **EX**tended **R**ailroad **A**utomation **I**nstruction **L**anguage.

It is a **domain-specific language (DSL)** embedded in C++ that runs on the DCC-EX CommandStation (EX‑CommandStation) for model railroad automation. It is **not** a standalone language — it is compiled as part of the Arduino C++ sketch via C preprocessor macros.

### Key Properties:
- **Compiled at Arduino build time** — the EXRAIL script lives in `myAutomation.h`, which is `#include`d multiple times by `EXRAILMacros.h` to extract different parts (route IDs, text, opcode bytecode)
- **Executed on a virtual machine** — the script is compiled to a bytecode array (`RMFT2::RouteCode[]`) made of opcode + parameter pairs, then interpreted at runtime
- **Concurrent** — multiple sequences can run simultaneously as separate tasks/threads
- **Event-driven** — sequences can be triggered by sensors, turnouts, signals, time, LCC events, etc.
- **Embedded target** — runs on Arduino Mega, ESP32, STM32 Nucleo with limited RAM (~8KB on Mega)

### Architecture:
- `EXRAILMacros.h` includes `myAutomation.h` multiple times in different macro contexts to build:
  1. Route/Sequence/Automation ID lists
  2. Route code bytecode array
  3. Turnout definitions
  4. Signal definitions
  5. Roster definitions
  6. Message text tables
- The bytecode is interpreted by `RMFT2` class in `EXRAIL2.cpp`
- Each running sequence is an `RMFT2` task instance with its own program counter, loco ID, and state

### Relationship to DCC-EX:
- EXRAIL is a feature of EX‑CommandStation (the DCC-EX command station firmware)
- It provides automation on top of the DCC-EX native command protocol
- EXRAIL commands map to DCC-EX native operations under the hood

---

## 2. Lexical Structure

### 2.1 Character Set
- ASCII (Arduino environment)
- Commands are **case-sensitive and must be UPPERCASE**
- User-provided text (aliases, descriptions) is case-insensitive

### 2.2 Tokens
- Commands (keywords): `ROUTE`, `SEQUENCE`, `AUTOMATION`, `DONE`, `IF`, `FOLLOW`, `THROW`, etc.
- Identifiers (aliases): `ALIAS(MY_TURNOUT, 5)` — must start with `A-Z`, `a-z`, `0-9`, or `_`; may contain numbers; may end with `+` or `-`
- Numbers: integer literals (decimal), **no floating point**
- Strings: double-quoted descriptions `"Coal Yard exit"`
- Punctuation: parentheses `()`, commas `,`, square brackets `[]` for optional params
- Whitespace: spaces and newlines are separators; multiple commands can be on one line

### 2.3 Comments
Two styles, inherited from C++:

```cpp
// Single-line comment — everything after // is ignored

/* Multi-line
   comment block */
```

**Source**: Tips and Techniques page

### 2.4 Number Literals
- Decimal integers only (e.g., `5`, `127`, `10000`)
- **No leading zeros allowed** — C++ treats `010` as octal (= 8 decimal!)
- Speed range: 0–127 (DCC compatible), where 0=stop, 1=emergency stop
- Delay values: milliseconds (e.g., `5000` = 5 seconds)
- Pin IDs: integers (physical pins or virtual pins via I2C expanders)

### 2.5 Reserved Words
Commands (partial list): `ROUTE`, `SEQUENCE`, `AUTOMATION`, `DONE`, `ENDIF`, `FOLLOW`, `CALL`, `RETURN`, `IF`, `IFNOT`, `ELSE`, `AT`, `AFTER`, `DELAY`, `DELAYRANDOM`, `THROW`, `CLOSE`, `RED`, `AMBER`, `GREEN`, `FWD`, `REV`, `STOP`, `SPEED`, `SET`, `RESET`, `LATCH`, `UNLATCH`, `START`, `SENDLOCO`, `SETLOCO`, `AUTOSTART`, `POWERON`, `POWEROFF`, `WAITFOR`, `PAUSE`, `RESUME`, `ENDTASK`, `EXRAIL`, `ENDEXRAIL`, `ALIAS`, `PRINT`, `LCD`, `SERIAL`, `BROADCAST`, `WITHROTTLE`, `ROSTER`, `SIGNAL`, `TURNOUT`, `PIN_TURNOUT`, `SERVO_TURNOUT`, `VIRTUAL_TURNOUT`, `VIRTUAL_SIGNAL`, `SERVO_SIGNAL`, `DCC_SIGNAL`, `NEOPIXEL`, `HAL`, `ONTHROW`, `ONCLOSE`, `ONRED`, `ONAMBER`, `ONGREEN`, `ONCHANGE`, `ONBUTTON`, `ONSENSOR`, `ONACTIVATE`, `ONDEACTIVATE`, `ONOVERLOAD`, `ONCLOCKTIME`, `ONCLOCKMINS`, `ONROTATE`, `ONLCC`, `ONBLOCKENTER`, `ONBLOCKEXIT`, `RESERVE`, `FREE`, `STASH`, `CLEAR_STASH`, `PICKUP_STASH`, `BITMAP_AND`, `BITMAP_OR`, `BITMAP_XOR`, `BITMAP_INC`, `BITMAP_DEC`, `BLINK`, `FADE`, `FON`, `FOFF`, `FTOGGLE`, `XFON`, `XFOFF`, `XFTOGGLE`, `XFWD`, `XREV`, `SAVE_SPEED`, `RESTORE_SPEED`, `ESTOP`, `ESTOPALL`, `JOIN`, `UNJOIN`, `READ_LOCO`, `POM`, `XPOM`, `SERVO`, `SERVO2`, `ROTATE`, `MOVETT`, `WAITFORTT`, `TT_ADDPOSITION`, `DCC_TURNTABLE`, `EXTT_TURNTABLE`, `IFCLOSED`, `IFTHROWN`, `IFRED`, `IFAMBER`, `IFGREEN`, `IFGTE`, `IFLT`, `IFRESERVE`, `IFTIMEOUT`, `IFRANDOM`, `IFSTASH`, `IFSTASHED_HERE`, `IFBITMAP_ALL`, `IFBITMAP_ANY`, `IFLOCO`, `IFRE`, `IFTTPOSITION`, `IFROUTE_ACTIVE`, `IFROUTE_INACTIVE`, `IFROUTE_HIDDEN`, `IFROUTE_DISABLED`, `IF_ALL`, `IF_ANY`, `MOMENTUM`, `INVERT_DIRECTION`, `SPEEDUP`, `SLOWDOWN`, `SPEED_REL`, `DRIVE`, `ANOUT`, `STEALTH`, `STEALTH_GLOBAL`, `KILLALL`, `FORGET`, `LCC`, `LCCX`, `ACON`, `ACOF`, `ONACON`, `ONACOF`, `ONRAILSYNCON`, `ONRAILSYNCOFF`, `ACTIVATE`, `ACTIVATEL`, `DEACTIVATE`, `DEACTIVATEL`, `DCC_SIGNAL`, `DCCX_SIGNAL`, `SERVO_SIGNAL`, `NEOPIXEL_SIGNAL`, `ASPECT`, `ROUTE_ACTIVE`, `ROUTE_INACTIVE`, `ROUTE_HIDDEN`, `ROUTE_DISABLED`, `ROUTE_CAPTION`, `SET_TRACK`, `SET_POWER`, `SETFREQ`, `START_SHARED`, `START_SEND`, `RANDOM_CALL`, `RANDOM_FOLLOW`, `CLEAR_ALL_STASH`, `CLEAR_ANY_STASH`, `FREEALL`, `PLAY_TRACK`, `PLAY_REPEAT`, `PLAY_STOP`, `PLAY_PAUSE`, `PLAY_RESUME`, `PLAY_RESET`, `PLAY_VOLUME`, `PLAY_EQ`, `PLAY_FOLDER`, `CONFIGURE_SERVO`, `BUILD_CONSIST`, `BREAK_CONSIST`, `ESTOP_PAUSE`, `ESTOP_RESUME`, `HAL_IGNORE_DEFAULTS`, `WAIT_WHILE_RED`, `ZTEST`, `ZTEST2`, `ZTEST3`, `JMRI_SENSOR`, `JMRI_SENSOR_NOPULLUP`, `ONTIME`, `PARSE`, `SCREEN`, `LCN`, `MESSAGE`, `AFTEROVERLOAD`, `DELAYMINS`, `DELAYMS`, `BITMAP_SET`, `FOLLOW`, `CALL`, `DONE`, `ENDIF`, `ENDTASK`, `RETURN`

### 2.6 Important Warning About Leading Zeros
> "Do not use leading zeros for any numbers! Any number with a leading zero will be treated as an octal number, so for example `ALIAS(MY_ALIAS, 010)` will assign the value of `8` to MY_ALIAS, not `10`."

This is because EXRAIL is processed through the C++ compiler, which interprets `0`-prefixed numbers as octal.

---

## 3. Data Types

EXRAIL has a **very limited type system** — essentially everything is an `int16_t` at the bytecode level.

| "Type" | Description | Examples |
|--------|-------------|---------|
| **ID** | Integer identifier (for sequences, turnouts, sensors, signals) | `1`, `42`, `101` |
| **VPIN** | Virtual pin number (physical Arduino pin or I2C expander pin) | `22`, `100` (PCA9685), `164` (MCP23017) |
| **Speed** | DCC speed value 0–127 (0=stop, 1=estop) | `0`, `50`, `127` |
| **Delay** | Time in milliseconds | `5000` (5s), `100` (100ms) |
| **Angle** | Servo angle (105–490 typical for PCA9685) | `450`, `110` |
| **String** | Double-quoted description text | `"Coal Yard exit"` |
| **Boolean** | Implicit in `IF(vpin)` — sensor active/inactive | (no boolean literals) |
| **ALIAS** | Named constant | `ALIAS(PLATFORM, 600)` |

### Important: Four distinct ID namespaces
The documentation states: "There are four uses of ID numbers in EXRAIL: AUTOMATION/ROUTE/SEQUENCE IDs, Turnout/Point IDs, Vpins, Virtual block IDs (RESERVE/FREE). Therefore, you can have an AUTOMATION, a turnout/point, a Vpin, and a virtual block all defined with the same ID without issue."

---

## 4. Variables and Aliases

### 4.1 Aliases (Named Constants)
EXRAIL has **no mutable variables**. The only "variable" mechanism is `ALIAS()`, which is a compile-time constant name:

```cpp
ALIAS(COAL_YARD_TURNOUT, 19)
ALIAS(COAL_YARD_SIGNAL_3, 27)

ROUTE(1, "Coal yard exit")
   THROW(COAL_YARD_TURNOUT)
   GREEN(COAL_YARD_SIGNAL_3)
DONE
```

Auto-generated IDs (no value assigned):
```cpp
ALIAS(COAL_YARD_TURNOUT)      // gets a unique negative ID
ALIAS(COAL_YARD_SIGNAL_3)     // gets a unique negative ID
```

**Alias naming rules:**
- Must not be an existing EXRAIL command name or reserved word
- Must start with A-Z, a-z, 0-9 or underscore `_`
- May contain numbers
- Must not contain spaces or special characters
- May end with `+` or `-` (used for arithmetic offsets)

### 4.2 Arithmetic in Parameters
Any numeric parameter can use C++ arithmetic expressions (resolved at compile time):

```cpp
ALIAS(Platform, 600)
IF(Platform)        // = IF(600)
IF(Platform + 1)    // = IF(601)  
IF(Platform + 2)    // = IF(602)
```

Supported operators: `+` `-` `*` `/` `>>` `<<` `&` `|` `!` `~` `?:`

### 4.3 Stash (Runtime Data Storage)
The `STASH`/`PICKUP_STASH`/`CLEAR_STASH` mechanism provides runtime storage for loco IDs. A "stash" is a named slot where a loco address can be stored and later retrieved — essentially a single-value persistent variable:

```cpp
STASH(1)          // store current loco ID in stash slot 1
PICKUP_STASH(1)   // set current loco from stash slot 1
CLEAR_STASH(1)    // clear stash slot 1
IFSTASH(1)        // test if stash slot 1 has a value
IFSTASHED_HERE(1) // test if stash slot 1 contains current loco
```

### 4.4 Flags (Bitmapped State)
Flags provide 256 single-bit state values, accessed via `IF(vpin)`, `SET(vpin)`, `RESET(vpin)`:

```cpp
SET(128)     // set flag 128
RESET(128)   // clear flag 128
IF(128)      // test flag 128
```

Flags share the VPIN namespace. The docs note: "IDs 0-255 are reserved for RESERVE/FREE and LATCH/UNLATCH."

---

## 5. Expressions

EXRAIL does not have general-purpose expressions in the traditional sense. Arithmetic is limited to compile-time constant expressions in parameters.

### 5.1 Compile-Time Arithmetic
```cpp
SPEED(20 + 10)       // equals SPEED(30)
DELAY(5 * 1000)      // equals DELAY(5000)
IF(PLATFORM + 3)     // alias with offset
```

### 5.2 Runtime Conditions (via opcodes)
Runtime conditional logic is expressed through dedicated opcodes, not general expressions:
- `IF(vpin)` — test sensor/latch active
- `IFNOT(vpin)` — test sensor/latch inactive
- `IFGTE(vpin, value)` — analog pin >= value
- `IFLT(vpin, value)` — analog pin < value
- `IFCLOSED(turnout_id)` — test turnout state
- `IFTHROWN(turnout_id)` — test turnout state
- `IFRED(signal_id)` / `IFAMBER` / `IFGREEN` — test signal aspect
- `IFRESERVE(block_id)` — test block reservation
- `IFTIMEOUT` — test if ATTIMEOUT timed out
- `IFRANDOM(percent)` — random chance (1-100)
- `IFSTASH(stash_id)` — test stash has value
- `IFSTASHED_HERE(stash_id)` — test stash contains current loco
- `IFBITMAP_ALL(vpin, mask)` / `IFBITMAP_ANY(vpin, mask)`
- `IF_ROUTE_ACTIVE(id)` / `IF_ROUTE_INACTIVE(id)` / `IF_ROUTE_HIDDEN(id)` / `IF_ROUTE_DISABLED(id)`
- `IFLOCO(loco_id_list...)` — test if current loco matches
- `IFRE(vpin, value)` — test analog pin reading equals value
- `IFTTPOSITION(turntable_id, position)` — test turntable position
- `IF_ALL(vpinList...)` — all VPINs in list active
- `IF_ANY(vpinList...)` — any VPIN in list active

---

## 6. Statements

### 6.1 Sequence Declarations
The top-level constructs:
```cpp
SEQUENCE(id)         // General sequence (not visible to throttles)
ROUTE(id, "desc")    // Route sequence (visible to throttles as button)
AUTOMATION(id, "desc")  // Automation sequence (visible with handoff button)
```

**Sequence ID rules:**
- IDs share the same namespace across SEQUENCE/ROUTE/AUTOMATION
- IDs must be unique across all three types
- Range: 1–32767
- ID 0 is reserved for the startup sequence

### 6.2 Event Handlers
```cpp
ONCLOSE(turnout_id)      // triggered when turnout is closed
ONTHROW(turnout_id)      // triggered when turnout is thrown
ONRED(signal_id)         // triggered when signal turns red
ONAMBER(signal_id)       // triggered when signal turns amber
ONGREEN(signal_id)       // triggered when signal turns green
ONCHANGE(vpin)           // triggered when sensor/input changes state
ONBUTTON(vpin)           // triggered when button is pressed
ONSENSOR(vpin)           // triggered when sensor activates
ONACTIVATE(addr, subaddr)    // triggered on DCC accessory activate
ONDEACTIVATE(addr, subaddr)  // triggered on DCC accessory deactivate
ONOVERLOAD(track_id)     // triggered on track overload
ONCLOCKTIME(hours, mins) // triggered at specific time
ONCLOCKMINS(mins)        // triggered every N minutes
ONTIME(minute_in_day)    // triggered at a minute within the day
ONROTATE(turntable_id)   // triggered when turntable rotates
ONLCC(sender, event)     // triggered on LCC event
ONBLOCKENTER(block_id)   // triggered when loco enters block
ONBLOCKEXIT(block_id)    // triggered when loco exits block
ONRAILSYNCON             // triggered on RailSync on
ONRAILSYNCOFF            // triggered on RailSync off
ONACON(eventid)          // triggered on LCC accessory on
ONACOF(eventid)          // triggered on LCC accessory off
ONBITMAP(vpin)           // triggered on bitmap change
```

### 6.3 Action Commands
```cpp
// Turnouts
THROW(turnout_id)        // throw (divert) a turnout
CLOSE(turnout_id)        // close (straight) a turnout
TOGGLE_TURNOUT(turnout_id) // toggle turnout state

// Signals
RED(signal_id)           // set signal to red
AMBER(signal_id)         // set signal to amber
GREEN(signal_id)         // set signal to green

// Loco control
FWD(speed)               // drive loco forward
REV(speed)               // drive loco reverse
SPEED(speed)             // set speed, maintain direction
STOP                     // stop loco (speed 0)
ESTOP                    // emergency stop (speed 1)
ESTOPALL                 // emergency stop all locos
FON(func)                // turn loco function on
FOFF(func)               // turn loco function off
FTOGGLE(func)            // toggle loco function
SETLOCO(loco_id)         // set current loco address
SENDLOCO(loco_id, sequence_id) // send loco on a sequence

// Track power
POWERON                  // turn track power on
POWEROFF                 // turn track power off
SET_POWER(track, onoff)  // control individual track power

// I/O
SET(vpin)                // set pin HIGH
RESET(vpin)              // set pin LOW
LATCH(vpin)              // latch sensor ON (prevents external changes)
UNLATCH(vpin)            // unlatch sensor
BLINK(vpin, onMs, offMs) // blink an output
FADE(vpin, value, ms)    // fade output (PWM)

// Servos
SERVO(vpin, position, profile)  // move servo to position at speed profile
SERVO2(vpin, position, duration) // move servo over specified duration

// Time
DELAY(ms)                // wait N milliseconds
DELAYMINS(minutes)       // wait N minutes
DELAYRANDOM(min, max)    // wait random time between min-max ms

// Flow control
START(sequence_id)       // start a sequence as new task
START_SHARED(sequence_id)// start shared sequence
START_SEND(sequence_id)  // start and send loco
CALL(sequence_id)        // call another sequence (subroutine)
RETURN                   // return from CALL
FOLLOW(sequence_id)      // branch to sequence (like GOTO)
DONE                     // terminate sequence
ENDTASK                  // terminate current task
PAUSE                    // pause current sequence
RESUME                   // resume current sequence

// Loco speed profile
MOMENTUM(accel, decel)   // set momentum
SPEEDUP(step)            // increase speed by step
SLOWDOWN(step)           // decrease speed by step
SPEED_REL(percent)       // set speed as percentage of current
INVERT_DIRECTION         // reverse direction
SAVE_SPEED               // save current speed
RESTORE_SPEED            // restore saved speed

// Remote loco control (for controlling other locos on layout)
XFWD(cab, speed)         // drive another loco forward
XREV(cab, speed)         // drive another loco reverse
XFON(cab, func)          // turn another loco function on
XFOFF(cab, func)         // turn another loco function off
XFTOGGLE(cab, func)      // toggle another loco function
XSAVE_SPEED(cab)         // save another loco's speed
XRESTORE_SPEED(cab)      // restore another loco's speed
XPOM(cab, cv, value)     // write CV to another loco via POM

// Turntable
ROTATE(turntable_id, position, activity)  // rotate to position
MOVETT(turntable_id, steps, activity)     // move relative steps
ROTATE_DCC(turntable_id, position_id)     // rotate via DCC

// Output
PRINT(msg)               // send message to serial
SERIAL(msg)              // send to serial port
BROADCAST(msg)           // broadcast to all connections
WITHROTTLE(msg)          // send message to throttles
LCD(row, msg)            // display on LCD
SCREEN(display, row, msg)// display on specific screen
LCN(msg)                 // display on LCN
MESSAGE(msg)             // generic message
PARSE(msg)               // parse and execute a command string

// Programming
READ_LOCO                // read loco address from programming track
JOIN                     // connect programming track to main
UNJOIN                   // disconnect programming track
POM(cv, value)           // program on main
FORGET                   // forget current loco

// Block management
RESERVE(block_id)        // reserve a block
FREE(block_id)           // free a block
FREEALL                  // free all blocks

// Stash management
STASH(stash_id)          // store loco in stash
PICKUP_STASH(stash_id)   // retrieve loco from stash
CLEAR_STASH(stash_id)    // clear stash slot
CLEAR_ALL_STASH          // clear all stash slots
CLEAR_ANY_STASH          // clear any stash containing current loco

// Route state management
ROUTE_ACTIVE(id)         // make route active (visible)
ROUTE_INACTIVE(id)       // make route inactive (greyed out)
ROUTE_HIDDEN(id)         // hide route from throttles
ROUTE_DISABLED(id)       // disable route
ROUTE_CAPTION(id, text)  // change route button caption

// Consist
BUILD_CONSIST(loco_id)   // build a consist with current loco + another
BREAK_CONSIST            // break current consist

// LCC
LCC(eventid)             // send LCC event
LCCX(senderid, eventid)  // send LCC event with sender

// Accessory
ACTIVATE(addr, subaddr)  // send DCC accessory activate
DEACTIVATE(addr, subaddr)// send DCC accessory deactivate
ACON(eventid)            // send accessory on (LCC)
ACOF(eventid)            // send accessory off (LCC)

// Sound (DFPlayer)
PLAY_TRACK(vpin, track, volume)
PLAY_REPEAT(vpin, track, volume)
PLAY_STOP(vpin)
PLAY_PAUSE(vpin)
PLAY_RESUME(vpin)
PLAY_RESET(vpin)
PLAY_VOLUME(vpin, volume)
PLAY_EQ(vpin, eqname)
PLAY_FOLDER(vpin, folder)
```

### 6.4 Object Definition Commands
These declare layout objects. They can appear anywhere in the file (EXRAIL extracts them at compile time):

```cpp
// Turnouts
TURNOUT(id, addr, subaddr [, "description"]|HIDDEN)
TURNOUTL(id, linear_addr [, "description"]|HIDDEN)
PIN_TURNOUT(id, vpin [, "description"]|HIDDEN)
SERVO_TURNOUT(id, vpin, activeAngle, inactiveAngle, profile [, "description"]|HIDDEN)
VIRTUAL_TURNOUT(id [, "description"]|HIDDEN)

// Signals
SIGNAL(redpin, amberpin, greenpin)
SIGNALH(redpin, amberpin, greenpin)  // horizontal mounting
VIRTUAL_SIGNAL(id)
DCC_SIGNAL(id, addr, subaddr)
DCCX_SIGNAL(id, redAspect, amberAspect, greenAspect)
SERVO_SIGNAL(vpin, redpos, amberpos, greenpos)
NEOPIXEL_SIGNAL(vpin, redColour, amberColour, greenColour)

// Turntables
DCC_TURNTABLE(id, home_angle [, "description"])
EXTT_TURNTABLE(id, vpin, home_angle [, "description"])
TT_ADDPOSITION(id, position_id, value, angle [, "description"])

// Sensor declarations
JMRI_SENSOR(vpin, count...)
JMRI_SENSOR_NOPULLUP(vpin, count...)

// Loco roster
ROSTER(cab, "name", "funcmap")

// HAL device declarations
HAL(haltype, params...)
HAL_IGNORE_DEFAULTS
```

**Servo profiles**: `Instant`, `Fast`, `Medium`, `Slow`, `Bounce`

---

## 7. Control Flow

### 7.1 Sequential Execution
By default, commands execute in order, top to bottom.

### 7.2 Conditionals

```cpp
IF(vpin)
   // commands if sensor active
ELSE
   // commands if sensor inactive
ENDIF

IFNOT(vpin)
   // commands if sensor inactive
ELSE
   // commands if sensor active
ENDIF
```

Other conditional types use the same IF...ELSE...ENDIF structure:
- `IFCLOSED(turnout_id)` / `IFTHROWN(turnout_id)`
- `IFRED(signal_id)` / `IFAMBER(signal_id)` / `IFGREEN(signal_id)`
- `IFGTE(vpin, value)` / `IFLT(vpin, value)` / `IFRE(vpin, value)`
- `IFRESERVE(block_id)`
- `IFTIMEOUT`
- `IFRANDOM(percent)`
- `IFSTASH(stash_id)` / `IFSTASHED_HERE(stash_id)`
- `IFBITMAP_ALL(vpin, mask)` / `IFBITMAP_ANY(vpin, mask)` / `IFBITMAP_ANY(vpin, mask)`
- `IFLOCO(loco_id_list...)`
- `IFTTPOSITION(turntable_id, position)`
- `IF_ROUTE_ACTIVE(id)` / `IF_ROUTE_INACTIVE(id)` / `IF_ROUTE_HIDDEN(id)` / `IF_ROUTE_DISABLED(id)`
- `IF_ALL(vpinList...)` / `IF_ANY(vpinList...)`

### 7.3 Blocking Waits
```cpp
AT(vpin)                  // wait for sensor to activate
AFTER(vpin, debounceMs)   // wait for sensor activate + deactivate for debounce period
ATTIMEOUT(vpin, timeoutMs)// wait for sensor with timeout
ATGTE(vpin, value)        // wait for analog pin >= value
ATLT(vpin, value)         // wait for analog pin < value
WAITFOR(pin)              // wait for pin state
WAITFORTT(turntable_id)   // wait for turntable to reach position
WAIT_WHILE_RED(signal_id) // wait while signal is red
AFTEROVERLOAD(track_id)   // wait for overload to clear
```

### 7.4 Branching
```cpp
FOLLOW(id)      // unconditional branch (like GOTO) — terminates current sequence flow
CALL(id)        // call subroutine (returns via RETURN)
RETURN          // return from subroutine
```

### 7.5 Loops
Loops are implemented via `FOLLOW(id)` to create an infinite loop:
```cpp
SEQUENCE(2)
  IF(46)
    // do something
  ENDIF
  IF(47)
    // do something else
  ENDIF
  FOLLOW(2)    // loop forever — like "goto 2"
```

### 7.6 Random Branching
```cpp
RANDOM_CALL(seq1, seq2, ...)     // randomly call one of the listed sequences
RANDOM_FOLLOW(seq1, seq2, ...)   // randomly follow one of the listed sequences
```

### 7.7 Termination
```cpp
DONE           // terminate the current sequence/task
ENDTASK        // terminate the current task
ENDIF          // terminate IF block
ENDEXRAIL      // terminate EXRAIL section
```

### 7.8 Nested CALLs
CALL can be nested up to 4 deep (MAX_STACK_DEPTH=4 in source).

---

## 8. Procedures / Functions

### 8.1 CALL/RETURN Mechanism
EXRAIL supports **subroutine calls** between sequences:

```cpp
ROUTE(1, "Platform A")
  CALL(911)
  THROW(1)
  CLOSE(2)
DONE

SEQUENCE(911)
  SERVO(123, 100, Slow)
  PLAY_TRACK(500, 3, 128)
  DELAYRANDOM(5000, 10000)
RETURN   // returns control to caller
```

**Rules:**
- CALL can nest up to 4 levels deep
- If the called sequence executes DONE instead of RETURN, the entire task terminates (no return)
- CALL/FOLLOW can target SEQUENCE, ROUTE, or AUTOMATION (shared ID space)

### 8.2 C++ Macros
Users can define custom macros using C preprocessor `#define`:

```cpp
#define FLIPFLOP(led) \
   BLINK(led,500,500) \
   DELAY(500) \
   BLINK(led+1,500,500)

ONBUTTON(30)
   FLIPFLOP(32)   // expands to BLINK(32,500,500) DELAY(500) BLINK(33,500,500)
   DELAY(4000)
   SERVO(123, 1033, Slow)
DONE
```

Macro limitations:
- Must be a single logical line (use `\` continuation)
- Defined before use
- Parameters are text-substituted at compile time

### 8.3 Multiple File Includes
```cpp
#include "myTurnouts.h"
#include "myShuttle.h"
#include "myAliases.h"
```

Order matters: files are included in the order defined. Startup code must come before includes.

---

## 9. Built-in Commands (Comprehensive Reference)

This section documents the complete EXRAIL command set as of the current version. Commands are grouped by category.

### 9.1 Sequence/Routes/Automations

| Command | Syntax | Description |
|---------|--------|-------------|
| `SEQUENCE` | `SEQUENCE(id)` | Define a general-purpose sequence (not visible to throttles) |
| `ROUTE` | `ROUTE(id, "description")` | Define a route (visible to throttles as button) |
| `AUTOMATION` | `AUTOMATION(id, "description")` | Define an automation (visible with handoff button) |
| `AUTOSTART` | `AUTOSTART` | Mark startup sequence (runs immediately on boot) |
| `DONE` | `DONE` | Terminate current sequence |
| `ENDTASK` | `ENDTASK` | Terminate current task |
| `FOLLOW` | `FOLLOW(id)` | Branch to another sequence (GOTO) |
| `CALL` | `CALL(id)` | Call a sequence as subroutine |
| `RETURN` | `RETURN` | Return from CALL |
| `START` | `START(id)` | Start a sequence as a new concurrent task |
| `START_SHARED` | `START_SHARED(id)` | Start a shared sequence task |
| `START_SEND` | `START_SEND(id)` | Start sequence and send loco |
| `SENDLOCO` | `SENDLOCO(cab, seq_id)` | Send loco to a sequence |
| `KILLALL` | `KILLALL` | Kill all running tasks |
| `RANDOM_CALL` | `RANDOM_CALL(id1, id2, ...)` | Randomly call one of listed sequences |
| `RANDOM_FOLLOW` | `RANDOM_FOLLOW(id1, id2, ...)` | Randomly follow one of listed sequences |

### 9.2 Conditional/Branching

| Command | Syntax | Description |
|---------|--------|-------------|
| `IF` | `IF(vpin)` | Test if sensor/latch is active |
| `IFNOT` | `IFNOT(vpin)` | Test if sensor/latch is inactive |
| `ELSE` | `ELSE` | Execute if IF condition is false |
| `ENDIF` | `ENDIF` | End an IF block |
| `IFCLOSED` | `IFCLOSED(turnout_id)` | Test if turnout is closed |
| `IFTHROWN` | `IFTHROWN(turnout_id)` | Test if turnout is thrown |
| `IFRED` | `IFRED(signal_id)` | Test if signal is red |
| `IFAMBER` | `IFAMBER(signal_id)` | Test if signal is amber |
| `IFGREEN` | `IFGREEN(signal_id)` | Test if signal is green |
| `IFGTE` | `IFGTE(vpin, value)` | Test analog pin >= value |
| `IFLT` | `IFLT(vpin, value)` | Test analog pin < value |
| `IFRE` | `IFRE(vpin, value)` | Test analog pin == value |
| `IFTIMEOUT` | `IFTIMEOUT` | Test if ATTIMEOUT timed out |
| `IFRANDOM` | `IFRANDOM(percent)` | Random chance (1-100) |
| `IFRESERVE` | `IFRESERVE(block_id)` | Test if block is reserved |
| `IFSTASH` | `IFSTASH(stash_id)` | Test if stash has value |
| `IFSTASHED_HERE` | `IFSTASHED_HERE(stash_id)` | Test if stash contains current loco |
| `IFLOCO` | `IFLOCO(id1, id2, ...)` | Test if current loco is in list |
| `IFTTPOSITION` | `IFTTPOSITION(tt_id, pos)` | Test turntable position |
| `IFBITMAP_ALL` | `IFBITMAP_ALL(vpin, mask)` | Test all bits set in bitmap |
| `IFBITMAP_ANY` | `IFBITMAP_ANY(vpin, mask)` | Test any bits set in bitmap |
| `IF_ALL` | `IF_ALL(vpinList...)` | Test all VPINs active |
| `IF_ANY` | `IF_ANY(vpinList...)` | Test any VPIN active |
| `IF_ROUTE_ACTIVE` | `IF_ROUTE_ACTIVE(id)` | Test if route is active |
| `IF_ROUTE_INACTIVE` | `IF_ROUTE_INACTIVE(id)` | Test if route is inactive |
| `IF_ROUTE_HIDDEN` | `IF_ROUTE_HIDDEN(id)` | Test if route is hidden |
| `IF_ROUTE_DISABLED` | `IF_ROUTE_DISABLED(id)` | Test if route is disabled |

### 9.3 Blocking Waits

| Command | Syntax | Description |
|---------|--------|-------------|
| `AT` | `AT(vpin)` | Wait for sensor activation |
| `AFTER` | `AFTER(vpin [, debounceMs])` | Wait for sensor activate + deactivate |
| `ATTIMEOUT` | `ATTIMEOUT(vpin, timeoutMs)` | Wait for sensor with timeout |
| `ATGTE` | `ATGTE(vpin, value)` | Wait for analog pin >= value |
| `ATLT` | `ATLT(vpin, value)` | Wait for analog pin < value |
| `WAITFOR` | `WAITFOR(pin)` | Wait for pin state |
| `WAITFORTT` | `WAITFORTT(turntable_id)` | Wait for turntable to reach position |
| `WAIT_WHILE_RED` | `WAIT_WHILE_RED(signal_id)` | Wait while signal is red |
| `AFTEROVERLOAD` | `AFTEROVERLOAD(track_id)` | Wait for overload to resolve |

### 9.4 Turnout Commands

| Command | Syntax | Description |
|---------|--------|-------------|
| `THROW` | `THROW(turnout_id)` | Throw turnout (divert) |
| `CLOSE` | `CLOSE(turnout_id)` | Close turnout (straight) |
| `TOGGLE_TURNOUT` | `TOGGLE_TURNOUT(turnout_id)` | Toggle turnout state |
| `TURNOUT` | `TURNOUT(id, addr, subaddr [, "desc"]\|HIDDEN)` | Define DCC accessory turnout |
| `TURNOUTL` | `TURNOUTL(id, linear_addr [, "desc"]\|HIDDEN)` | Define DCC accessory turnout (linear) |
| `PIN_TURNOUT` | `PIN_TURNOUT(id, vpin [, "desc"]\|HIDDEN)` | Define pin-operated turnout |
| `SERVO_TURNOUT` | `SERVO_TURNOUT(id, vpin, angle1, angle2, profile [, "desc"]\|HIDDEN)` | Define servo turnout |
| `VIRTUAL_TURNOUT` | `VIRTUAL_TURNOUT(id [, "desc"]\|HIDDEN)` | Define virtual turnout (no hardware) |
| `CONFIGURE_SERVO` | `CONFIGURE_SERVO(vpin, pos1, pos2, profile)` | Configure servo parameters |

### 9.5 Signal Commands

| Command | Syntax | Description |
|---------|--------|-------------|
| `RED` | `RED(signal_id)` | Set signal to red |
| `AMBER` | `AMBER(signal_id)` | Set signal to amber |
| `GREEN` | `GREEN(signal_id)` | Set signal to green |
| `SIGNAL` | `SIGNAL(redpin, amberpin, greenpin)` | Define 3-aspect LED signal |
| `SIGNALH` | `SIGNALH(redpin, amberpin, greenpin)` | Define horizontal signal |
| `VIRTUAL_SIGNAL` | `VIRTUAL_SIGNAL(id)` | Define virtual signal |
| `DCC_SIGNAL` | `DCC_SIGNAL(id, addr, subaddr)` | Define DCC accessory signal |
| `DCCX_SIGNAL` | `DCCX_SIGNAL(id, redAsp, amberAsp, greenAsp)` | Define DCC extended signal |
| `SERVO_SIGNAL` | `SERVO_SIGNAL(vpin, redpos, amberpos, greenpos)` | Define servo semaphore signal |
| `NEOPIXEL_SIGNAL` | `NEOPIXEL_SIGNAL(vpin, redCol, amberCol, greenCol)` | Define neopixel signal |
| `ASPECT` | `ASPECT(address, value)` | Send DCC aspect to accessory address |
| `WAIT_WHILE_RED` | `WAIT_WHILE_RED(signal_id)` | Wait while signal is red |

### 9.6 Loco Control

| Command | Syntax | Description |
|---------|--------|-------------|
| `FWD` | `FWD(speed)` | Drive forward at speed (0-127) |
| `REV` | `REV(speed)` | Drive reverse at speed (0-127) |
| `SPEED` | `SPEED(speed)` | Set speed, maintain direction |
| `STOP` | `STOP` | Stop (speed 0) |
| `ESTOP` | `ESTOP` | Emergency stop (speed 1) |
| `ESTOPALL` | `ESTOPALL` | Emergency stop all locos |
| `SETLOCO` | `SETLOCO(loco_id)` | Set current loco address |
| `SENDLOCO` | `SENDLOCO(cab, seq_id)` | Send loco on a sequence |
| `FORGET` | `FORGET` | Forget current loco |
| `FON` | `FON(func)` | Turn function on (0-28) |
| `FOFF` | `FOFF(func)` | Turn function off |
| `FTOGGLE` | `FTOGGLE(func)` | Toggle function |
| `MOMENTUM` | `MOMENTUM(accel, decel)` | Set momentum values |
| `SPEEDUP` | `SPEEDUP(step)` | Increase speed by amount |
| `SLOWDOWN` | `SLOWDOWN(step)` | Decrease speed by amount |
| `SPEED_REL` | `SPEED_REL(percent)` | Set speed as percentage |
| `INVERT_DIRECTION` | `INVERT_DIRECTION` | Reverse direction |
| `SAVE_SPEED` | `SAVE_SPEED` | Save current speed |
| `RESTORE_SPEED` | `RESTORE_SPEED` | Restore saved speed |
| `XFWD` | `XFWD(cab, speed)` | Drive another loco forward |
| `XREV` | `XREV(cab, speed)` | Drive another loco reverse |
| `XFON` | `XFON(cab, func)` | Turn another loco function on |
| `XFOFF` | `XFOFF(cab, func)` | Turn another loco function off |
| `XFTOGGLE` | `XFTOGGLE(cab, func)` | Toggle another loco function |
| `XSAVE_SPEED` | `XSAVE_SPEED(cab)` | Save another loco's speed |
| `XRESTORE_SPEED` | `XRESTORE_SPEED(cab)` | Restore another loco's speed |
| `BUILD_CONSIST` | `BUILD_CONSIST(loco_id)` | Build consist with another loco |
| `BREAK_CONSIST` | `BREAK_CONSIST` | Break current consist |

### 9.7 Sensor/Input Commands

| Command | Syntax | Description |
|---------|--------|-------------|
| `SET` | `SET(vpin [, count])` | Set output HIGH |
| `RESET` | `RESET(vpin [, count])` | Set output LOW |
| `BLINK` | `BLINK(vpin, onMs, offMs)` | Blink output |
| `FADE` | `FADE(vpin, value, ms)` | Fade output (PWM) |
| `LATCH` | `LATCH(vpin)` | Latch sensor on |
| `UNLATCH` | `UNLATCH(vpin)` | Remove latch |
| `ANOUT` | `ANOUT(vpin, value, param1, param2)` | HAL analog output |
| `DRIVE` | `DRIVE(analogpin)` | Analog drive control |
| `SERVO` | `SERVO(vpin, position, profile)` | Move servo |
| `SERVO2` | `SERVO2(vpin, position, duration)` | Move servo over time |

### 9.8 Turntable Commands

| Command | Syntax | Description |
|---------|--------|-------------|
| `DCC_TURNTABLE` | `DCC_TURNTABLE(id, home_angle [, "desc"])` | Define DCC turntable |
| `EXTT_TURNTABLE` | `EXTT_TURNTABLE(id, vpin, home_angle [, "desc"])` | Define EX-Turntable |
| `TT_ADDPOSITION` | `TT_ADDPOSITION(id, pos_id, value, angle [, "desc"])` | Add turntable position |
| `ROTATE` | `ROTATE(id, position, activity)` | Rotate to position |
| `ROTATE_DCC` | `ROTATE_DCC(id, position_id)` | Rotate via DCC |
| `MOVETT` | `MOVETT(id, steps, activity)` | Move relative steps |
| `WAITFORTT` | `WAITFORTT(id)` | Wait for turntable ready |

### 9.9 Block/Stash/Flag Commands

| Command | Syntax | Description |
|---------|--------|-------------|
| `RESERVE` | `RESERVE(block_id)` | Reserve virtual block |
| `FREE` | `FREE(block_id)` | Free virtual block |
| `FREEALL` | `FREEALL` | Free all blocks |
| `STASH` | `STASH(stash_id)` | Store current loco in stash |
| `PICKUP_STASH` | `PICKUP_STASH(stash_id)` | Retrieve loco from stash |
| `CLEAR_STASH` | `CLEAR_STASH(stash_id)` | Clear stash slot |
| `CLEAR_ALL_STASH` | `CLEAR_ALL_STASH` | Clear all stashes |
| `CLEAR_ANY_STASH` | `CLEAR_ANY_STASH` | Clear stash with current loco |
| `BITMAP_AND` | `BITMAP_AND(vpin, mask)` | Bitwise AND on bitmap |
| `BITMAP_OR` | `BITMAP_OR(vpin, mask)` | Bitwise OR on bitmap |
| `BITMAP_XOR` | `BITMAP_XOR(vpin, mask)` | Bitwise XOR on bitmap |
| `BITMAP_INC` | `BITMAP_INC(vpin)` | Increment bitmap counter |
| `BITMAP_DEC` | `BITMAP_DEC(vpin)` | Decrement bitmap counter |
| `BITMAP_SET` | `BITMAP_SET(vpin, value)` | Set bitmap to value |
| `HAL` | `HAL(type, params...)` | Declare HAL device |

### 9.10 Track Power

| Command | Syntax | Description |
|---------|--------|-------------|
| `POWERON` | `POWERON` | Turn track power on |
| `POWEROFF` | `POWEROFF` | Turn track power off |
| `SET_POWER` | `SET_POWER(track, onoff)` | Control individual track |
| `SET_TRACK` | `SET_TRACK(track, mode)` | Set track mode (MAIN/PROG/JOIN) |
| `SETFREQ` | `SETFREQ(freq)` | Set DC track frequency |
| `ESTOP_PAUSE` | `ESTOP_PAUSE` | Emergency stop + pause |
| `ESTOP_RESUME` | `ESTOP_RESUME` | Resume after estop |

### 9.11 Programming

| Command | Syntax | Description |
|---------|--------|-------------|
| `READ_LOCO` | `READ_LOCO` | Read loco address from programming track |
| `JOIN` | `JOIN` | Connect programming track to main |
| `UNJOIN` | `UNJOIN` | Disconnect programming track |
| `POM` | `POM(cv, value)` | Program CV on main |
| `XPOM` | `XPOM(cab, cv, value)` | Program CV on another loco via POM |

### 9.12 Communication/Display

| Command | Syntax | Description |
|---------|--------|-------------|
| `PRINT` | `PRINT(msg)` | Print to serial |
| `SERIAL` | `SERIAL(msg)` | Send to serial port |
| `SERIAL1`-`SERIAL6` | `SERIALn(msg)` | Send to serial port n |
| `BROADCAST` | `BROADCAST(msg)` | Broadcast to all connections |
| `WITHROTTLE` | `WITHROTTLE(msg)` | Send message to throttles |
| `LCD` | `LCD(row, msg)` | Display on LCD |
| `SCREEN` | `SCREEN(display, row, msg)` | Display on specific screen |
| `LCN` | `LCN(msg)` | Display on LCN |
| `MESSAGE` | `MESSAGE(msg)` | Generic message |
| `PARSE` | `PARSE(msg)` | Parse and execute command string |

### 9.13 Route State Management

| Command | Syntax | Description |
|---------|--------|-------------|
| `ROUTE_ACTIVE` | `ROUTE_ACTIVE(id)` | Set route active (visible/enabled) |
| `ROUTE_INACTIVE` | `ROUTE_INACTIVE(id)` | Set route inactive (greyed out) |
| `ROUTE_HIDDEN` | `ROUTE_HIDDEN(id)` | Hide route from throttles |
| `ROUTE_DISABLED` | `ROUTE_DISABLED(id)` | Disable route |
| `ROUTE_CAPTION` | `ROUTE_CAPTION(id, "new caption")` | Change route button text |

### 9.14 Event Handlers

| Command | Syntax | Description |
|---------|--------|-------------|
| `ONCLOSE` | `ONCLOSE(turnout_id)` | Triggered when turnout closed |
| `ONTHROW` | `ONTHROW(turnout_id)` | Triggered when turnout thrown |
| `ONRED` | `ONRED(signal_id)` | Triggered when signal red |
| `ONAMBER` | `ONAMBER(signal_id)` | Triggered when signal amber |
| `ONGREEN` | `ONGREEN(signal_id)` | Triggered when signal green |
| `ONCHANGE` | `ONCHANGE(vpin)` | Triggered on input change |
| `ONBUTTON` | `ONBUTTON(vpin)` | Triggered on button press |
| `ONSENSOR` | `ONSENSOR(vpin)` | Triggered on sensor activation |
| `ONACTIVATE` | `ONACTIVATE(addr, subaddr)` | Triggered on DCC accessory activate |
| `ONDEACTIVATE` | `ONDEACTIVATE(addr, subaddr)` | Triggered on DCC accessory deactivate |
| `ONACTIVATEL` | `ONACTIVATEL(linear_addr)` | Triggered on DCC linear activate |
| `ONDEACTIVATEL` | `ONDEACTIVATEL(linear_addr)` | Triggered on DCC linear deactivate |
| `ONOVERLOAD` | `ONOVERLOAD(track_id)` | Triggered on track overload |
| `ONCLOCKTIME` | `ONCLOCKTIME(hours, mins)` | Triggered at specific time |
| `ONCLOCKMINS` | `ONCLOCKMINS(mins)` | Triggered every N minutes |
| `ONTIME` | `ONTIME(minute_in_day)` | Triggered at minute of day |
| `ONROTATE` | `ONROTATE(turntable_id)` | Triggered on turntable rotation |
| `ONLCC` | `ONLCC(sender, event)` | Triggered on LCC event |
| `ONBLOCKENTER` | `ONBLOCKENTER(block_id)` | Triggered on block entry |
| `ONBLOCKEXIT` | `ONBLOCKEXIT(block_id)` | Triggered on block exit |
| `ONRAILSYNCON` | `ONRAILSYNCON` | Triggered on RailSync on |
| `ONRAILSYNCOFF` | `ONRAILSYNCOFF` | Triggered on RailSync off |
| `ONACON` | `ONACON(eventid)` | Triggered on LCC accessory on |
| `ONACOF` | `ONACOF(eventid)` | Triggered on LCC accessory off |
| `ONBITMAP` | `ONBITMAP(vpin)` | Triggered on bitmap change |

### 9.15 LCC / Accessory Commands

| Command | Syntax | Description |
|---------|--------|-------------|
| `LCC` | `LCC(eventid)` | Send LCC event |
| `LCCX` | `LCCX(senderid, eventid)` | Send LCC event with sender |
| `ACON` | `ACON(eventid)` | Send accessory on (LCC) |
| `ACOF` | `ACOF(eventid)` | Send accessory off |
| `ACTIVATE` | `ACTIVATE(addr, subaddr)` | Send DCC accessory activate |
| `DEACTIVATE` | `DEACTIVATE(addr, subaddr)` | Send DCC accessory deactivate |
| `ACTIVATEL` | `ACTIVATEL(linear_addr)` | Send DCC linear activate |
| `DEACTIVATEL` | `DEACTIVATEL(linear_addr)` | Send DCC linear deactivate |

### 9.16 Sound Commands (DFPlayer)

| Command | Syntax | Description |
|---------|--------|-------------|
| `PLAY_TRACK` | `PLAY_TRACK(vpin, track, volume)` | Play a track |
| `PLAY_REPEAT` | `PLAY_REPEAT(vpin, track, volume)` | Repeat a track |
| `PLAY_STOP` | `PLAY_STOP(vpin)` | Stop playback |
| `PLAY_PAUSE` | `PLAY_PAUSE(vpin)` | Pause playback |
| `PLAY_RESUME` | `PLAY_RESUME(vpin)` | Resume playback |
| `PLAY_RESET` | `PLAY_RESET(vpin)` | Reset player |
| `PLAY_VOLUME` | `PLAY_VOLUME(vpin, volume)` | Set volume |
| `PLAY_EQ` | `PLAY_EQ(vpin, eqname)` | Set equalizer |
| `PLAY_FOLDER` | `PLAY_FOLDER(vpin, folder)` | Play folder |

### 9.17 Testing/Debug

| Command | Syntax | Description |
|---------|--------|-------------|
| `ZTEST` | `ZTEST(command, testcode...)` | Execute a test command |
| `ZTEST2` | `ZTEST2(command, reply)` | Test with reply check |
| `ZTEST3` | `ZTEST3(command, reply, testcode...)` | Test with reply and test code |
| `STEALTH` | `STEALTH(code...)` | Execute stealth command |
| `STEALTH_GLOBAL` | `STEALTH_GLOBAL(code...)` | Execute global stealth command |

### 9.18 Miscellaneous

| Command | Syntax | Description |
|---------|--------|-------------|
| `ALIAS` | `ALIAS(name [, value])` | Define a named constant |
| `DELAY` | `DELAY(ms)` | Wait milliseconds |
| `DELAYMINS` | `DELAYMINS(minutes)` | Wait minutes |
| `DELAYRANDOM` | `DELAYRANDOM(min_ms, max_ms)` | Wait random time |
| `PAUSE` | `PAUSE` | Pause current task |
| `RESUME` | `RESUME` | Resume current task |
| `EXRAIL` | `EXRAIL` | Start EXRAIL section marker |
| `ENDEXRAIL` | `ENDEXRAIL` | End EXRAIL section marker |
| `HAL` | `HAL(type, params...)` | Declare hardware abstraction layer device |
| `HAL_IGNORE_DEFAULTS` | `HAL_IGNORE_DEFAULTS` | Ignore default HAL devices |
| `ROSTER` | `ROSTER(cab, "name", "funcmap")` | Define loco roster entry |
| `NEOPIXEL` | `NEOPIXEL(vpin, r, g, b [, count])` | Set neopixel color |

---

## 10. Runtime Model

### 10.1 Bytecode Virtual Machine
The compiled EXRAIL script is stored as a byte array `RMFT2::RouteCode[]` with:
- Each instruction = 1 byte opcode + 2 byte operand (3 bytes total)
- When multiple parameters are needed, subsequent parameters use `OPCODE_PAD` (wastes a byte but prevents parameter/opcode confusion)
- The instruction pointer (`progCounter`) advances by 3 bytes per opcode

### 10.2 Task System
- Each running sequence is an `RMFT2` task instance
- Tasks are linked in a chain (`RMFT2::next`)
- Tasks can be created by `START`, `START_SHARED`, `SENDLOCO`, and event handlers
- Tasks can be killed by `KILLALL`, `ENDTASK`, or reaching `DONE`

### 10.3 Sensor Polling
- `EXRAILSensor` class monitors VPINs for changes
- Sensors polled in `loop()` via `EXRAILSensor::checkAll()`
- When a sensor change is detected, an EXRAIL thread is started

### 10.4 Event Handling
- Events (turnout changes, signal changes, etc.) use `LookList` lookup tables
- When an event occurs, a new task is created with the event handler's program counter
- Multiple events of the same type can be queued

---

## 11. Error Handling

### 11.1 Compile-Time Errors
- C++ compiler errors for syntax problems
- `EXRAILAsserts.h` performs compile-time assertions (pin safety, etc.)
- Missing `myAutomation.h` file: no EXRAIL code is compiled (warnings issued)
- `EXRAIL` enabled/disabled via `#ifdef EXRAIL_ACTIVE`

### 11.2 Runtime Errors
- **No explicit error handling in the language** — there are no try/catch or error recovery constructs
- Runtime issues (e.g., ATTIMEOUT) are handled via `IFTIMEOUT` conditional
- Diagnostic logging via `<D EXRAIL ON>` command enables sequence debugging on serial console

### 11.3 Diagnostic Commands (interactive)
- `<D EXRAIL ON/OFF>` — enable/disable EXRAIL sequence logging
- `</PAUSE>` — pause all EXRAIL automation
- `</RESUME>` — resume all automation
- `</>` — display running task information
- `</ START [loco_addr] route_id>` — start route manually
- `</ KILL task_id>` — kill a running process
- `</ RESERVE block_id>` — manually reserve a block
- `</ FREE block_id>` — manually free a block
- `</ LATCH vpin>` — lock sensor on
- `</ UNLATCH vpin>` — unlock sensor

---

## 12. Include / Macro System

### 12.1 C++ #include
EXRAIL supports standard C++ `#include` to split scripts across files:

```cpp
#include "myTurnouts.h"
#include "myAliases.h"
#include "myShuttle.h"
```

**Ordering rules:**
- Startup code must be defined first (before any includes)
- Custom macros must be defined before use
- Files are included in order — dependencies must be respected

### 12.2 C++ #define Macros
Users can define custom "commands" using C preprocessor macros. These are text-substituted at compile time:

```cpp
#define PULSE 50

#define ROKUHANTURNOUT(t, p1, p2, desc, ali) \
PIN_TURNOUT(t, 0, desc) \
ALIAS(ali, t) \
DONE \
ONCLOSE(t) \
  SET(p1) \
  SET(p2) DELAY(PULSE) RESET(p2) \
DONE \
ONTHROW(t) \
  RESET(p1) \
  SET(p2) DELAY(PULSE) RESET(p2) \
DONE

ROKUHANTURNOUT(105, 168, 176, "Yard entrance", YD_E)
```

---

## 13. Semantics — AT/AFTER vs IF

A critical semantic distinction in EXRAIL:

- **AT(vpin)** — **Blocking**: The sequence pauses execution until the sensor activates. The sequence does NOT proceed past this point until the condition is met.
- **AFTER(vpin [, debounce])** — **Blocking**: Waits for sensor to activate AND then deactivate for the debounce period.
- **IF(vpin)** — **Non-blocking**: Tests the sensor state and either executes the IF block or continues. The sequence always advances past the IF/ENDIF.

This is the fundamental difference between "wait for condition" (AT/AFTER) and "test condition" (IF).

---

## 14. Known Contradictions and Ambiguities

### 14.1 Command Case Sensitivity
- **Documented**: "COMMANDS are case sensitive, i.e. they must be in uppercase."
- **However**: The source code shows that `CommandFilter` in `EXRAIL2Parser.cpp` uses `"EXRAIL"_hk` keyword hashing which is case-insensitive for some interactive commands
- **Conclusion**: EXRAIL script commands are case-sensitive (uppercase). Interactive `/` commands may have different rules.

### 14.2 AUTOSTART Behavior (Version Difference)
- **VER 5+**: "No implied AUTOSTART" — you must add `AUTOSTART` keyword explicitly
- **VER 4 and earlier**: The implied AUTOSTART executed everything in myAutomation.h before the first `DONE` automatically on boot
- **Source**: Example Objects and Sequences page

### 14.3 DONE vs ENDIF vs FOLLOW
- Every IF block must end with `ENDIF`
- Every ROUTE/AUTOMATION/SEQUENCE must end with `DONE` or `FOLLOW(id)`
- Every event handler (ON*) must end with `DONE`
- **But**: "There are exceptions to this rule" — e.g., a SEQUENCE using `FOLLOW` for a continuous loop doesn't need `DONE`
- **Source**: Command Reference

### 14.4 ID Namespace Overlap
- "AUTOMATION, ROUTE, and SEQUENCE IDs share the same ID number space"
- But: Turnout IDs, VPINs, and Virtual Block IDs are separate namespaces
- **Implication**: You CAN have sequence 1, turnout 1, and VPIN 1 all at the same time
- **Contradiction**: The documentation says "all IDs simply need to be unique" but then clarifies the namespace separation later

### 14.5 Negative VPIN Values
- "A negative value for a vpin can be used for an active high sensor"
- **Not documented**: Which commands support negative VPINs? The docs show it for AT() and IF() but not consistently across all commands

### 14.6 Resource Limits
- `MAX_FLAGS = 256` (flags 0-255)
- `MAX_STACK_DEPTH = 4` (CALL nesting)
- Sequence IDs: 1-32767
- These limits are documented in the source code but NOT in the official documentation pages

### 14.7 Two Sets of Documentation
- The **Sphinx-based** docs (dcc-ex.com/exrail/) and **MkDocs-based** docs (dcc-ex.com/mkdocs-test/) have different command lists
- Some commands appear in one but not the other (e.g., `ZTEST`, `STEALTH`, `STEALTH_GLOBAL` in the MkDocs version only)
- The MkDocs site explicitly says "currently incomplete"

---

## 15. Quick Reference: Sequence Structure

```
<sequence-type>(<id> [, "description"])
   <command 1>
   <command 2>
   ...
   <command n>
DONE  |  RETURN  |  FOLLOW(<id>)
```

### Example: Complete Automation
```cpp
// Define a 3-aspect signal
SIGNAL(22, 23, 24)    // red=pin22, amber=pin23, green=pin24

// Define a servo turnout
SERVO_TURNOUT(1, 100, 450, 110, Slow, "Main line turnout")

// Define a route
ROUTE(1, "Coal Yard exit")
   RED(22)
   THROW(1)
   DELAY(5000)
   GREEN(24)
DONE

// Define an automation
AUTOMATION(4, "Round in circles")
   AUTOSTART
   FWD(50)
   AT(40)
      STOP
      DELAYRANDOM(5000, 20000)
      GREEN(22)
      DELAY(2500)
      FWD(30)
      AFTER(40)
      RED(22)
   FOLLOW(4)
```

### Example: Sensor-Based Shuttle
```cpp
SEQUENCE(13)
  DELAYRANDOM(10000, 20000)
  FWD(50)
  AT(42)
     STOP
     DELAY(15000)
     REV(20)
  AT(41)
     STOP
     FOLLOW(13)
```

---

## 16. Key Sources for Further Investigation (Wave 3)

1. **EXRAIL2.cpp** — Main bytecode interpreter (opcode execution logic)
2. **EXRAIL2.h** — Opcode definitions, RMFT2 class
3. **EXRAILMacros.h** — Multi-pass compilation of myAutomation.h
4. **EXRAIL2Parser.cpp** — Interactive command parser for `<>` commands
5. **EXRAILSensor.cpp/.h** — Sensor polling for EXRAIL
6. **EXRAILAsserts.h** — Compile-time assertions
7. **EXRAILTest.h** — Built-in test sequences

These files are in https://github.com/DCC-EX/CommandStation-EX/
