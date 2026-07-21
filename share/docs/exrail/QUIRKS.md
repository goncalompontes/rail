# EXRAIL Implementation Quirks & Undocumented Behaviors

**Date**: 2026-07-03
**Source**: Direct code analysis of CommandStation-EX repository
**Updated**: 2026-07-21 — added §5, a cross-check of our own codegen (`loco-core/src/codegen/render/statements.rs`)
against the opcode names documented here and in SPEC.md. Everything else in this file was re-verified against
the current compiler and is still accurate; no other corrections were needed.

---

## 1. Undocumented Behaviors

### 1.1 IFRESERVE Has Side Effects

**Documented behavior:** `IFRESERVE(block_id)` — "Test if block is reserved"

**Actual behavior** (`EXRAIL2.cpp:898-901`):
```cpp
case OPCODE_IFRESERVE: // do block if we successfully RERSERVE
    if (!getFlag(operand,SECTION_FLAG)) setFlag(operand,SECTION_FLAG);
    else skipIf=true;
    break;
```

`IFRESERVE` is **test-and-set**: if the block is not reserved, it **reserves it** AND continues into the IF block. The IF block only executes when the reservation succeeds. If already reserved, `skipIf=true` skips the block. This is "test-and-reserve" semantics, not a pure test. The comment even says "do block if we successfully RERSERVE" (note the spelling).

**Contrast with RESERVE** (`EXRAIL2.cpp:705-712`):
```cpp
case OPCODE_RESERVE:
    if (getFlag(operand,SECTION_FLAG)) {
      if (loco) DCC::setThrottle(loco,1,DCC::getThrottleDirection(loco));
      delayMe(500);
      return;              // BLOCKING — busy-waits
    }
    setFlag(operand,SECTION_FLAG);
    break;
```

`RESERVE` is **blocking** — it estops the loco and retries after 500ms. `IFRESERVE` is **non-blocking** but has test-and-set semantics. Neither is a pure test.

### 1.2 AFTER Automatically Inserted After AT

The `AFTER` macro in `EXRAILMacros.h:520`:
```cpp
#define AFTER(sensor_id,timer...) OPCODE_AT,V(sensor_id),OPCODE_AFTER,V(sensor_id),OPCODE_PAD,V(#timer[0]?timer+0:500),
```

The macro silently emits both `OPCODE_AT` AND `OPCODE_AFTER` in sequence. The runtime code at `EXRAIL2.cpp:758-768` has a comment confirming:
```cpp
case OPCODE_AFTER: // waits for sensor to hit and then remain off for x mS.
    // Note, this must come after an AT operation, which is
    // automatically inserted by the AFTER macro.
```

This means `AFTER` is not a standalone wait — it's an "AT + debounce" compound. User code must never use `OPCODE_AFTER` without a preceding `OPCODE_AT`.

### 1.3 ATTIMEOUT is a Two-Opcode Sequence

`ATTIMEOUT` splits into `OPCODE_ATTIMEOUT1` and `OPCODE_ATTIMEOUT2` (separated by 3 bytes of zeros). The macro (`EXRAILMacros.h:529`):
```cpp
#define ATTIMEOUT(sensor_id,timeout) OPCODE_ATTIMEOUT1,0,0,OPCODE_ATTIMEOUT2,V(sensor_id),OPCODE_PAD,V(timeout/100L),
```

Phase 1 records `timeoutStart = millis()`. Phase 2 polls the sensor and checks elapsed time. The timeout is divided by 100 before encoding (so max ~6.5 seconds per operand). If `IFTIMEOUT` is not placed after `ATTIMEOUT`, the `at_timeout` flag will persist and potentially interfere with future `ATTIMEOUT` operations.

### 1.4 BLINK Creates a Full Task

`BLINK` creates an entire new `RMFT2` task that shares the same progCounter as the parent. The blink task's `loop2()` immediately enters the blink state machine at lines 544-556 instead of normal execution. The blink task:
- Shares the parent's progCounter (which means it's "stuck" on `OPCODE_BLINK` forever)
- Calls `delayMe()` to schedule toggling
- Is killed when `killBlinkOnVpin()` runs (before SET/RESET/signal changes on that pin)

**Implication:** A BLINK task cannot be stopped from within EXRAIL except by SET/RESET on the same pin. There's no explicit `STOP_BLINK` command.

