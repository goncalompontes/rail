# EXRAIL Runtime — Deep-Dive Analysis

**Date**: 2026-07-03
**Wave**: 3 — C++ Source Code Verification
**Repository**: [DCC-EX/CommandStation-EX](https://github.com/DCC-EX/CommandStation-EX)
**Key files**: EXRAIL2.h, EXRAIL2.cpp, EXRAILMacros.h, EXRAIL2Parser.cpp, EXRAILSensor.cpp, EXRAILAsserts.h
**Updated**: 2026-07-21 — re-verified against the current compiler (`codegen/lower`, `codegen/render`, `Ty::Condition`
in `semantic/ir/ty.rs`) and against GAP_REGISTER.md. This document's opcode names and VPIN/flag semantics
(§3.4, §1.6/§3.3) were confirmed still accurate; the discrepancies found this pass were in SPEC.md's grammar and
in our own renderer (see QUIRKS.md §5), not here. No content changes were needed in this file.

---

## 1. EXRAIL Bytecode Virtual Machine

### 1.1 Instruction Format

Every instruction is exactly **3 bytes**:

```
Byte 0: OPCODE (byte)
Byte 1: Operand LSB
Byte 2: Operand MSB
```

Source: `EXRAIL2.h:31-35`:
```cpp
// Each instruction is normally 3 bytes long with an operation code followed by a parameter.
// In cases where more than one parameter is required, the first parameter is followed by one
// or more OPCODE_PAD instructions with the subsequent parameters.
```

The `V(val)` macro in `EXRAILMacros.h:515` converts int16 to the LSB/MSB byte pair:
```cpp
#define V(val) (byte)(((int16_t)(val))&0x00FF),(byte)(((int16_t)(val)>>8)&0x00FF)
```

### 1.2 Multi-Operand Instructions

When an opcode needs additional parameters beyond the first 2-byte operand, subsequent operands use `OPCODE_PAD`:

```
OPCODE_SERVO,  V(id),         // operand 0 = VPIN
OPCODE_PAD,    V(position),   // operand 1 = position
OPCODE_PAD,    V(profile),    // operand 2 = profile
OPCODE_PAD,    V(duration),   // operand 3 = duration
```

Source: `EXRAILMacros.h:714`:
```cpp
#define SERVO(id,position,profile) OPCODE_SERVO,V(id),OPCODE_PAD,V(position),OPCODE_PAD,V(PCA9685::profile),OPCODE_PAD,V(0),
```

The `getOperand(n)` function reads operand `n` by skipping `n * 3` bytes from the operand start: `EXRAIL2.cpp:109-113`:
```cpp
uint16_t RMFT2::getOperand(int progCounter,byte n) {
  int offset=progCounter+1+(n*3);
  byte lsb=GETHIGHFLASH(RouteCode,offset);
  byte msb=GETHIGHFLASH(RouteCode,offset+1);
  return msb<<8|lsb;
}
```

### 1.3 Bytecode Storage

The compiled program is stored in `RouteCode[]`, a static const byte array in **PROGMEM** (Flash memory):

`EXRAIL2.h:266`:
```cpp
static const  HIGHFLASH3  byte RMFT2::RouteCode[];
```

`EXRAILMacros.h:771-773`:
```cpp
const  HIGHFLASH3  byte RMFT2::RouteCode[] = {
    #include "myAutomation.h"
    OPCODE_ENDTASK,0,0,OPCODE_ENDEXRAIL,0,0 };
```

- On AVR Mega: stored in **far** PROGMEM (beyond 64KB boundary) via `HIGHFLASH3` / `GETHIGHFLASH`
- On 32-bit (ESP32, STM32, Teensy): just `const` — no special flash access needed
- Terminated by `OPCODE_ENDEXRAIL`
- `GET_OPCODE` macro reads from PROGMEM: `EXRAIL2.h:324`
  ```cpp
  #define GET_OPCODE GETHIGHFLASH(RMFT2::RouteCode,progCounter)
  #define SKIPOP progCounter+=3
  ```

### 1.4 Program Counter

- `progCounter` is a **byte offset** into `RouteCode[]` (instance field of `RMFT2`, `EXRAIL2.h:306`)
- `SKIPOP` advances by 3 bytes (one instruction)
- `GET_OPCODE` reads the opcode byte at current PC
- `getOperand(n)` reads operand `n` at PC+1+(n*3)

### 1.5 VM Loop Structure

The VM runs inside the Arduino `loop()` function:

`EXRAIL2.cpp:527-535`:
```cpp
void RMFT2::loop() {
  if (compileFeatures & FEATURE_SENSOR)
      EXRAILSensor::checkAll();      // Poll debounced sensors

  // Round Robin call to one RMFT task per loop() call
  if (loopTask==NULL) return;
  loopTask=loopTask->next;            // Advance to next task in ring
  if (pausingTask==NULL || pausingTask==loopTask) loopTask->loop2();
}
```

**Execution Model:**
- **Cooperative, non-preemptive** — one instruction per `loop()` call, per task
- **Round-robin** — `loopTask = loopTask->next` cycles through all active tasks
- **Non-blocking** — blocking operations (DELAY, AT, ATTIMEOUT) set `delayTime` and return early without advancing PC

`EXRAIL2.cpp:539-541`:
```cpp
void RMFT2::loop2() {
  if (delayTime!=0 && millis()-delayStart < delayTime) return;
  // ... process instruction ...
```

### 1.6 Complete Opcode Table

All opcodes defined in `EXRAIL2.h:37-113`. Organized by category:

#### Turnout Control

| Opcode | Operand | Effect | File:Line |
|--------|---------|--------|-----------|
| `OPCODE_THROW` | turnout_id | Throws turnout (sets NOT closed) | EXRAIL2.cpp:571-573 |
| `OPCODE_CLOSE` | turnout_id | Closes turnout | EXRAIL2.cpp:575-577 |
| `OPCODE_TOGGLE_TURNOUT` | turnout_id | Toggles turnout state | EXRAIL2.cpp:579-581 |

Implementation: Delegates to `Turnout::setClosed()`. EXRAIL2.cpp:571-581.

#### Loco Control

| Opcode | Operand(s) | Effect | File:Line |
|--------|-----------|--------|-----------|
| `OPCODE_FWD` | speed | Drive forward at speed (inverted if `invert` flag set) | EXRAIL2.cpp:595-597 |
| `OPCODE_REV` | speed | Drive reverse at speed | EXRAIL2.cpp:591-593 |
| `OPCODE_SPEED` | speed | Set speed, maintain current direction | EXRAIL2.cpp:599-601 |
| `OPCODE_SPEEDUP` | step | Increase speed by step (skips estop=1) | EXRAIL2.cpp:619-637 |
| `OPCODE_SLOWDOWN` | step | Decrease speed by step (min 0) | EXRAIL2.cpp:659-676 |
| `OPCODE_SPEED_REL` | percent | Set speed as % of current (1-500) | EXRAIL2.cpp:640-657 |
| `OPCODE_MOMENTUM` | accel, decel | Set momentum for loco | EXRAIL2.cpp:678-680 |
| `OPCODE_INVERT_DIRECTION` | — | Toggle invert flag | EXRAIL2.cpp:701-703 |
| `OPCODE_ESTOPALL` | mode(0/1/2) | 0=estop all, 1=estop+lock, 2=resume | EXRAIL2.cpp:682-685 |
| `OPCODE_FORGET` | — | Forget current loco | EXRAIL2.cpp:687-692 |
| `OPCODE_CONSIST` | loco_id | Add loco to consist (0=break) | EXRAIL2.cpp:694-698 |

All loco control opcodes delegate to `DCC::setThrottle()` in `DCC.h`.

#### Function Control

| Opcode | Operand(s) | Effect | File:Line |
|--------|-----------|--------|-----------|
| `OPCODE_FON` | func | Turn loco function ON | EXRAIL2.cpp:977-979 |
| `OPCODE_FOFF` | func | Turn loco function OFF | EXRAIL2.cpp:981-983 |
| `OPCODE_FTOGGLE` | func | Toggle loco function | EXRAIL2.cpp:985-987 |
| `OPCODE_XFON` | cab, func | Remote loco function ON | EXRAIL2.cpp:995-997 |
| `OPCODE_XFOFF` | cab, func | Remote loco function OFF | EXRAIL2.cpp:999-1001 |
| `OPCODE_XFTOGGLE` | cab, func | Remote loco function toggle | EXRAIL2.cpp:1003-1005 |
| `OPCODE_XFWD` | cab, speed | Remote loco forward | EXRAIL2.cpp:1007-1009 |
| `OPCODE_XREV` | cab, speed | Remote loco reverse | EXRAIL2.cpp:1011-1013 |

#### Speed Save/Restore

| Opcode | Operand | Effect | File:Line |
|--------|---------|--------|-----------|
| `OPCODE_SAVE_SPEED` | — | Save current loco speed | EXRAIL2.cpp:603-605 |
| `OPCODE_RESTORE_SPEED` | — | Restore saved speed | EXRAIL2.cpp:607-609 |
| `OPCODE_XSAVE_SPEED` | cab | Save remote loco speed | EXRAIL2.cpp:611-613 |
| `OPCODE_XRESTORE_SPEED` | cab | Restore remote loco speed | EXRAIL2.cpp:615-617 |

#### Signal Control

| Opcode | Operand | Effect | File:Line |
|--------|---------|--------|-----------|
| `OPCODE_RED` | signal_id | Set signal RED | EXRAIL2.cpp:965-967 |
| `OPCODE_AMBER` | signal_id | Set signal AMBER | EXRAIL2.cpp:969-971 |
| `OPCODE_GREEN` | signal_id | Set signal GREEN | EXRAIL2.cpp:973-975 |
| `OPCODE_DRIVE` | analogpin | Analog drive (reserved, non-functional) | EXRAIL2.cpp:989-993 |
| `OPCODE_WAIT_WHILE_RED` | signal_id | Block while signal is red, stops loco | EXRAIL2.cpp:907-913 |
| `OPCODE_ASPECT` | addr<<5\|value | Send DCC extended accessory aspect | EXRAIL2.cpp:1023-1030 |
| `OPCODE_DCCACTIVATE` | addr<<3\|subaddr<<1\|active | Send DCC accessory packet | EXRAIL2.cpp:1015-1022 |

Signal setting goes through `doSignal()` which: (1) fires event handlers (ONRED/ONAMBER/ONGREEN), (2) updates flags[], (3) sets hardware. See EXRAIL2.cpp:1386-1482.

#### I/O Control

| Opcode | Operand(s) | Effect | File:Line |
|--------|-----------|--------|-----------|
| `OPCODE_SET` | vpin, count | Set pin(s) HIGH, kills blink | EXRAIL2.cpp:788-797 |
| `OPCODE_RESET` | vpin, count | Set pin(s) LOW, kills blink | EXRAIL2.cpp:788-797 |
| `OPCODE_BLINK` | vpin, onMs, offMs | Creates blink task | EXRAIL2.cpp:799-807 |
| `OPCODE_SERVO` | vpin, pos, profile, duration | Move servo | EXRAIL2.cpp:1188-1190 |
| `OPCODE_NEOPIXEL` | vpin, RG, B, count | Set neopixel color | EXRAIL2.cpp:1200-1208 |
| `OPCODE_FADE` | (same as SERVO) | Fade PWM (reuses SERVO) | (via ANOUT macro) |
| `OPCODE_WAITFOR` | vpin | Wait for servo/busy device idle | EXRAIL2.cpp:1192-1197 |

`SET`/`RESET` iterate over a range of `count` pins and call `killBlinkOnVpin()` first to terminate any blink task on those pins.

#### Bitmap Operations

| Opcode | Operand(s) | Effect | File:Line |
|--------|-----------|--------|-----------|
| `OPCODE_BITMAP_AND` | vpin, mask | Bitwise AND | EXRAIL2.cpp:1300-1302 |
| `OPCODE_BITMAP_OR` | vpin, mask | Bitwise OR | EXRAIL2.cpp:1303-1305 |
| `OPCODE_BITMAP_XOR` | vpin, mask | Bitwise XOR | EXRAIL2.cpp:1306-1308 |
| `OPCODE_BITMAP_INC` | vpin | Increment by 1 | EXRAIL2.cpp:1290-1292 |
| `OPCODE_BITMAP_DEC` | vpin | Decrement by 1 (min 0) | EXRAIL2.cpp:1293-1298 |

All bitmap ops use `IODevice::readAnalogue()`/`writeAnalogue()` (I2C/HAL devices with analog-like state).

#### Section/Latch/Flag

| Opcode | Operand | Effect | File:Line |
|--------|---------|--------|-----------|
| `OPCODE_RESERVE` | block_id | Reserve block; estop loco if already reserved | EXRAIL2.cpp:705-712 |
| `OPCODE_FREE` | block_id | Free block | EXRAIL2.cpp:714-716 |
| `OPCODE_FREEALL` | — | Free all blocks | EXRAIL2.cpp:718-720 |
| `OPCODE_LATCH` | vpin | Latch sensor ON | EXRAIL2.cpp:780-782 |
| `OPCODE_UNLATCH` | vpin | Unlatch sensor | EXRAIL2.cpp:784-786 |

`RESERVE` behavior: if section is already reserved, it estops the loco and waits 500ms, rechecking. This is the only form of "blocking wait for resource" in EXRAIL.

#### Sensor Wait (Blocking)

| Opcode | Operand(s) | Behavior | File:Line |
|--------|-----------|----------|-----------|
| `OPCODE_AT` | vpin | Wait for sensor active (polls every 50ms) | EXRAIL2.cpp:722-726 |
| `OPCODE_ATGTE` | vpin, value | Wait for analog >= threshold | EXRAIL2.cpp:728-732 |
| `OPCODE_ATLT` | vpin, value | Wait for analog < threshold | EXRAIL2.cpp:734-738 |
| `OPCODE_AFTER` | vpin, debounce | AT + wait for sensor to release for debounce period | EXRAIL2.cpp:758-768 |
| `OPCODE_AFTEROVERLOAD` | track_id | Wait for track power restored | EXRAIL2.cpp:770-778 |
| `OPCODE_ATTIMEOUT1` | — | Phase 1: record start time | EXRAIL2.cpp:741-743 |
| `OPCODE_ATTIMEOUT2` | vpin, timeout*100ms | Phase 2: wait or timeout | EXRAIL2.cpp:745-752 |

`ATTIMEOUT` is split into two opcodes because the timeout value is in the second opcode. Phase 1 records `timeoutStart`, phase 2 polls the sensor and compares against `timeoutStart + 100*operand` ms.

`IFTIMEOUT` checks `blinkState==at_timeout` flag (set by ATTIMEOUT2 on timeout). EXRAIL2.cpp:754-756.

#### Timing

| Opcode | Operand | Effect | File:Line |
|--------|---------|--------|-----------|
| `OPCODE_DELAY` | seconds*100 | Delay in centiseconds | EXRAIL2.cpp:954-955 |
| `OPCODE_DELAYMS` | ms | Delay in milliseconds | EXRAIL2.cpp:949-951 |
| `OPCODE_DELAYMINS` | minutes | Delay in minutes | EXRAIL2.cpp:957-959 |
| `OPCODE_RANDWAIT` | range/100 | Random delay 0..range*100ms | EXRAIL2.cpp:961-963 |

`DELAY` macro chooses `OPCODE_DELAYMS` or `OPCODE_DELAY` automatically based on value (threshold 30000ms). EXRAILMacros.h:547:
```cpp
#define DELAY(ms) ms<30000?OPCODE_DELAYMS:OPCODE_DELAY,V(ms/(ms<30000?1L:100L)),
```

All delay opcodes use `delayMe()` which sets `delayStart=millis()` and `delayTime=value`; `loop2()` returns early via the check at line 540 until time elapses.

#### Flow Control

| Opcode | Operand | Effect | File:Line |
|--------|---------|--------|-----------|
| `OPCODE_FOLLOW` | sequence_id | GOTO — jump PC to target, return | EXRAIL2.cpp:1032-1035 |
| `OPCODE_CALL` | sequence_id | Save PC+3 on callStack, jump | EXRAIL2.cpp:1037-1045 |
| `OPCODE_RETURN` | — | Pop callStack to PC | EXRAIL2.cpp:1073-1079 |
| `OPCODE_RANDOM_FOLLOW` | count, seq_ids... | Random GOTO from list | EXRAIL2.cpp:1048-1055 |
| `OPCODE_RANDOM_CALL` | count, seq_ids... | Random CALL from list | EXRAIL2.cpp:1057-1071 |
| `OPCODE_ENDTASK` | — | Kill current task | EXRAIL2.cpp:1081-1084 |
| `OPCODE_ENDEXRAIL` | — | Kill current task (terminator) | EXRAIL2.cpp:1081-1084 |
| `OPCODE_KILLALL` | — | Kill all tasks | EXRAIL2.cpp:1086-1088 |
| `OPCODE_PAUSE` | — | Estop all, set pausingTask | EXRAIL2.cpp:809-812 |
| `OPCODE_RESUME` | — | Restore all loco speeds | EXRAIL2.cpp:856-860 |

`CALL` uses a fixed-size stack of MAX_STACK_DEPTH=4. Stack overflow kills the task. EXRAIL2.cpp:1038.

`RANDOM_CALL`/`RANDOM_FOLLOW` use `millis() % count` to select a sequence from their argument list. The count is encoded as operand(0), and the sequence IDs follow as PAD operands. EXRAIL2.cpp:1048-1071.

#### IF Conditions

| Opcode | Operand(s) | Sets skipIf when | File:Line |
|--------|-----------|-----------------|-----------|
| `OPCODE_IF` | vpin | Sensor NOT active | EXRAIL2.cpp:862-864 |
| `OPCODE_IFNOT` | vpin | Sensor IS active | EXRAIL2.cpp:886-888 |
| `OPCODE_IFGTE` | vpin, value | Analog < value | EXRAIL2.cpp:870-872 |
| `OPCODE_IFLT` | vpin, value | Analog >= value | EXRAIL2.cpp:874-876 |
| `OPCODE_IFRE` | vpin, value | Analog != value | EXRAIL2.cpp:890-892 |
| `OPCODE_IFRANDOM` | percent | micros() >= percent*255/100 | EXRAIL2.cpp:894-896 |
| `OPCODE_IFRESERVE` | block_id | Block ALREADY reserved (also reserves it) | EXRAIL2.cpp:898-901 |
| `OPCODE_IFTIMEOUT` | — | TIMEOUT flag NOT set (from ATTIMEOUT) | EXRAIL2.cpp:754-756 |
| `OPCODE_IFCLOSED` | turnout_id | Turnout is thrown | EXRAIL2.cpp:928-930 |
| `OPCODE_IFTHROWN` | turnout_id | Turnout is closed | EXRAIL2.cpp:924-926 |
| `OPCODE_IFRED` | signal_id | Signal NOT red | EXRAIL2.cpp:903-905 |
| `OPCODE_IFAMBER` | signal_id | Signal NOT amber | EXRAIL2.cpp:916-918 |
| `OPCODE_IFGREEN` | signal_id | Signal NOT green | EXRAIL2.cpp:920-922 |
| `OPCODE_IFSTASH` | stash_id | Stash empty (=0) | EXRAIL2.cpp:932-934 |
| `OPCODE_IFSTASHED_HERE` | stash_id | Stash != current loco | EXRAIL2.cpp:936-938 |
| `OPCODE_IFTTPOSITION` | tt_id, pos | Turntable not at position | EXRAIL2.cpp:941-943 |
| `OPCODE_IFLOCO` | — | (delegated to printMessage) | EXRAIL2.cpp:1222-1225 |
| `OPCODE_IFBITMAP_ALL` | vpin, mask | (value & mask) != mask | EXRAIL2.cpp:878-880 |
| `OPCODE_IFBITMAP_ANY` | vpin, mask | (value & mask) == 0 | EXRAIL2.cpp:882-884 |
| `OPCODE_IF_ROUTE_ACTIVE` | id | Route NOT active | EXRAIL2.cpp:1247-1249 |
| `OPCODE_IF_ROUTE_INACTIVE` | id | Route NOT inactive | EXRAIL2.cpp:1244-1246 |
| `OPCODE_IF_ROUTE_HIDDEN` | id | Route NOT hidden | EXRAIL2.cpp:1241-1243 |
| `OPCODE_IF_ROUTE_DISABLED` | id | Route NOT disabled | EXRAIL2.cpp:1250-1252 |

**All IF opcodes appear AFTER `IF_TYPE_OPCODES` marker** in the enum (EXRAIL2.h:98). This is critical for `skipIfBlock()` which skips to ELSE/ENDIF by counting nesting: any opcode `> IF_TYPE_OPCODES` increases nest level.

`OPCODE_IFLOCO` is special — it's dispatched through `printMessage()` which uses `__COUNTER__`-based string ID to invoke generated C++ code with the loco list logic. EXRAIL2.cpp:1222-1225.

**Key: `IFRESERVE` has a side effect** — if the block is not reserved, it reserves it (line 899). Only if already reserved does it set `skipIf=true`. This is "test-and-set" semantics.

#### Task Management

| Opcode | Operand(s) | Effect | File:Line |
|--------|-----------|--------|-----------|
| `OPCODE_START` | sequence_id | Create new task at sequence (no loco) | EXRAIL2.cpp:1125-1131 |
| `OPCODE_START_SHARED` | sequence_id | New task sharing current loco | EXRAIL2.cpp:1133-1138 |
| `OPCODE_START_SEND` | sequence_id | New task gets loco, current loses it | EXRAIL2.cpp:1141-1148 |
| `OPCODE_SENDLOCO` | cab, seq | Create task with specific cab at seq | EXRAIL2.cpp:1150-1156 |
| `OPCODE_SETLOCO` | loco_id | Set current task's loco address | EXRAIL2.cpp:1158-1163 |
| `OPCODE_AUTOSTART` | — | Startup marker (handled in begin()) | EXRAIL2.cpp:360-365 |
| `OPCODE_SETFREQ` | freq | Set DC track frequency | EXRAIL2.cpp:851-854 |

#### Section Control

| Opcode | Operand | Effect | File:Line |
|--------|---------|--------|-----------|
| `OPCODE_RESERVE` | block_id | Reserve block (estop if taken, retry) | EXRAIL2.cpp:705-712 |
| `OPCODE_FREE` | block_id | Free block | EXRAIL2.cpp:714-716 |
| `OPCODE_FREEALL` | — | Free all blocks | EXRAIL2.cpp:718-720 |
| `OPCODE_LATCH` | vpin | Latch sensor ON | EXRAIL2.cpp:780-782 |
| `OPCODE_UNLATCH` | vpin | Remove latch | EXRAIL2.cpp:784-786 |

#### Stash

| Opcode | Operand | Effect | File:Line |
|--------|---------|--------|-----------|
| `OPCODE_STASH` | stash_id | Store loco (negated if invert) | EXRAIL2.cpp:1254-1256 |
| `OPCODE_PICKUP_STASH` | stash_id | Retrieve loco from stash | EXRAIL2.cpp:1270-1282 |
| `OPCODE_CLEAR_STASH` | stash_id | Clear stash slot | EXRAIL2.cpp:1258-1260 |
| `OPCODE_CLEAR_ALL_STASH` | — | Clear all stashes | EXRAIL2.cpp:1262-1264 |
| `OPCODE_CLEAR_ANY_STASH` | — | Clear stash containing current loco | EXRAIL2.cpp:1266-1268 |

Stash stores `invert` flag as sign bit on loco value (negative = inverted). EXRAIL2.cpp:1255:
```cpp
Stash::set(operand, invert? -loco : loco);
```

#### Power / Track

| Opcode | Operand | Effect | File:Line |
|--------|---------|--------|-----------|
| `OPCODE_POWERON` | — | Main power ON, unjoin | EXRAIL2.cpp:1120-1123 |
| `OPCODE_POWEROFF` | — | Power OFF, unjoin | EXRAIL2.cpp:822-825 |
| `OPCODE_SET_POWER` | TRACK_POWER_0/1, track_id | Per-track power control | EXRAIL2.cpp:827-839 |
| `OPCODE_SET_TRACK` | mode<<8\|track_id | Set track mode (MAIN/PROG/JOIN) | EXRAIL2.cpp:841-849 |
| `OPCODE_JOIN` | — | Join prog track to main | EXRAIL2.cpp:1091-1095 |
| `OPCODE_UNJOIN` | — | Unjoin prog track | EXRAIL2.cpp:1097-1099 |

#### DCC Programming

| Opcode | Operand(s) | Effect | File:Line |
|--------|-----------|--------|-----------|
| `OPCODE_POM` | cv, value | Program CV of current loco on main | EXRAIL2.cpp:814-816 |
| `OPCODE_XPOM` | cab, cv, value | Program CV of remote loco on main | EXRAIL2.cpp:818-820 |
| `OPCODE_READ_LOCO1` | — | Start loco detection on prog track | EXRAIL2.cpp:1101-1104 |
| `OPCODE_READ_LOCO2` | — | Poll for detection result | EXRAIL2.cpp:1106-1117 |

`READ_LOCO` is the only opcode pair that spans two consecutive instruction slots. Phase 1 triggers async detection via `DCC::getDriveawayLocoId()`. Phase 2 polls `progtrackLocoId` until it's no longer `LOCO_ID_WAITING` (-99). A failed read results in `loco = -1`.

#### LCC / Accessory

| Opcode | Operand(s) | Effect | File:Line |
|--------|-----------|--------|-----------|
| `OPCODE_LCC` | eventid (16-bit) | Send LCC short event | EXRAIL2.cpp:1165-1168 |
| `OPCODE_LCCX` | event, sender[3] | Send LCC long event | EXRAIL2.cpp:1178-1186 |
| `OPCODE_ACON` | event_hi, event_lo | Send MERG CBUS ACON | EXRAIL2.cpp:1170-1176 |
| `OPCODE_ACOF` | event_hi, event_lo | Send MERG CBUS ACOF | EXRAIL2.cpp:1170-1176 |

LCC requires `FEATURE_LCC` compile feature flag and `LCCSerial` to be set by `<L>` handshake.

#### Route State Management

| Opcode | Operand | Effect | File:Line |
|--------|---------|--------|-----------|
| `OPCODE_ROUTE_ACTIVE` | id | Set route visible/enabled | EXRAIL2.cpp:1234-1236 |
| `OPCODE_ROUTE_INACTIVE` | id | Set route inactive (greyed) | EXRAIL2.cpp:1231-1233 |
| `OPCODE_ROUTE_HIDDEN` | id | Hide route from throttles | EXRAIL2.cpp:1228-1230 |
| `OPCODE_ROUTE_DISABLED` | id | Disable route | EXRAIL2.cpp:1237-1239 |

#### Event Catchers (Definition Opcodes)

These are only processed during `begin()` to build LookList tables. At runtime they are NOPs: `EXRAIL2.cpp:1315-1343`.

| Opcode | Purpose | LookList |
|--------|---------|----------|
| `OPCODE_ONCLOSE` | Triggered when turnout closed | `onCloseLookup` |
| `OPCODE_ONTHROW` | Triggered when turnout thrown | `onThrowLookup` |
| `OPCODE_ONACTIVATE` | DCC accessory activate | `onActivateLookup` |
| `OPCODE_ONDEACTIVATE` | DCC accessory deactivate | `onDeactivateLookup` |
| `OPCODE_ONRED` | Signal turns red | `onRedLookup` |
| `OPCODE_ONAMBER` | Signal turns amber | `onAmberLookup` |
| `OPCODE_ONGREEN` | Signal turns green | `onGreenLookup` |
| `OPCODE_ONCHANGE` | Sensor changes state | `onChangeLookup` |
| `OPCODE_ONTIME` | FastClock time match | `onClockLookup` |
| `OPCODE_ONOVERLOAD` | Track overload | `onOverloadLookup` |
| `OPCODE_ONBLOCKENTER` | Loco enters block | `onBlockEnterLookup` |
| `OPCODE_ONBLOCKEXIT` | Loco exits block | `onBlockExitLookup` |
| `OPCODE_ONRAILSYNCON` | RailSync signal on | `onRailSyncOnLookup` |
| `OPCODE_ONRAILSYNCOFF` | RailSync signal off | `onRailSyncOffLookup` |
| `OPCODE_ONROTATE` | Turntable rotates | `onRotateLookup` |
| `OPCODE_ONLCC` | LCC event | `onLCCLookup[]` (array, not LookList) |
| `OPCODE_ONACON` | CBUS ACON event | `onLCCLookup[]` |
| `OPCODE_ONACOF` | CBUS ACOF event | `onLCCLookup[]` |
| `OPCODE_ONBUTTON` | Button press | (EXRAILSensor, not LookList) |
| `OPCODE_ONSENSOR` | Sensor activation | (EXRAILSensor, not LookList) |
| `OPCODE_ONBITMAP` | Bitmap change | (EXRAILSensor, not LookList) |

#### Definition Opcodes (NOPs at runtime)

| Opcode | Purpose |
|--------|---------|
| `OPCODE_ROUTE` | Route definition marker |
| `OPCODE_AUTOMATION` | Automation definition marker |
| `OPCODE_SEQUENCE` | Sequence definition marker |
| `OPCODE_TURNOUT` | DCC turnout definition |
| `OPCODE_SERVOTURNOUT` | Servo turnout definition |
| `OPCODE_PINTURNOUT` | Vpin turnout definition |
| `OPCODE_DCCTURNTABLE` | DCC turntable definition |
| `OPCODE_EXTTTURNTABLE` | EX turntable definition |
| `OPCODE_TTADDPOSITION` | Turntable position definition |
| `OPCODE_ROSTER` | Roster entry |
| `OPCODE_PAD` | Padding for multi-operand instructions |

#### Output / Message

| Opcode | Operand | Effect | File:Line |
|--------|---------|--------|-----------|
| `OPCODE_PRINT` | msg_id | Send to serial/broadcast | EXRAIL2.cpp:1222-1225 |
| `OPCODE_ROUTE_CAPTION` | (via PRINT) | Change route button text | EXRAIL2.cpp:1752-1763 |

All output routing goes through `printMessage()` → `thrungeString()` which handles: PRINT, SERIAL, SERIAL1-6, BROADCAST, PARSE, WITHROTTLE, LCN, MESSAGE, LCD, SCREEN (EXRAIL2.cpp:1631-1728).

### 1.7 Execution Flow: SkipIf / IF / ELSE / ENDIF

When an IF condition sets `skipIf=true`, the next `SKIPOP` triggers `skipIfBlock()`:

`EXRAIL2.cpp:471-497`:
```
skipIfBlock():
  nest = 1
  while nest > 0:
    SKIPOP to next instruction
    if opcode > IF_TYPE_OPCODES: nest++     (nested IF)
    if opcode == OPCODE_ENDIF: nest--
    if opcode == OPCODE_ELSE && nest==1: nest=0  (stop at ELSE)
    if opcode == OPCODE_ENDEXRAIL: kill(F("missing ENDIF"))
```

```
Execution flow diagram:

  IF(100)  → skipIf=true if sensor false
  ↓
  (conditional block)
  ↓
  ENDIF  → nest=0, exit skipIfBlock()
  ↓
  (continues here)

With ELSE:

  IF(100)  → skipIf=true
  ↓ skipIfBlock stops at ELSE when nest==1
  ELSE     → sets skipIf=true again (EXRAIL2.cpp:867-868)
  ↓ skipIfBlock skips to ENDIF
  ENDIF
```

### 1.8 Execution Flow: Blocking Waits

```
loop2() called
  ↓
delayTime != 0 && time not elapsed? → return (don't advance PC)
  ↓
execute current opcode at progCounter
  ↓
  if blocking operation needs to wait:
    delayMe(time) → sets delayStart/delayTime
    return (progCounter unchanged)
  ↓
  next call to loop2():
    time elapsed → execute again same opcode → succeeds → break out
  ↓
SKIPOP (progCounter += 3)
```

### 1.9 Execution Flow: Task Lifecycle

```
                    ┌─────────────────────────┐
                    │    Task created via:     │
                    │  new RMFT2(pc, loco)     │
                    │  - allocates taskId      │
                    │  - chains into ring      │
                    └──────────┬──────────────┘
                               │
                    ┌──────────▼──────────────┐
                    │  Task in ring:          │
                    │  loopTask─►TaskA─►TaskB │
                    │  One loop2() per cycle  │
                    └──────────┬──────────────┘
                               │
          ┌────────────────────┼────────────────────┐
          │                    │                    │
          ▼                    ▼                    ▼
   ┌──────────────┐   ┌──────────────┐   ┌──────────────┐
   │ DONE/ENDTASK │   │ kill called  │   │ Event fires  │
   │ kills task   │   │ on error     │   │ new RMFT2()  │
   └──────────────┘   └──────────────┘   └──────────────┘
```

---

## 2. Multi-Pass Compiler (EXRAILMacros.h)

### 2.1 Compilation Pipeline

The file `EXRAILMacros.h` includes `myAutomation.h` **~20 times** with different macro definitions each pass. Between passes, `EXRAIL2MacroReset.h` undefines all macros and re-includes `EXRAIL2MacroBase.h` for fresh stubs.

```
Pass Pipeline (in order):

Pass 1  ─── ALIAS definitions ───→ const int name = value
Pass 1g ── STEALTH_GLOBAL ───────→ Raw C++ in global scope
Pass 1h ── HAL devices ──────────→ exrailHalSetup1() function
Pass 1s ── Servos/Sensors ───────→ exrailHalSetup2() + SensorGroup
Pass 1c ── Feature detection ────→ compileFeatures bitmask

  [EXRAILAsserts.h runs here — compile-time validation]

Pass 2  ─── Route IDs ───────────→ routeIdList[]
Pass 2a ── Automation IDs ───────→ automationIdList[]
Pass 3  ─── Descriptions ────────→ getRouteDescription() switch
Pass 4  ─── Text messages ───────→ printMessage() switch (COUNTER-based)
Pass 5  ─── Turnout descriptions → getTurnoutDescription() switch
Pass 5b ── Turntable desc ───────→ getTurntableDescription() switch
Pass 5c ── TT position desc ─────→ getTurntablePositionDescription()
Pass 6  ─── Roster count ────────→ rosterNameCount
Pass 6a ── Roster IDs ───────────→ rosterIdList[]
Pass 7  ─── Roster names ────────→ getRosterName() switch
Pass 7b ── Roster functions ─────→ getRosterFunctions() switch
Pass 8  ─── Signal defs ─────────→ SignalDefinitions[] array
Pass 9  ─── LCC lookup count ────→ countLCCLookup + onLCCLookup[]

  LAST ─── RouteCode bytecode ───→ RouteCode[] array
```

### 2.2 How ALIAS Works (Pass 1)

`EXRAILMacros.h:107`:
```cpp
#define ALIAS(name,value...) const int name= #value[0] ? value+0: -__COUNTER__ ;
```

- If a value is provided: `ALIAS(MY_PIN, 42)` → `const int MY_PIN = 42;`
- If no value: `ALIAS(MY_THING)` → `const int MY_THING = -__COUNTER__;`
  - `__COUNTER__` is a compiler built-in that increments every use
  - This generates unique **negative** IDs for auto-numbered objects

### 2.3 How Feature Detection Works (Pass 1c)

Each feature macro expands to `| FEATURE_XXX`:

`EXRAILMacros.h:171-233`:
```cpp
#undef SIGNAL
#define SIGNAL(redpin,amberpin,greenpin) | FEATURE_SIGNAL

const byte RMFT2::compileFeatures = 0
   #include "myAutomation.h"
;
```

If user writes `SIGNAL(22,23,24)`, it expands to `| FEATURE_SIGNAL` inside the initializer. If SIGNAL is never used, nothing is contributed. The result is a bitmask of used features.

### 2.4 How RouteCode Bytecode is Built (LAST Pass)

`EXRAILMacros.h:771-773`:
```cpp
const int StringMacroTracker2=__COUNTER__;
const HIGHFLASH3 byte RMFT2::RouteCode[] = {
    #include "myAutomation.h"
    OPCODE_ENDTASK,0,0,OPCODE_ENDEXRAIL,0,0 };
```

Each macro expands to its bytecode sequence. For example:
```cpp
#define THROW(id)  OPCODE_THROW,V(id),
#define DELAY(ms)  ms<30000?OPCODE_DELAYMS:OPCODE_DELAY,V(ms/(ms<30000?1L:100L)),
#define DONE       OPCODE_ENDTASK,0,0,
```

So `THROW(42) DELAY(500) DONE` expands to:
```cpp
OPCODE_THROW, 42, 0,    // 3 bytes: THROW with operand 42
OPCODE_DELAYMS, 500, 0,  // 3 bytes: DELAYMS with operand 500
OPCODE_ENDTASK, 0, 0,    // 3 bytes: ENDTASK
```

### 2.5 How PRINT/BROADCAST/SERIAL Work (Pass 4 + LAST Pass)

Pass 4 creates a `printMessage()` switch using `__COUNTER__` to generate unique IDs:

`EXRAILMacros.h:266-271`:
```cpp
const int StringMacroTracker1=__COUNTER__;
#define THRUNGE(msg,mode) \
     case (__COUNTER__ - StringMacroTracker1) : {\
         static const char HIGHFLASH thrunge[]=msg;\
         strfar=(uint32_t)GETFARPTR(thrunge);\
         tmode=mode;\
         break;\
      }
```

In the LAST pass, `PRINT(msg)` expands to:
```cpp
OPCODE_PRINT,V(__COUNTER__ - StringMacroTracker2),
```

The runtime `printMessage()` switch then uses the COUNTER ID to find the correct string and routing mode.

### 2.6 How Labels are Resolved

There are **no labels** in EXRAIL. All branching (CALL, FOLLOW, START) uses **sequence IDs** resolved at startup via `routeLookup`:

`EXRAIL2.h:244-245`:
```cpp
routeLookup=LookListLoader(OPCODE_ROUTE, OPCODE_AUTOMATION);
routeLookup->chain(LookListLoader(OPCODE_SEQUENCE));
```

`LookListLoader` scans the entire `RouteCode[]` at startup and builds a `(sequenceId → programCounter)` mapping table. Branching is always by sequence ID, never by label name or absolute address.

The `EXRAILAsserts.h` compile-time checks validate that CALL/FOLLOW/START targets exist by scanning `compileTimeSequenceList[]` with the `constexpr seqCount()` function.

---

## 3. Variable / Alias System

### 3.1 ALIAS

Transform: `ALIAS(NAME, value)` → `const int NAME = value;`

This is a compile-time C++ constant, not a runtime variable. It participates in C++ constant folding. No runtime overhead.

### 3.2 STASH System

Runtime storage for loco IDs. Implementation in `Stash.cpp`.

**Data structure** (`Stash.h:32-37`):
```cpp
class Stash {
    static Stash* first;
    Stash* next;
    int16_t stashId;
    int16_t locoId;
};
```

**Operations:**
- `Stash::set(id, loco)` — Finds existing stash by ID, or creates new node. If loco=0, recycles the node.
- `Stash::get(id)` — Linear search through linked list. Returns 0 if not found.
- `Stash::clear(id)` — Sets loco=0 (stash ID also set to 0 for recycling).
- `Stash::clearAll()` — Clears all stash entries.
- `Stash::clearAny(loco)` — Clears any stash containing this loco (absolute match).

**Stash Recycling:** When a stash is cleared, `stashId` is set to 0. Future `set()` calls will reuse this slot before creating a new node. `Stash.cpp:56-74`.

**Negative loco encoding:** EXRAIL encodes the `invert` flag as the sign bit on the stored loco. `EXRAIL2.cpp:1255`:
```cpp
Stash::set(operand, invert? -loco : loco);
```

On retrieval, `PICKUP_STASH` checks sign and restores `invert` flag. `EXRAIL2.cpp:1270-1282`.

### 3.3 Flag System

**Implementation:** A flat byte array of 256 bytes.

`EXRAIL2.h:174, EXRAIL2.cpp:76`:
```cpp
static const short MAX_FLAGS=256;
byte RMFT2::flags[MAX_FLAGS];
```

**Byte layout** (each byte serves 4 purposes):

```
Bit 7 (0x80): SECTION_FLAG   — Block/section reserved
Bit 6 (0x40): LATCH_FLAG     — Sensor latched ON
Bit 5 (0x20): TASK_FLAG      — Task ID in use
Bits 3-2 (0x0C): SIGNAL_MASK — Signal state:
                                0x08 = RED
                                0x0C = AMBER
                                0x04 = GREEN
Bit 4 (0x10): SPARE_FLAG     — Unused
Bits 1,0: Unused
```

**Flag manipulation:**
```cpp
bool RMFT2::setFlag(VPIN id, byte onMask, byte offMask) {
   if (FLAGOVERFLOW(id)) return false;
   byte f=flags[id];
   f &= ~offMask;
   f |= onMask;
   flags[id]=f;
   return true;
}
```

**Key insight:** The same 256-byte array stores 4 different kinds of state:
1. **Block reservations** (SECTION_FLAG on flags[id] where id = block_id)
2. **Latch state** (LATCH_FLAG on flags[id] where id = vpin)
3. **Task allocation** (TASK_FLAG on flags[id] where id = task_id)
4. **Signal state** (SIGNAL_MASK on flags[id] where id = signal_slot_index)

**Important:** Signal state uses the signal's **slot index** in `SignalDefinitions[]`, not the signal VPIN. The slot index is found via `signalLookup->find(id)`. The slot is then used as the flag index. `EXRAIL2.cpp:1399-1400`.

### 3.4 VPIN System

VPIN = Virtual Pin Number (type `VPIN`, which is `int16_t`).

- Positive VPINs: refer to physical Arduino pins, I2C expander pins, or HAL device pins
- Negative VPINs: invert the sensor read logic (used for break-beam sensors where detection = OFF)
- VPINs 0-255: overlap with the flag system (LATCH, RESERVE, FREE, etc.)
- VPINs are resolved via `IODevice` abstraction layer which dispatches to the correct driver (MCP23017, PCA9685, direct GPIO, etc.)

`EXRAIL2.cpp:457-468`:
```cpp
bool RMFT2::readSensor(uint16_t sensorId) {
  int16_t sId=(int16_t) sensorId;
  VPIN vpin=abs(sId);
  if (getFlag(vpin,LATCH_FLAG)) return true; // latched on
  bool s= IODevice::read(vpin) ^ (sId<0);   // negative inverts
  return s;
}
```

---

## 4. Built-in Command Implementations

All "commands" are opcodes handled in the `loop2()` switch. See section 1.6. The macro-to-opcode mapping is in `EXRAILMacros.h` LAST pass (lines 518-767).

### 4.1 Turnout Commands

| Macro | Opcode expansion | Runtime effect |
|-------|-----------------|----------------|
| `THROW(id)` | `OPCODE_THROW,V(id),` | `Turnout::setClosed(id, false)` |
| `CLOSE(id)` | `OPCODE_CLOSE,V(id),` | `Turnout::setClosed(id, true)` |
| `TOGGLE_TURNOUT(id)` | `OPCODE_TOGGLE_TURNOUT,V(id),` | `Turnout::setClosed(id, !isThrown)` |

**Definition macros** expand to opcodes that are processed in `begin()`:
- `TURNOUT(id, addr, subaddr, desc)` → creates `DCCTurnout`
- `SERVO_TURNOUT(id, vpin, angle1, angle2, profile, desc)` → creates `ServoTurnout`
- `PIN_TURNOUT(id, vpin, desc)` → creates `VpinTurnout`
- `VIRTUAL_TURNOUT(id, desc)` → creates `VpinTurnout` with VPIN=0

**Hidden state:** Turnouts with `HIDDEN` as description get `setHidden(true)` via `getTurnoutDescription()` returning a string starting with `\x01` (EXRAIL2.cpp:379-383).

### 4.2 Sensor Commands

- `SET(vpin [, count])` / `RESET(vpin [, count])` — Writes HIGH/LOW to vpin range. Kills any blink task on that range first.
- `BLINK(vpin, onMs, offMs)` — Creates a new blink task (separate RMFT2 instance) that toggles the pin between HIGH/LOW with `delayMe(onMs/offMs)` calls.
- `LATCH(vpin)` / `UNLATCH(vpin)` — Sets/clears `LATCH_FLAG` in flags[vpin]. When latched, `readSensor()` always returns true.

### 4.3 Signal Commands

`doSignal(id, rag)` at EXRAIL2.cpp:1386-1482:
1. Fires event handlers (ONRED/ONAMBER/ONGREEN)
2. Updates the signal slot's flags entry
3. Dispatches to hardware based on signal type:
   - **SIGNAL/SIGNALH**: Sets 3 pins directly (LOW=on or HIGH=on)
   - **DCC**: Sends DCC accessory packet
   - **DCCX**: Sends extended accessory packet with aspect value
   - **SERVO**: Moves servo to position corresponding to aspect
   - **NEOPIXEL**: Writes RGB color using two signal slots (RG in one, B in continuation)
   - **VIRTUAL**: No hardware action

**Signal hardware types** (`EXRAIL2.h:133-143`):
- `sigtypeVIRTUAL` — software-only
- `sigtypeSIGNAL` — 3-pin LED, LOW = on
- `sigtypeSIGNALH` — 3-pin LED, HIGH = on
- `sigtypeDCC` — DCC accessory packet
- `sigtypeDCCX` — DCC extended accessory (aspect-based)
- `sigtypeSERVO` — Servo semaphore
- `sigtypeNEOPIXEL` — Neopixel (uses 2 slots: one for RG, continuation for B)
- `sigtypeContinuation` — Second slot for neopixel blue channel

### 4.4 Loco Speed Commands

All delegate to `DCC::setThrottle(loco, speed, direction)`:
- `FWD(speed)`: direction = `!invert`
- `REV(speed)`: direction = `invert`
- `SPEED(speed)`: preserves current direction via `getThrottleDirection()`

**Speed semantics** (DCC convention):
- 0 = STOP
- 1 = EMERGENCY STOP
- 2-127 = normal speed range

**SPEEDUP/SLOWDOWN logic** handles edge cases:
- Won't modify speed if it's 1 (estop) or -1 (loco not found)
- SPEEDUP skips estop (wraps 1→2)
- SLOWDOWN wraps to 0 (stop)
- SPEED_REL is percentage: `(speed * percent) / 100`

### 4.5 I2C / Display / Sound

All "complex" commands (sound, LCD, SCREEN, 7-segment) are implemented via `ANOUT` which generates `OPCODE_SERVO` with profile/duration parameters interpreted by HAL drivers:

```cpp
#define PLAY_TRACK(vpin,track,volume...) ANOUT(vpin,track,volume+0,DFPlayerBase::DF_PLAY)
#define SEG7(vpin,value,format) ANOUT(vpin,(value & 0xFFFF),TM1638::DF_##format,((uint32_t)value)>>16)
```

The `IODevice::writeAnalogue()` function dispatches to registered HAL devices based on VPIN.

### 4.6 Turntable Commands

- `ROTATE(id, position, activity)` — `Turntable::setPosition(id, position, activity)`
- `WAITFORTT(id)` — Polls `Turntable::ttMoving(id)`, returns when done
- `MOVETT(id, steps, activity)` — Relative move, implemented via `OPCODE_SERVO` to EX-Turntable device
- `DCC_TURNTABLE(id, home)` / `EXTT_TURNTABLE(id, vpin, home)` — Create turntable objects in `begin()`

---

## 5. Interactive Parser (EXRAIL2Parser.cpp)

### 5.1 Command Filter

`RMFT2::ComandFilter()` intercepts the `<>` command stream from `DCCEXParser`. It handles:

| `<` Command | Action | File:Line |
|-------------|--------|-----------|
| `<D EXRAIL ON/OFF>` | Enable/disable diagnostics | EXRAIL2Parser.cpp:43-46 |
| `</>` | Status report (tasks, flags, signals) | EXRAIL2Parser.cpp:201-268 |
| `</ PAUSE>` | Pause all EXRAIL tasks | EXRAIL2Parser.cpp:271-283 |
| `</ RESUME>` | Resume all tasks | EXRAIL2Parser.cpp:285-296 |
| `</ FREEALL>` | Force-free all sections | EXRAIL2Parser.cpp:298-301 |
| `</ START [cab] route>` | Manually start a route | EXRAIL2Parser.cpp:303-312 |
| `</ KILL ALL>` | Kill all tasks | EXRAIL2Parser.cpp:319-321 |
| `</ KILL id>` | Kill specific task by ID | EXRAIL2Parser.cpp:328-341 |
| `</ RESERVE id>` | Force-reserve a section | EXRAIL2Parser.cpp:343-344 |
| `</ FREE id>` | Force-free a section | EXRAIL2Parser.cpp:346-347 |
| `</ LATCH id>` | Force-latch a sensor | EXRAIL2Parser.cpp:349-350 |
| `</ UNLATCH id>` | Force-unlatch a sensor | EXRAIL2Parser.cpp:352-353 |
| `</ RED/AMBER/GREEN id>` | Force signal aspect | EXRAIL2Parser.cpp:355-365 |
| `<A addr aspect>` | Intercept DCC aspect for EXRAIL signals | EXRAIL2Parser.cpp:54-58 |
| `<L>` | LCC adapter introduction protocol | EXRAIL2Parser.cpp:67-143 |
| `<JA>` | JMRI route list query | EXRAIL2Parser.cpp:157-183 |
| `<K blockid loco>` | Block enter event | EXRAIL2Parser.cpp:186-191 |
| `<k blockid loco>` | Block exit event | EXRAIL2Parser.cpp:186-191 |

### 5.2 LCC Discovery Protocol

When an LCC adapter connects and sends `<L>` (paramCount=0), EXRAIL:
1. Records `LCCSerial = stream` for future outgoing events
2. Scans RouteCode for LCC opcodes and streams them as `<LS>` events to the adapter
3. Scans for ONLCC/ONACON/ONACOF events and streams them as `<LL>` subscriptions
4. Each `<LL>` event gets an index stored in `onLCCLookup[]` for fast dispatch
5. Sends `<LR>` (ready) when done

When `<L eventid>` arrives: dispatches `startNonRecursiveTask()` for the ONLCC handler.

### 5.3 JMRI Interface

- `<JA>` — Returns route IDs and types
- `<JA id>` — Returns route type (R/A) and description, plus non-default button states

---

## 6. Task System (RMFT2)

### 6.1 Task Ring Structure

```
loopTask ──► TaskA ──► TaskB ──► TaskC ──► loopTask (ring)
               │          │          │
             PC=42      PC=100     PC=200
            loco=3     loco=0     loco=5003
           taskId=1    taskId=2   taskId=15
```

Tasks form a **circular linked list**. `loopTask` points to one task in the ring. Each `loop()` call advances `loopTask = loopTask->next` and calls `loopTask->loop2()`.

### 6.2 Key Task Fields

`EXRAIL2.h:305-321`:
```cpp
RMFT2 *next;                    // Next in ring
int progCounter;                // Byte offset in RouteCode[]
unsigned long delayStart;       // For non-blocking waits
unsigned long delayTime;        // Wait duration
union {
    unsigned long waitAfter;    // Used by OPCODE_AFTER
    unsigned long timeoutStart; // Used by OPCODE_ATTIMEOUT
    VPIN blinkPin;              // Used by blink tasks
};
byte taskId;                    // Index into flags[] (TASK_FLAG)
BlinkState blinkState;          // not_blink/blink_low/blink_high/at_timeout
uint16_t loco;                  // DCC address
bool invert;                    // Direction invert flag
byte pauseSpeed;                // Saved speed for PAUSE/RESUME
int onEventStartPosition;       // For recursion detection
byte stackDepth;                // CALL stack depth (0-4)
int callStack[MAX_STACK_DEPTH]; // Return addresses
```

### 6.3 Task Lifecycle

**Creation** (`EXRAIL2.cpp:403-430`):
1. Scan flags[] for unused TASK_FLAG bit → assign taskId
2. Set TASK_FLAG in flags[taskId]
3. Chain into ring (insert after loopTask)
4. Initialize: delayTime=0, stackDepth=0, onEventStartPosition=-1

**Kill** (`EXRAIL2.cpp:1373-1377`):
```
kill(reason, operand):
  if reason: DIAG("EXRAIL ERROR pc=%d, cab=%d, %S %d")
  delete this
```

**Destructor** (`EXRAIL2.cpp:433-448`):
1. If loco>0 and NOT an event handler: estop the loco
2. Clear TASK_FLAG in flags[taskId]
3. Unlink from ring

### 6.4 Recursion Prevention

Event handlers use `startNonRecursiveTask()` which checks if a task with the same `onEventStartPosition` and `loco` already exists:

`EXRAIL2.cpp:1609-1623`:
```cpp
void RMFT2::startNonRecursiveTask(const FSH* reason, int16_t id,int pc, uint16_t loco) {
  RMFT2 * task=loopTask;
  while(task) {
    if (task->onEventStartPosition==pc && task->loco==loco) {
      DIAG(F("Recursive ON%S(%d)"),reason, id);
      return;  // prevent duplicate handler
    }
    task=task->next;
    if (task==loopTask) break;
  }
  task=new RMFT2(pc,loco);
  task->onEventStartPosition=pc;
}
```

### 6.5 Blink Tasks

`BLINK(vpin, onMs, offMs)` creates a **separate RMFT2 task** dedicated to blinking:

`EXRAIL2.cpp:799-807`:
```cpp
case OPCODE_BLINK:
   killBlinkOnVpin(operand);
   auto newtask=new RMFT2(progCounter);
   newtask->blinkPin=operand;
   newtask->blinkState=blink_low;
   break;
```

The blink task reuses the same progCounter, so `loop2()` enters the blink state machine at lines 543-556 instead of normal execution. `killBlinkOnVpin()` in `EXRAIL2.cpp:1588-1607` scans all tasks and kills any blink task operating on the specified VPIN range.

### 6.6 PAUSE/RESUME

`PAUSE` (`EXRAIL2.cpp:809-812`):
- Calls `DCC::estopAll()` to stop all locos
- Sets `pausingTask = this`
- Saves each task's speed via `pause()` (`EXRAIL2.cpp:518-521`)

When `pausingTask` is set, only the paused task (or nobody) gets service:
```cpp
if (pausingTask==NULL || pausingTask==loopTask) loopTask->loop2();
```

`RESUME` (`EXRAIL2.cpp:856-860`):
- Clears `pausingTask`
- Restores all loco speeds via `resume()` (`EXRAIL2.cpp:522-525`)

### 6.7 Task Scheduling Schema

```
           Arduino loop()
                │
    ┌───────────▼───────────────┐
    │ EXRAILSensor::checkAll()  │  (if FEATURE_SENSOR)
    └───────────┬───────────────┘
                │
    ┌───────────▼───────────────┐
    │ loopTask = loopTask->next │  round-robin advance
    └───────────┬───────────────┘
                │
    ┌───────────▼───────────────┐
    │ Is pausingTask set?      │───YES──→ skip if pausingTask≠loopTask
    └───────────┬───────────────┘
                │ NO
    ┌───────────▼───────────────┐
    │ loopTask->loop2()         │  execute ONE instruction
    └───────────┬───────────────┘
                │
       ┌────────┴────────┐
       │                 │
   normal opcode     blocking opcode
   SKIPOP            delayMe() + return
       │                 │
       ▼                 ▼
   next loop()      stays on same PC
   will execute     time check fails,
   next opcode      returns early
```

---

## 7. Error Handling

### 7.1 Compile-Time Validation (EXRAILAsserts.h)

All validation uses C++ `static_assert`. Checks include:

| Check | Method | Message |
|-------|--------|---------|
| Duplicate sequence IDs | `seqCount(id)==1` | "Duplicate ROUTE/AUTOMATION/SEQUENCE" |
| Invalid CALL/FOLLOW target | `seqCount(id)>0` | "Sequence not found" |
| START/SENDLOCO target validity | `seqCount(id)>0` | "Sequence not found" |
| Speed range (FWD/REV/SPEED) | `speed>=0 && speed<128` | "Speed out of valid range 0-127" |
| SPEEDUP/SLOWDOWN range | `step>=0 && step<128` | "Speed step out of valid range 0-127" |
| SPEED_REL range | `percent>0 && percent<=500` | "Speed out of valid range 1-500 %" |
| LATCH/UNLATCH range | `id>=0 && id<MAX_FLAGS` | "Id out of valid range 0-255" |
| RESERVE/FREE/IFRESERVE range | `id>=0 && id<MAX_FLAGS` | "Id out of valid range 0-255" |
| ASPECT address | `address <= 2044` | "invalid Address" |
| Pin conflict | `!unsafePin(vpin)` | "Pin is used by Motor Shield" |
| Signal pin conflict | `!unsafePin(redpin/amberpin/greenpin)` | Per-pin messages |

**Pin conflict detection:** `EXRAILAsserts.h:66-81` captures motor shield pins from the `MOTOR_SHIELD_TYPE` macro and `PIN_BLACKLIST` defines, then checks SET/RESET/BLINK/SIGNAL/SIGNALH pins against this list at compile time.

### 7.2 Runtime Error Handling

**Invalid opcode:** `EXRAIL2.cpp:1346`:
```cpp
default:
    kill(F("INVOP"),operand);
```

**Missing ENDIF:** `EXRAIL2.cpp:481`:
```cpp
case OPCODE_ENDEXRAIL:
    kill(F("missing ENDIF"), nest);
```

**CALL stack overflow:** `EXRAIL2.cpp:1038-1039`:
```cpp
if (stackDepth==MAX_STACK_DEPTH) {
    kill(F("CALL stack"), stackDepth);
}
```

**RETURN from empty stack:** `EXRAIL2.cpp:1074-1075`:
```cpp
if (stackDepth==0) {
    kill(F("RETURN stack"));
}
```

**FOLLOW/CALL to unknown sequence:** `EXRAIL2.cpp:1033-1034`:
```cpp
progCounter=routeLookup->find(operand);
if (progCounter<0) kill(F("FOLLOW unknown"), operand);
```

**OUTPUT format:** `EXRAIL2.cpp:1373-1377`:
```cpp
void RMFT2::kill(const FSH * reason, int operand) {
  if (reason) DIAG(F("EXRAIL ERROR pc=%d, cab=%d, %S %d"), progCounter,loco, reason, operand);
  else if (diag) DIAG(F("ENDTASK at pc=%d"), progCounter);
  delete this;
}
```

### 7.3 Safety Mechanisms

| Mechanism | Implementation | Location |
|-----------|---------------|----------|
| **Watchdog timer** | Arduino watchdog (if enabled by user config) | Platform-level, not EXRAIL |
| **RESERVE estop** | If section already reserved, estop loco and retry after 500ms | EXRAIL2.cpp:705-712 |
| **WAIT_WHILE_RED** | Stops loco (speed 0) while signal is red | EXRAIL2.cpp:907-914 |
| **Unused task ID** | `taskId=255` if all 256 flags are in use | EXRAIL2.cpp:407-414 |
| **Recursion prevention** | `startNonRecursiveTask()` checks for duplicate (event, loco) | EXRAIL2.cpp:1609-1623 |
| **Blink task cleanup** | `killBlinkOnVpin()` before SET/RESET/Signal | EXRAIL2.cpp:796, 1462, 1469, 1474 |
| **Loco estop on task kill** | Destructor estops loco if not an event handler | EXRAIL2.cpp:437 |
| **PAUSE estop** | `PAUSE` calls `DCC::estopAll()` | EXRAIL2.cpp:810 |
| **Compile-time pin safety** | `unsafePin()` constexpr prevents using motor shield pins | EXRAILAsserts.h:77-81 |

### 7.4 Diagnostics

Enable via `<D EXRAIL ON>`:
- Each sensor hit prints `"EXRAIL Sensor %d hit"`
- Each task kill prints `"ENDTASK at pc=%d"` or `"EXRAIL ERROR pc=%d, cab=%d, %S %d"`
- Task creation and opcode execution (if `diag` is true)

`</>` STATUS shows:
- All tasks: ID, PC, LOCO, invert flag, wait type (AT/AFTER/DELAY/RESERVE)
- Blink tasks distinguished from normal tasks
- All flags with SECTION_FLAG or LATCH_FLAG set
- All signals and their current aspect

---

## Appendix: Execution Flow Diagrams

### A. Instruction Fetch-Decode-Execute

```
loop2() entry
    │
    ├── delay pending? ──YES──→ return (don't advance)
    │
    ├── blink task? ──YES──→ toggle pin, delayMe, return
    │
    ├── GET_OPCODE: read byte at progCounter from RouteCode[]
    │
    ├── getOperand(0): read bytes at (progCounter+1, progCounter+2)
    │
    ├── if (opcode > IF_TYPE_OPCODES && skipIf): call skipIfBlock()
    │
    ├── switch(opcode):
    │   ├── case OPCODE_THROW:     Turnout::setClosed() → break
    │   ├── case OPCODE_FWD:       DCC::setThrottle()   → break
    │   ├── case OPCODE_AT:        readSensor()? break : delayMe(50)+return
    │   ├── case OPCODE_DELAYMS:   delayMe(operand)     → return (waits)
    │   ├── case OPCODE_FOLLOW:    progCounter = lookup  → return
    │   ├── case OPCODE_ENDTASK:   kill()               → return
    │   └── ...
    │
    ├── if (skipIf): skipIfBlock() → skip to ELSE/ENDIF
    │
    └── SKIPOP (progCounter += 3) → advance to next instruction
```

### B. Lookup Table Build (begin())

```
RMFT2::begin()
    │
    ├── Register CommandFilter with DCCEXParser
    ├── Clear flags[256]
    │
    ├── Build routeLookup:    Scan RouteCode for OPCODE_ROUTE/AUTOMATION/SEQUENCE
    ├── Build onThrowLookup:  Scan RouteCode for OPCODE_ONTHROW
    ├── Build onCloseLookup:  Scan RouteCode for OPCODE_ONCLOSE
    ├── Build onChangeLookup: Scan RouteCode for OPCODE_ONCHANGE
    ├── Build onActivateLookup:  OPCODE_ONACTIVATE
    ├── Build onDeactivateLookup: OPCODE_ONDEACTIVATE
    ├── Build onClockLookup:  OPCODE_ONTIME
    ├── Build onRotateLookup  OPCODE_ONROTATE
    ├── Build onRed/Amber/GreenLookup
    ├── Build signalLookup:   Scan SignalDefinitions[]
    │
    ├── Second pass (RouteCode scan for definitions):
    │   ├── configureInput for AT/ATTIMEOUT2/AFTER/IF/IFNOT pins
    │   ├── configureAnalogIn for ATGTE/ATLT/DRIVE pins
    │   ├── Create EXRAILSensor for ONSENSOR/ONBUTTON/ONBITMAP
    │   ├── Create Turnout/ServoTurnout/VpinTurnout objects
    │   ├── Create Turntable objects
    │   └── new RMFT2(pc) for each AUTOSTART marker
    │
    └── Ready for runtime
```

### C. Event Flow

```
External event occurs (turnout thrown, sensor activated, etc.)
    │
    ├── Turnout::setClosed() → RMFT2::turnoutEvent(id, closed)
    │   └── onCloseLookup→handleEvent() or onThrowLookup→handleEvent()
    │       └── startNonRecursiveTask(reason, id, pc, loco)
    │           ├── Check for recursive call (same pc+loco)
    │           └── new RMFT2(pc, loco)  → new task in ring
    │
    ├── IODevice change → RMFT2::changeEvent(vpin, change)
    │   └── onChangeLookup→handleEvent()
    │       └── startNonRecursiveTask()
    │
    ├── DCC accesssory → RMFT2::activateEvent(addr, active)
    │   └── onActivateLookup→handleEvent() or onDeactivateLookup→handleEvent()
    │
    ├── Track power → RMFT2::powerEvent(track, overload)
    │   └── onOverloadLookup→handleEvent()
    │
    ├── EXRAILSensor::checkAll() detects change
    │   └── new RMFT2(progCounter)  → start handler sequence
    │
    └── doSignal(id, rag):
        ├── onRed/Amber/GreenLookup→handleEvent()
        └── Set hardware, update flags[]
```

---

*End of EXRAIL Runtime Deep-Dive Analysis*