### 1.5 ONSENSOR/ONBUTTON/ONBITMAP Don't Use LookList

Unlike all other event handlers (ONTHROW, ONCLOSE, ONRED, etc.) which use `LookList` lookup tables built in `begin()`, ONSENSOR, ONBUTTON, and ONBITMAP create `EXRAILSensor` objects:

`EXRAIL2.cpp:283-294`:
```cpp
case OPCODE_ONSENSOR:
    if (compileFeatures & FEATURE_SENSOR)
        new EXRAILSensor(operand,progCounter+3,true);
    break;
case OPCODE_ONBITMAP:
    if (compileFeatures & FEATURE_SENSOR)
        new EXRAILSensor(operand,progCounter+3,true, true);
    break;
case OPCODE_ONBUTTON:
    if (compileFeatures & FEATURE_SENSOR)
        new EXRAILSensor(operand,progCounter+3,false);
    break;
```

Note `progCounter+3` — the program counter passed to the sensor is the **next** instruction (past the ON* opcode). This means the sensor handler starts executing from the command **following** the ON* declaration, not from the ON* itself.

### 1.6 Signal State Uses Slot Index, Not VPIN

The flags entry for signal state uses the **slot index** in `SignalDefinitions[]`, not the signal VPIN. `EXRAIL2.cpp:1399-1400`:
```cpp
setFlag(sigslot,rag,SIGNAL_MASK);
```

where `sigslot` is found via `signalLookup->find(id)`. This means `flags[signal_slot_index]` holds the signal aspect, not `flags[signal_vpin]`. If a signal happens to have a VPIN that's the same as its slot index, there's no conflict because they're in different index spaces. This is **not documented** anywhere.

### 1.7 `</>` STATUS Shows Signal Aspects at Slot Index, Not VPIN

In `EXRAIL2Parser.cpp:261-264`:
```cpp
byte flag=flags[sigslot] & SIGNAL_MASK;
StringFormatter::send(stream,F("\n%S[%d]"),
    (flag == SIGNAL_RED)? F("RED") : ...
    slot.id);
```

The status output shows `slot.id` (the VPIN), but the flags index is `sigslot` (the slot index). This is correct behavior but confusing if you don't know the mapping.

### 1.8 IFLOCO, IF_ALL, IF_ANY Are PRINT Disguises

These macros generate `OPCODE_PRINT` opcodes, not dedicated opcodes. `EXRAILMacros.h:583-585`:
```cpp
#define IFLOCO(loco_list...) OPCODE_IFLOCO,V(__COUNTER__ - StringMacroTracker2),
#define IF_ALL(vpinlist...) OPCODE_IFLOCO,V(__COUNTER__ - StringMacroTracker2),
#define IF_ANY(vpinlist...) OPCODE_IFLOCO,V(__COUNTER__ - StringMacroTracker2),
```

And in the switch statement (`EXRAIL2.cpp:1222-1225`):
```cpp
case OPCODE_IFLOCO:
case OPCODE_PRINT:
    printMessage(operand);
    break;
```

The `printMessage()` function (built by Pass 4 macros) contains the actual C++ code for these operations. The `OPCODE_IFLOCO` value was chosen to be `> IF_TYPE_OPCODES` so that `skipIfBlock()` correctly treats it as an IF-nesting opcode.

### 1.9 `DRIVE` Opcode is Non-Functional

`EXRAIL2.cpp:989-993`:
```cpp
case OPCODE_DRIVE:
    {
      // Non functional but reserved
      break;
    }
```

The `DRIVE` opcode exists in the enum and the switch, but does nothing. Its macro expands to `OPCODE_DRIVE,V(analogpin),` but no implementation exists.

### 1.10 `WAITFOR` is Servo-Specific, Not Generic

`WAITFOR` is documented as "Wait for pin state". Its implementation (`EXRAIL2.cpp:1192-1197`):
```cpp
case OPCODE_WAITFOR: // OPCODE_SERVO,V(pin)
    if (IODevice::isBusy(operand)) {
      delayMe(100);
      return;
    }
    break;
```

It calls `IODevice::isBusy()`, which is a servo/I2C-device-specific check. It does NOT check digital pin state. It waits for a HAL device to finish a movement. The documentation implying it waits for "pin state" is misleading for anything that isn't a servo or I2C device.

### 1.11 `SPEED_REL` Can Set Estop

`SPEED_REL` (EXRAIL2.cpp:640-657) uses `(speed * operand)/100` which can round down to 1 (estop). It has a guard:
```cpp
if (newspeed == 1) speed = 0; // skip emergency stop
```

But this means a `SPEED_REL(1)` on a loco going speed 100 would set it to 0 (stop), not 1 (estop). The "skip emergency stop" logic is undocumented.

### 1.12 `RANDOM_FOLLOW` / `RANDOM_CALL` Use `millis()` for Randomness

`EXRAIL2.cpp:1048-1051`:
```cpp
case OPCODE_RANDOM_FOLLOW:
    {
      auto newroute=getOperand(1+(millis()%operand));
```

Uses `millis() % count` to pick a sequence. This is **not cryptographically random** and is **highly predictable** (millis() is monotonically increasing, so the sequence chosen depends on system uptime). It's also susceptible to pattern: if the task always runs at a fixed interval, it would always pick the same sequence number.

### 1.13 `IFRANDOM` Has a Glitch

`EXRAIL2.cpp:894-896`:
```cpp
skipIf=(uint8_t)micros() >= operand * 255/100;
```

`micros()` returns unsigned long, but is cast to `uint8_t`, so it wraps every 256 microseconds. Combined with `operand * 255/100` (range 0-255), this gives 2.55% resolution. Example: `IFRANDOM(50)` means "50% chance" → condition: `(uint8_t)micros() >= 127`. This is reasonable for model railroad purposes but not truly random.

### 1.14 `NEOPIXEL_SIGNAL` Takes 2 Signal Slots

Neopixel signals use two entries in `SignalDefinitions[]`: one for the Red+Green channels (packed into `redpin` as 16-bit RG value) and a continuation slot for the Blue channel.

`EXRAILMacros.h:483-485`:
```cpp
#define NEOPIXEL_SIGNAL(id,redRGB,amberRGB,greenRGB) \
        {sigtypeNEOPIXEL,id,((VPIN)((redRGB)>>8)), ((VPIN)((amberRGB)>>8)), ((VPIN)((greenRGB)>>8))},\
        {sigtypeContinuation,id,((VPIN)((redRGB) & 0xff)), ((VPIN)((amberRGB) & 0xFF)), ((VPIN)((greenRGB) & 0xFF))},
```

The `doSignal()` code (`EXRAIL2.cpp:1431-1444`) reads slot `sigslot+1` to get the blue channel. This means:
- Neopixel signals occupy 2 consecutive slots in SignalDefinitions[]
- Signal slot counting must skip continuations (done in `begin()` at line 246)
- The RG value is split across two fields: `redpin/amberpin/greenpin` for RG (high bytes), continuation for B (low bytes)
- Blue is not allowed to vary independently per aspect (it's a per-signal constant)

### 1.15 `Signals` Use Synthesized Amber (Red+Green)

For 3-pin LED signals (`sigtypeSIGNAL`/`sigtypeSIGNALH`), if `amberpin == 0`, amber is synthesized by lighting **both red and green** pins simultaneously (`EXRAIL2.cpp:1452-1476`):
```cpp
if (rag==SIGNAL_AMBER && (signal.amberpin==0)) rag=SIMAMBER;
```

`SIMAMBER = 0x00` causes both red and green to turn on (since red is on for `SIGNAL_RED || SIMAMBER` and green is on for `SIGNAL_GREEN || SIMAMBER`). This visually produces amber when both red and green LEDs are lit.

### 1.16 `SIGNAL/SIGNALH` Pins are LOW=On / HIGH=On

`sigtypeSIGNAL` uses LOW = active (common for Arduino LEDs where pin sinks current). `sigtypeSIGNALH` uses HIGH = active:
```cpp
bool aHigh=signal.type==sigtypeSIGNALH;
if (signal.redpin) {
    bool redval=(rag==SIGNAL_RED || rag==SIMAMBER);
    if (!aHigh) redval=!redval;  // sigtypeSIGNAL: invert (LOW=on)
    ...
}
```

This is undocumented in the command reference.

### 1.17 `SIGNAL()` id Field is Actually the Red Pin

For `sigtypeSIGNAL`, the SIGNAL_DEFINITION's `id` field is set to `redpin`, NOT a user-specified signal ID. These signals do not have a numeric ID — they are identified by their red pin number.

`EXRAILMacros.h:473`:
```cpp
#define SIGNAL(redpin,amberpin,greenpin) {sigtypeSIGNAL,redpin,redpin,amberpin,greenpin},
```

The `id` field = `redpin` (first `redpin` argument). The `redpin` field = `redpin` (second `redpin` argument). So for `SIGNAL(22,23,24)`:
- Signal ID = 22 (the red pin)
- Red pin = 22
- Amber pin = 23
- Green pin = 24

### 1.18 `RESET` and `SET` Support Multi-Pin Range

Both `SET` and `RESET` accept an optional `count` parameter that turns them into range operations:

`EXRAILMacros.h:688, 718`:
```cpp
#define RESET(pin,count...) OPCODE_RESET,V(pin),OPCODE_PAD,V(#count[0] ? count+0: 1),
#define SET(pin,count...) OPCODE_SET,V(pin),OPCODE_PAD,V(#count[0] ? count+0: 1),
```

`EXRAIL2.cpp:788-797`:
```cpp
case OPCODE_SET:
case OPCODE_RESET:
    {
      auto count=getOperand(1);
      for (uint16_t i=0;i<count;i++) {
        killBlinkOnVpin(operand+i);
        IODevice::write(operand+i,opcode==OPCODE_SET);
      }
    }
```

`SET(4, 3)` sets VPINs 4, 5, 6 HIGH and kills any blink tasks on them. This is **not documented** in the command reference.

### 1.19 `KILLALL` Behavior

`OPCODE_KILLALL` (`EXRAIL2.cpp:1086-1088`):
```cpp
while(loopTask) loopTask->kill(F("KILLALL"));
return;
```

Each `kill()` call triggers the destructor which estops the loco and unlinks from the ring. The loop continues until `loopTask` becomes NULL. Since the destructor sets `loopTask = next` after unlinking, this iterates until all tasks are destroyed. However, blink tasks are also destroyed (they're regular RMFT2 tasks), which means any active blink is killed.

### 1.20 `PAUSE` Without Task Context

The `PAUSE` command can be used inside a task to pause all operations. But `</ PAUSE>` from the interactive parser sets `pausingTask=(RMFT2 *)1` (an impossible address), which effectively pauses everything until `</ RESUME>`.

### 1.21 Task Destructor Estops Loco Only for Non-Event Tasks

`EXRAIL2.cpp:437`:
```cpp
if (loco>0 && this->onEventStartPosition==-1) DCC::setThrottle(loco,1,DCC::getThrottleDirection(loco));
```

Tasks created for ONBLOCKENTER/ONBLOCKEXIT events (or any handler with `onEventStartPosition != -1`) do NOT estop their loco when they terminate (DONE). The comment explains: "prevents DONE stopping loco at the end of an ONBLOCKENTER or ONBLOCKEXIT."

### 1.22 MAX_FLAGS is 256 But Task IDs Waste Values

256 flags are available. Tasks consume TASK_FLAG on their taskId. Since there are 256 flags, there can be at most 256 concurrent tasks. But task IDs 0-255 are also used for:
- LATCH state (LATCH_FLAG on any VPIN 0-255)
- SECTION state (SECTION_FLAG on any block_id 0-255)
- SIGNAL state (SIGNAL_MASK on flag[signal_slot] for signals whose slot is 0-255)

If you have 200 tasks running, only 56 flag bytes remain for LATCH/SECTION/SIGNAL state. This is a silent resource exhaustion risk.

### 1.23 LookList Loader Does Two Full RouteCode Scans

`LookListLoader` (`EXRAIL2.cpp:167-186`) scans the entire `RouteCode[]` **twice** for each LookList: once to count entries, once to populate. With 17 LookLists, this means 34 full scans of the bytecode at startup. On a Mega2560 with a large script, this could take measurable time.

### 1.24 `ONCLOCKTIME` / `ONTIME` Use Wrapping Time

`ONCLOCKTIME(hours, mins)` expands to `ONTIME(hours*60 + mins)` via `EXRAILMacros.h:645`:
```cpp
#define ONCLOCKTIME(hours,mins) OPCODE_ONTIME,V((STRIP_ZERO(hours)*60)+STRIP_ZERO(mins)),
```

Where `STRIP_ZERO` handles octal-safe numbers: `#define STRIP_ZERO(value) 10##value%100`. This strips C++ octal interpretation (e.g., `09` → `10`09`%100` = 9).

In `clockEvent()` (`EXRAIL2.cpp:1554-1562`):
```cpp
if (change) {
    onClockLookup->handleEvent(F("CLOCK"),clocktime);
    onClockLookup->handleEvent(F("CLOCK"),25*60+clocktime%60);
}
```

The second call with `25*60+clocktime%60` is interesting — it generates an event at minutes 1500+ which is used to implement `ONCLOCKMINS` (every N minutes). The `ONCLOCKMINS(mins)` expands to `ONCLOCKTIME(25, mins)` which maps time of day 25:mins as an "every N minutes" trigger. Minutes in the 1500+ range (25*60=1500) don't correspond to real time-of-day, so they're used as periodic triggers.

---

## 2. Deviations from Documented Behavior

### 2.1 `ENDIF` as Last IF Opcode

The docs say `ENDIF` terminates IF blocks. But looking at the opcode enum, `ENDIF` appears **before** the `IF_TYPE_OPCODES` marker, meaning it is NOT an IF-type opcode for nesting purposes:

```cpp
enum OPCODE : byte {
    ...
    OPCODE_ENDIF, OPCODE_ELSE,     // BEFORE IF_TYPE_OPCODES
    ...
    IF_TYPE_OPCODES,                // marker
    OPCODE_IFRED, OPCODE_IFAMBER, ...
};
```

This means `ENDIF` is correctly handled by `skipIfBlock()` without being counted as a nested IF.

### 2.2 `DONE` Expansion

The docs say `DONE` terminates a sequence. Implementation:
```cpp
#define DONE OPCODE_ENDTASK,0,0,
```

`DONE` just generates `OPCODE_ENDTASK`. It's a convenience alias. `ENDTASK` does the same thing. Both kill the current task.

### 2.3 Sequence ID Validation is Case-Sensitive

The docs say IDs must be positive. But `ALIAS(name)` without a value generates **negative** IDs via `-__COUNTER__`. These negative IDs are used internally and are valid in the system. The docs don't mention negative sequence IDs.

### 2.4 `FOLLOW` is a True GOTO, Not a Branch

The docs describe `FOLLOW` as "branch to sequence". In the runtime, `FOLLOW` replaces the current task's progCounter. The current task continues executing from the target. It's a jump, not a call — no return address is saved. The only way to return is if the target sequence contains `FOLLOW` back. This is correctly documented but worth noting.

### 2.5 `CALL` Stack Limit is 4, Not Documented

`MAX_STACK_DEPTH=4` is defined in `EXRAIL2.h:172` but not mentioned in the public documentation. The only mention is in the source code comments.

### 2.6 `ESTOP` is Just `SPEED(1)`

`#define ESTOP OPCODE_SPEED,V(1),` — it's a speed command with value 1 (emergency stop). `ESTOPALL` is a separate opcode that calls `DCC::estopAll()`.

### 2.7 `DELAY` Threshold Not Documented

`#define DELAY(ms) ms<30000?OPCODE_DELAYMS:OPCODE_DELAY,V(ms/(ms<30000?1L:100L)),`

Delays < 30000ms use OPCODE_DELAYMS (ms precision). Delays >= 30000ms use OPCODE_DELAY (centisecond precision, /100). This threshold is not documented.

---

## 3. Implementation Limitations

### 3.1 No Floating Point

All values are integers. No float support anywhere. `SPEED_REL` uses integer math: `(speed * percent) / 100`.

### 3.2 No Strings at Runtime

Description strings are stored as PROGMEM F-strings and accessed via switch/case functions. No runtime string manipulation.

### 3.3 Maximum Task Count

Hard limit of 256 concurrent tasks (one per TASK_FLAG). Real limit on AVR is likely lower due to RAM (each RMFT2 instance is ~50+ bytes).

### 3.4 Maximum Delay

`OPCODE_DELAY` stores operand as int16 (max 32767), multiplied by 100L → ~3,276,700 ms ≈ 54 minutes. `OPCODE_DELAYMINS` stores minutes directly (max 32767 minutes ≈ 22 days).

Actual limit: `delayMe()` uses `unsigned long` millis(), so max delay is `ULONG_MAX - current_millis` ≈ 49.7 days before wraparound.

### 3.5 No Debugger

The only diagnostic tool is `<D EXRAIL ON>` for verbose logging and `</>` for status. No step-through, breakpoints, or variable inspection.

### 3.6 No Runtime Error Recovery

When `kill()` is called, the task is destroyed. There is no mechanism to restart a failed task from EXRAIL code. All error handling is compile-time only.

### 3.7 LookList Maximum Size

`LookList` is allocated with `new int16_t[size]` on the heap during `begin()`. On AVR Mega with ~8KB RAM, a large script with many event handlers could exhaust heap. The `chain()` mechanism provides overflow but each chain segment is another allocated LookList.

### 3.8 Recursion Prevention is (event, loco)-Specific

`startNonRecursiveTask()` prevents duplicate (event_type, loco) pairs. This means if the same ONTHROW fires for turnout 5 while another instance is still running for the same loco, the second is rejected. But if no loco is involved (loco=0), only one instance can run regardless of how many times the event fires.

---

## 4. Corner Cases and Gotchas

### 4.1 Octal Numbers

The C++ preprocessor interprets `010` as octal (8 decimal). Users must never use leading zeros. The `STRIP_ZERO` macro mitigates this for ONCLOCKTIME but it's the user's responsibility everywhere else.

### 4.2 Negative VPIN Semantics

`readSensor()` (`EXRAIL2.cpp:457-468`):
```cpp
VPIN vpin=abs(sId);
if (getFlag(vpin,LATCH_FLAG)) return true; // latched on
bool s= IODevice::read(vpin) ^ (sId<0);   // negative inverts
```

If a sensor VPIN is negative:
- The absolute value is used for I/O
- The read value is XOR'd with 1 (inverted)
- BUT: `getFlag(vpin, LATCH_FLAG)` uses the absolute value

This means you cannot latch an inverted sensor differently from its non-inverted version.

### 4.3 Task Ring Corruption on Kill

When a task is killed (`delete this`), the destructor unlinks it from the ring. However, if `loopTask` points to the killed task, it's moved to `next`. This means the task currently being executed (via `loop2()`) can be killed by itself (DONE/ENDTASK) or by another task (KILLALL). The destructor handles this correctly, but it means `loopTask` is always valid after any kill.

### 4.4 `AUTOSTART` Position Sensitivity

`AUTOSTART` is handled ONLY during `begin()`. At runtime it becomes a NOP. If `AUTOSTART` is placed inside a ROUTE/SEQUENCE block (between definition and DONE), it will be ignored at startup and skipped at runtime. It must be at the top level.

### 4.5 `ROUTE_CAPTION` Uses PRINT Mechanism

`#define ROUTE_CAPTION(id,caption) PRINT(caption)` — it generates a `PRINT` opcode, which means:
- The caption string goes through `thrungeString()` for output
- But `printMessage()` recognizes it as a `ROUTE_CAPTION` case and calls `manageRouteCaption()` instead of printing
- This is fragile — the mechanism depends on the case order in `printMessage()`

### 4.6 `LCD` and `SCREEN` Disabled at Top of EXRAILMacros.h

`EXRAILMacros.h:30-31`:
```cpp
#undef LCD
#undef SERIAL
```

These are overridden during the compile passes and restored at the end (`EXRAILMacros.h:776-781`). During compilation, `LCD` and `SERIAL` map to `PRINT`. If any user code outside myAutomation.h uses these macros during the EXRAIL compilation passes, unexpected behavior will result.

### 4.7 `STEALTH` is Embedded Raw C++

`STEALTH` allows embedding raw C++ code inside EXRAIL scripts. The Pass 4 macro `EXRAILMacros.h:353`:
```cpp
#define STEALTH(code...) case (__COUNTER__ - StringMacroTracker1) : {code} return;
```

This means STEALTH can do ANYTHING — call any C++ function, access any variable, etc. It completely bypasses the VM and is the ultimate "escape hatch." It's also a security risk if untrusted scripts are loaded.

### 4.8 `ZTEST` Uses Lambdas

`ZTEST` (`EXRAILMacros.h:357-359`):
```cpp
#define ZTEST(command,code...) case (__COUNTER__ - StringMacroTracker1) : \
   Ztest::parse(F(command),nullptr,[]() -> bool { return (code);}); \
   return;
```

ZTEST wraps EXRAIL-based tests using C++ lambdas. The `code` parameter becomes the lambda body. This requires C++11 support (Arduino uses C++17 via `-std=c++17`).

### 4.9 `SET_TRACK` Packs Mode and Track into One Operand

`EXRAILMacros.h:719`:
```cpp
#define SET_TRACK(track,mode)  OPCODE_SET_TRACK,V(TRACK_MODE_##mode <<8 | TRACK_NUMBER_##track),
```

The track mode (high byte) and track number (low byte) are packed into a single int16 operand. The runtime unpacks them at `EXRAIL2.cpp:844-849`:
```cpp
TRACK_MODE mode = (TRACK_MODE)(operand>>8);
int16_t cab=(mode & TRACK_MODE_DC) ? loco : 0;
TrackManager::setTrackMode(operand & 0x0F, mode, cab);
```

If the track number exceeds 15 (0x0F), it will be corrupted by the mask.

### 4.10 `LOCO_ID_WAITING` Sentinal

`EXRAIL2.cpp:69`:
```cpp
const int16_t LOCO_ID_WAITING=-99;
```

This sentinel value is used for `READ_LOCO` handshake. If a loco actually has address 65437 (-99 as int16), the READ_LOCO handshake will incorrectly treat it as "still waiting". In practice, DCC addresses don't go this high so this is safe.

---

## 5. Cross-Check: Our Codegen's Opcode Spelling (2026-07-21)

While verifying this document against the current Rail compiler for a code-review pass, the following opcode
name mismatches were found between `loco-core/src/codegen/render/statements.rs`'s `render_if_condition` /
`render_if_condition_inline` and the opcode names documented in §1.1 above and in SPEC.md §2.2/§3.6/§11.2 (both
of which were derived from `EXRAIL2.cpp`/`EXRAIL2.h` directly, not from web docs):

| `IfCondition` variant | Renderer emits | Documented EXRAIL opcode | Verified against |
|---|---|---|---|
| `Reserved` | `IFRESERVED(id)` | `IFRESERVE(id)` (no trailing D) | §1.1 above (`OPCODE_IFRESERVE` in `EXRAIL2.cpp`), confirmed live on dcc-ex.com |
| `StashedHere` | `IFSTASHEDHERE(id)` | `IFSTASHED_HERE(id)` | SPEC.md §2.2/§3.6 |
| `BitmapAll` | `IFBITMAPALL(...)` | `IFBITMAP_ALL(...)` | SPEC.md §2.2/§3.6 |
| `BitmapAny` | `IFBITMAPANY(...)` | `IFBITMAP_ANY(...)` | SPEC.md §2.2/§3.6 |
| `RouteActive` | `IFROUTEACTIVE(id)` | `IFROUTE_ACTIVE(id)` | SPEC.md §2.2/§3.6 (corrected 2026-07-21, see below) |
| `RouteInactive` | `IFROUTEINACTIVE(id)` | `IFROUTE_INACTIVE(id)` | SPEC.md §2.2/§3.6 |
| `RouteHidden` | `IFROUTEHIDDEN(id)` | `IFROUTE_HIDDEN(id)` | SPEC.md §2.2/§3.6 |
| `RouteDisabled` | `IFROUTEDISABLED(id)` | `IFROUTE_DISABLED(id)` | SPEC.md §2.2/§3.6 |

**Note on the route-state names:** SPEC.md previously spelled these `IF_ROUTE_ACTIVE` etc. (underscore before
`ROUTE`). Verified against `EXRAIL2MacroBase.h` on GitHub: the real macro is `IFROUTE_ACTIVE` — **no** underscore
between `IF` and `ROUTE` (the underscore only appears before `ACTIVE`/`INACTIVE`/etc.). SPEC.md has been corrected
throughout (§2.2, §3.6, §9.4/§11.2, §14) as part of this doc-verification pass. The renderer's `IFROUTEACTIVE`
(missing the underscore before `ACTIVE`) is still wrong either way.

**This is flagged here as a fact-check note, not fixed in code** — doc verification was the scope of this pass.
If any of these `IfCondition` variants are actually exercised by current Rail programs (check GAP_REGISTER.md —
`RESERVE`/`FREE` block management is still P1/not emitted, and `ROUTE`/`AUTOMATION` WiThrottle lowering is also
still pending per GAP_REGISTER §2), the emitted EXRAIL would fail to compile in the C preprocessor, since these
are not valid macro names. Worth a dedicated look during the codegen review of `render/statements.rs`.

---

*End of EXRAIL Quirks Document*
