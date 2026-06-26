# EXRAIL Command Reference — Rail Project

> **Purpose**: Complete reference of EXRAIL commands relevant to the Rail compiler codegen backend.
> **Target**: D-03 MVP scope (startup + intrinsics + bindings + composites)
> **Sources**: Obsidian vault `exrail.md` (categorized reference with MVP priorities), DCC-EX official docs at https://dcc-ex.com/exrail/exrail-command-reference.html, and Rail `semantics.md`.

---

## Table of Contents

1. [MVP-Relevant Command Categories](#1-mvp-relevant-command-categories)
   - [1.1 I/O — Output](#11-io--output)
   - [1.2 Sensor / Input](#12-sensor--input)
   - [1.3 Flow Control — Non-blocking (Conditionals, Timers)](#13-flow-control--non-blocking-conditionals-timers)
   - [1.4 Flow Control — Blocking](#14-flow-control--blocking)
   - [1.5 Declaration / Entry Point Blocks](#15-declaration--entry-point-blocks)
   - [1.6 Turnout / Point Control](#16-turnout--point-control)
   - [1.7 Signal Control](#17-signal-control)
   - [1.8 Loco / Train Control](#18-loco--train-control)
   - [1.9 Device Object Declarations](#19-device-object-declarations)
   - [1.10 Event / Callback Registrations](#110-event--callback-registrations)
   - [1.11 Flag / Latch / Bitmap / Block Operations](#111-flag--latch--bitmap--block-operations)
   - [1.12 Jump / Branch (Sequence Control)](#112-jump--branch-sequence-control)
   - [1.13 Display / Serial / Communication](#113-display--serial--communication)
   - [1.14 Power / Track Control](#114-power--track-control)
   - [1.15 Misc / Other](#115-misc--other)
2. [EXRAIL Output Structure](#2-exrail-output-structure)
3. [Intrinsic Name Mapping](#3-intrinsic-name-mapping)

---

## 1. MVP-Relevant Command Categories

**Priority scale**: 1 = essential for MVP, 5 = deferred

### 1.1 I/O — Output

| Command | Syntax | Description | MVP Priority |
|---------|--------|-------------|:---:|
| `SET` | `SET(vpin [,count])` | Set pin HIGH (optionally a range of pins) | 1 |
| `RESET` | `RESET(vpin [,count])` | Set pin LOW (optionally a range of pins) | 1 |
| `WRITE` | `WRITE(vpin, value)` | Analog write (PWM) to pin | 2 |
| `PWM` | `PWM(vpin, value)` | PWM output set | 2 |
| `SERVO` | `SERVO(vpin, angle [,profile])` | Set servo position | 1 |
| `SERVO2` | `SERVO2(vpin, position, duration)` | Timed servo move | 2 |
| `CONFIGURE_SERVO` | `CONFIGURE_SERVO(vpin, pos1, pos2, profile)` | Configure servo parameters | 1 |
| `BLINK` | `BLINK(vpin, on_ms, off_ms)` | Start blinking; stop with SET/RESET | 3 |
| `LED` | `LED(vpin, r, g, b)` | RGB LED set | 3 |
| `FADE` | `FADE(vpin, value, ms)` | Fade output over ms | 3 |
| `ANOUT` | `ANOUT(vpin, value, param1, param2)` | HAL analog output | 3 |
| `NEOPIXEL` | `NEOPIXEL(vpin, r, g, b, count...)` | Neopixel strip control | 3 |
| `SETFREQ` | `SETFREQ(freq)` | Set PWM frequency | 3 |

**Rail mapping**:
- `pin_name.on()` → `SET(vpin)`
- `pin_name.off()` → `RESET(vpin)`
- `pin.write(value)` → `WRITE(vpin, value)`
- `servo.set(position)` → `SERVO(vpin, position [,profile])`
- `servo.move(position, duration)` → `SERVO2(vpin, position, duration)`

---

### 1.2 Sensor / Input

| Command | Syntax | Description | MVP Priority |
|---------|--------|-------------|:---:|
| `SENSOR` | `SENSOR(vpin)` | Read sensor state (returns bool) | 1 |
| `IF` | `IF(vpin)` | Test sensor active (non-blocking) | 1 |
| `IFNOT` | `IFNOT(vpin)` | Test sensor inactive (non-blocking) | 1 |
| `IF_ALL` | `IF_ALL(vpinList...)` | Test all sensors active | 2 |
| `IF_ANY` | `IF_ANY(vpinList...)` | Test any sensor active | 2 |
| `AT` | `AT(vpin)` | Block: wait until sensor active | 2 |
| `AFTER` | `AFTER(vpin [,debounce_ms])` | Block: wait active then inactive | 2 |
| `SENSORON` | `SENSORON(vpin)` | Block: wait active | 3 |
| `SENSOROFF` | `SENSOROFF(vpin)` | Block: wait inactive | 3 |
| `ATTIMEOUT` | `ATTIMEOUT(vpin, ms)` | Block: wait with timeout | 2 |
| `LATCH` | `LATCH(vpin)` | Lock sensor ON (software override) | 2 |
| `UNLATCH` | `UNLATCH(vpin)` | Unlock sensor | 2 |

**Rail mapping**:
- `sensor.active` (in condition) → `IF(vpin)` / `IFNOT(vpin)`
- `sensor.wait_until_active()` → `AT(vpin)`
- `sensor.wait_until_inactive()` → `SENSOROFF(vpin)`
- `sensor.latch_on()` → `LATCH(vpin)`
- `sensor.latch_off()` → `UNLATCH(vpin)`

---

### 1.3 Flow Control — Non-blocking (Conditionals, Timers)

| Command | Syntax | Description | MVP Priority |
|---------|--------|-------------|:---:|
| `DELAY` | `DELAY(ms)` | Non-blocking wait in ms | 1 |
| `DELAYRANDOM` | `DELAYRANDOM(min, max)` | Non-blocking random delay | 2 |
| `DELAYMINS` | `DELAYMINS(minutes)` | Non-blocking wait in minutes | 2 |
| `IF` | `IF(vpin) ... ELSE ... ENDIF` | Conditional (digital in) | 1 |
| `IFNOT` | `IFNOT(vpin) ... ENDIF` | Conditional (digital in, inverted) | 1 |
| `IFTHROWN` | `IFTHROWN(turnout_id)` | Test turnout state | 1 |
| `IFCLOSED` | `IFCLOSED(turnout_id)` | Test turnout closed | 1 |
| `IFRED` | `IFRED(signal_id)` | Test signal aspect red | 1 |
| `IFAMBER` | `IFAMBER(signal_id)` | Test signal aspect amber | 1 |
| `IFGREEN` | `IFGREEN(signal_id)` | Test signal aspect green | 1 |
| `IFGTE` | `IFGTE(vpin, value)` | Test analog >= value | 3 |
| `IFLT` | `IFLT(vpin, value)` | Test analog < value | 3 |
| `IFRANDOM` | `IFRANDOM(percent)` | Probabilistic branch | 3 |
| `IFTIMEOUT` | `IFTIMEOUT` | Test timeout flag from ATTIMEOUT | 2 |
| `IFLOCO` | `IFLOCO(loco_id_list...)` | Test current loco against list | 3 |
| `IFRESERVE` | `IFRESERVE(token_id)` | Conditional block reserve | 2 |
| `IFBITMAP_ALL` | `IFBITMAP_ALL(vpin, mask)` | Test all bits set | 1 |
| `IFBITMAP_ANY` | `IFBITMAP_ANY(vpin, mask)` | Test any bits set | 1 |
| `IFSTASH` | `IFSTASH(stash_id)` | Test stash has a loco | 3 |
| `IFSTASHED_HERE` | `IFSTASHED_HERE(stash_id)` | Test this loco in stash | 3 |

**Rail mapping**:
- `if (cond) { ... } else { ... }` → `IF(cond) ... ELSE ... ENDIF`
- `delay(ms)` → `DELAY(ms)`
- `cond1 and cond2` → `IF_ALL(vpin_list...)`
- `cond1 or cond2` → `IF_ANY(vpin_list...)`

---

### 1.4 Flow Control — Blocking

| Command | Syntax | Description | MVP Priority |
|---------|--------|-------------|:---:|
| `DONE` | `DONE` | Terminate task (stops loco if any) | 1 |
| `ENDTASK` | `ENDTASK` | Same as DONE | 1 |
| `AT` | `AT(vpin)` | Wait until sensor active | 2 |
| `AFTER` | `AFTER(vpin [,debounce_ms])` | Wait active then inactive | 2 |
| `SENSORON` | `SENSORON(vpin)` | Wait active | 3 |
| `SENSOROFF` | `SENSOROFF(vpin)` | Wait inactive | 3 |
| `ATTIMEOUT` | `ATTIMEOUT(vpin, ms)` | Wait with timeout | 2 |
| `WAITFOR` | `WAITFOR(pin)` | Wait for servo/DFPlayer to finish | 3 |
| `WAIT_WHILE_RED` | `WAIT_WHILE_RED(signal_id)` | Wait until signal not red | 3 |

**Rail mapping**:
- `sensor.wait_until_active()` → `AT(vpin)`
- `sensor.wait_until_inactive()` → `SENSOROFF(vpin)`

---

### 1.5 Declaration / Entry Point Blocks

| Command | Syntax | Description | MVP Priority |
|---------|--------|-------------|:---:|
| `AUTOMATION` | `AUTOMATION(id, "desc")` | Entry: advertised to throttles, loco handoff | 1 |
| `ROUTE` | `ROUTE(id, "desc")` | Entry: route button on throttles | 2 |
| `SEQUENCE` | `SEQUENCE(id)` | Entry: internal, not advertised | 1 |
| `AUTOSTART` | `AUTOSTART` | Auto-start this sequence at boot | 1 |
| `ALIAS` | `ALIAS(name, value)` | Define named constant | 1 |

**Rail mapping**:
- `startup { ... }` → generates `SEQUENCE(id)` with `AUTOSTART`
- `automation { ... }` → generates `AUTOMATION(id, "desc")`
- `pin name = N` → generates `ALIAS(NAME, N)`

---

### 1.6 Turnout / Point Control

| Command | Syntax | Description | MVP Priority |
|---------|--------|-------------|:---:|
| `THROW` | `THROW(turnout_id)` | Set diverging route | 1 |
| `CLOSE` | `CLOSE(turnout_id)` | Set straight route | 1 |
| `TURNOUT` | `TURNOUT(turnout_id, state)` | General state set | 1 |
| `TOGGLE_TURNOUT` | `TOGGLE_TURNOUT(turnout_id)` | Toggle state | 1 |
| `IFTHROWN` | `IFTHROWN(turnout_id)` | Test thrown | 1 |
| `IFCLOSED` | `IFCLOSED(turnout_id)` | Test closed | 1 |
| `ACTIVATE` | `ACTIVATE(addr, subaddr)` | DCC accessory packet | 3 |
| `DEACTIVATE` | `DEACTIVATE(addr, subaddr)` | DCC accessory deactivate | 3 |

**Rail mapping**:
- `turnout.throw()` → `THROW(id)`
- `turnout.close()` → `CLOSE(id)`
- `turnout.toggle()` → `TOGGLE_TURNOUT(id)`
- `turnout.thrown` (in condition) → `IFTHROWN(id)`

---

### 1.7 Signal Control

| Command | Syntax | Description | MVP Priority |
|---------|--------|-------------|:---:|
| `SIGNAL` | `SIGNAL(redpin, amberpin, greenpin)` | Decl: define signal (pins) | 1 |
| `SIGNALH` | `SIGNALH(red, amber, green)` | Decl: horizontal signal | 1 |
| `RED` | `RED(signal_id)` | Set aspect to red | 1 |
| `AMBER` | `AMBER(signal_id)` | Set aspect to amber | 1 |
| `GREEN` | `GREEN(signal_id)` | Set aspect to green | 1 |
| `ASPECT` | `ASPECT(addr, value)` | Advanced DCC aspect | 3 |
| `IFRED` | `IFRED(signal_id)` | Test red aspect | 2 |
| `IFAMBER` | `IFAMBER(signal_id)` | Test amber aspect | 2 |
| `IFGREEN` | `IFGREEN(signal_id)` | Test green aspect | 2 |
| `WAIT_WHILE_RED` | `WAIT_WHILE_RED(signal_id)` | Block until not red | 3 |
| `VIRTUAL_SIGNAL` | `VIRTUAL_SIGNAL(id)` | Decl: software-only signal | 2 |
| `DCC_SIGNAL` | `DCC_SIGNAL(id, addr, subaddr)` | Decl: DCC signal | 3 |
| `SERVO_SIGNAL` | `SERVO_SIGNAL(vpin, r, a, g)` | Decl: semaphore signal | 3 |
| `NEOPIXEL_SIGNAL` | `NEOPIXEL_SIGNAL(vpin, r, a, g)` | Decl: neopixel signal | 3 |

**Rail mapping**:
- `signal.red()` → `RED(signal_id)`
- `signal.amber()` → `AMBER(signal_id)`
- `signal.green()` → `GREEN(signal_id)`
- `signal.aspect(n)` → `ASPECT(addr, n)` (DCC signals only)
- The signal ID for RED/AMBER/GREEN is the red pin number (or alias) for pin signals

---

### 1.8 Loco / Train Control

| Command | Syntax | Description | MVP Priority |
|---------|--------|-------------|:---:|
| `SETLOCO` | `SETLOCO(addr)` | Set active loco for subsequent commands | 1 |
| `SPEED` | `SPEED(n)` | Set speed (0-127; 0=stop, 1=estop) | 1 |
| `FWD` | `FWD(speed)` | Set forward speed | 1 |
| `REV` | `REV(speed)` | Set reverse speed | 1 |
| `STOP` | `STOP` | Stop loco | 1 |
| `ESTOP` | `ESTOP` | Emergency stop this loco | 1 |
| `ESTOPALL` | `ESTOPALL` | Emergency stop all locos | 2 |
| `FON` | `FON(func)` | Function ON | 1 |
| `FOFF` | `FOFF(func)` | Function OFF | 1 |
| `FTOGGLE` | `FTOGGLE(func)` | Toggle function | 1 |
| `LOCO` | `LOCO(addr, speed)` | Set speed directly on addr | 1 |
| `LOCO` | `LOCO(addr, speed, steps)` | Set speed over N steps (momentum) | 2 |
| `LOCOF` | `LOCOF(addr, func, state)` | Set function on loco | 1 |
| `FORWARDS` | `FORWARDS(addr)` | Set direction forward | 1 |
| `REVERSE` | `REVERSE(addr)` | Set direction reverse | 1 |
| `MOMENTUM` | `MOMENTUM(accel, decel)` | Set accel/decel rates | 2 |
| `SAVE_SPEED` | `SAVE_SPEED` | Save current speed | 3 |
| `RESTORE_SPEED` | `RESTORE_SPEED` | Restore saved speed | 3 |
| `ROSTER` | `ROSTER(cab, name, funcmap...)` | Decl: loco roster entry | 2 |

**Rail mapping** (inside `for loco(addr)` actor):
- `loco.speed(n)` → `FWD(n)` or `REV(n)` depending on direction, or `SPEED(n)`
- `loco.forward(n)` → `FWD(n)`
- `loco.reverse(n)` → `REV(n)`
- `loco.stop()` → `STOP`
- `loco.estop()` → `ESTOP`
- `loco.function_on(n)` → `FON(n)`
- `loco.function_off(n)` → `FOFF(n)`
- `loco.function_toggle(n)` → `FTOGGLE(n)`

---

### 1.9 Device Object Declarations

| Command | Syntax | Description | MVP Priority |
|---------|--------|-------------|:---:|
| `PIN_TURNOUT` | `PIN_TURNOUT(id, vpin, "desc")` | Decl: pin turnout | 1 |
| `TURNOUT` | `TURNOUT(id, addr, subaddr, "desc")` | Decl: DCC turnout | 1 |
| `TURNOUTL` | `TURNOUTL(id, addr, "desc")` | Decl: DCC linear turnout | 2 |
| `SERVO_TURNOUT` | `SERVO_TURNOUT(id, vpin, active, inactive, profile, "desc")` | Decl: servo turnout | 1 |
| `VIRTUAL_TURNOUT` | `VIRTUAL_TURNOUT(id, "desc")` | Decl: software-only | 2 |
| `SIGNAL` | `SIGNAL(redpin, amber, green)` | Decl: signal by 3 pins | 1 |
| `SIGNALH` | `SIGNALH(red, amber, green)` | Decl: horizontal signal | 1 |
| `DCC_SIGNAL` | `DCC_SIGNAL(id, addr, subaddr)` | Decl: DCC signal | 3 |
| `VIRTUAL_SIGNAL` | `VIRTUAL_SIGNAL(id)` | Decl: virtual signal | 2 |
| `SERVO_SIGNAL` | `SERVO_SIGNAL(vpin, r, a, g)` | Decl: semaphore | 3 |
| `NEOPIXEL_SIGNAL` | `NEOPIXEL_SIGNAL(vpin, r, a, g)` | Decl: neopixel | 3 |
| `CONFIGURE_SERVO` | `CONFIGURE_SERVO(vpin, p1, p2, profile)` | Decl: servo config | 1 |
| `ROSTER` | `ROSTER(cab, name, funcmap...)` | Decl: loco roster | 2 |
| `HAL` | `HAL(hall_param...)` | Decl: HAL config | 3 |

**Rail mapping** — device constructors map to declaration commands:

| Rail Source | EXRAIL Output |
|-------------|---------------|
| `PinTurnout(id, pin, "desc")` | `PIN_TURNOUT(id, pin, "desc")` |
| `DccTurnout(id, addr, subaddr, "desc")` | `TURNOUT(id, addr, subaddr, "desc")` |
| `ServoTurnout(id, pin, thrown, closed, profile, "desc")` | `SERVO_TURNOUT(id, pin, thrown, closed, profile, "desc")` |
| `Signal(r, a, g)` | `SIGNAL(r, a, g)` — uses ALIAS names for pins |
| `DccSignal(id, addr, subaddr)` | `DCC_SIGNAL(id, addr, subaddr)` |
| `ServoSignal(pin, r, a, g)` | `SERVO_SIGNAL(pin, r, a, g)` |
| `Servo(pin, p1, p2, profile)` | `CONFIGURE_SERVO(pin, p1, p2, profile)` |
| `Sensor(pin)` | *(no codegen — pin number tracked, used inline)* |

---

### 1.10 Event / Callback Registrations

| Command | Syntax | Description | MVP Priority |
|---------|--------|-------------|:---:|
| `ONSENSOR` | `ONSENSOR(vpin)` | Sensor triggered | 1 |
| `ONCHANGE` | `ONCHANGE(vpin)` | Pin changes state | 1 |
| `ONTHROW` | `ONTHROW(turnout_id)` | Turnout thrown | 1 |
| `ONCLOSE` | `ONCLOSE(turnout_id)` | Turnout closed | 1 |
| `ONRED` | `ONRED(signal_id)` | Signal turns red | 1 |
| `ONAMBER` | `ONAMBER(signal_id)` | Signal turns amber | 1 |
| `ONGREEN` | `ONGREEN(signal_id)` | Signal turns green | 1 |
| `ONBITMAP` | `ONBITMAP(vpin)` | Bitmap value changed | 2 |
| `ONBUTTON` | `ONBUTTON(vpin)` | Button pressed (debounced) | 2 |
| `ONACTIVATE` | `ONACTIVATE(addr, subaddr)` | DCC accessory activated | 3 |
| `ONDEACTIVATE` | `ONDEACTIVATE(addr, subaddr)` | DCC accessory deactivated | 3 |
| `ONOVERLOAD` | `ONOVERLOAD(track_id)` | Track overload detected | 3 |
| `ONTIME` | `ONTIME(minutes_in_day)` | Time-of-day trigger (0-1439) | 3 |
| `ONCLOCKTIME` | `ONCLOCKTIME(hours, mins)` | Fast clock time trigger | 3 |
| `ONCLOCKMINS` | `ONCLOCKMINS(mins)` | Fast clock minute interval | 3 |
| `ONBLOCKENTER` | `ONBLOCKENTER(block_id)` | Train enters virtual block | 2 |
| `ONBLOCKEXIT` | `ONBLOCKEXIT(block_id)` | Train exits virtual block | 2 |
| `ONRAILSYNCON` | `ONRAILSYNCON` | RailSync ON event | 3 |
| `ONRAILSYNCOFF` | `ONRAILSYNCOFF` | RailSync OFF event | 3 |

**Rail mapping** (in actor state machine transitions):
- `on sensor.active => TargetState do { ... }` → `ONSENSOR(vpin) { ... }`
- `on turnout.thrown => TargetState do { ... }` → `ONTHROW(turnout_id) { ... }`
- `on signal.red => TargetState do { ... }` → `ONRED(signal_id) { ... }`

**Edge-triggered dispatch pattern** (from semantics.md):
```cpp
// Each actor compiles to one ON* handler per unique event source
// All handlers serialized via RESERVE/FREE lock
ONSENSOR(SENSOR_A)
  RESERVE(LOCK_TOKEN)
  IFBITMAP_ALL(CROSSING_STATE, CROSSING_IDLE)
    BITMAP_SET(CROSSING_STATE, CROSSING_WARNING)
    // ... actions ...
  ENDIF
  FREE(LOCK_TOKEN)
```

---

### 1.11 Flag / Latch / Bitmap / Block Operations

| Command | Syntax | Description | MVP Priority |
|---------|--------|-------------|:---:|
| `BITMAP_SET` | `BITMAP_SET(vpin, value)` | Set full bitmap value | 1 |
| `BITMAP_CLR` | `BITMAP_CLR(vpin)` | Clear bitmap value | 1 |
| `BITMAP_GET` | `BITMAP_GET(vpin)` | Read bitmap value | 2 |
| `BITMAP_AND` | `BITMAP_AND(vpin, mask)` | Bitwise AND | 2 |
| `BITMAP_OR` | `BITMAP_OR(vpin, mask)` | Bitwise OR | 2 |
| `BITMAP_XOR` | `BITMAP_XOR(vpin, mask)` | Bitwise XOR | 2 |
| `BITMAP_INC` | `BITMAP_INC(vpin)` | Increment bitmap | 2 |
| `BITMAP_DEC` | `BITMAP_DEC(vpin)` | Decrement bitmap | 2 |
| `IFBITMAP_ALL` | `IFBITMAP_ALL(vpin, mask)` | Test all bits set | 1 |
| `IFBITMAP_ANY` | `IFBITMAP_ANY(vpin, mask)` | Test any bits set | 1 |
| `RESERVE` | `RESERVE(token_id)` | Reserve virtual block (0-255) | 1 |
| `FREE` | `FREE(token_id)` | Free virtual block | 1 |
| `FREEALL` | `FREEALL` | Free all virtual blocks | 2 |
| `LATCH` | `LATCH(vpin)` | Lock sensor ON (software) | 2 |
| `UNLATCH` | `UNLATCH(vpin)` | Unlock sensor | 2 |
| `STASH` | `STASH(stash_id)` | Store current loco | 3 |
| `PICKUP_STASH` | `PICKUP_STASH(stash_id)` | Retrieve loco from stash | 3 |
| `IFSTASH` | `IFSTASH(stash_id)` | Test stash has a loco | 3 |
| `IFSTASHED_HERE` | `IFSTASHED_HERE(stash_id)` | Test this loco in stash | 3 |

**Rail mapping**:
- `flag.set()` → `SET(vpin)` (for inter-actor communication flags)
- `flag.reset()` → `RESET(vpin)`
- `flag.active` (in condition) → `IF(vpin)`
- Actor state encoding: each state is a bit position; `BITMAP_SET(state_vpin, STATE_VALUE)` to enter state, `IFBITMAP_ALL(state_vpin, STATE_VALUE)` to test

---

### 1.12 Jump / Branch (Sequence Control)

| Command | Syntax | Description | MVP Priority |
|---------|--------|-------------|:---:|
| `FOLLOW` | `FOLLOW(id)` | GOTO sequence (no return) | 2 |
| `CALL` | `CALL(id)` | Call sequence, expects RETURN | 3 |
| `RETURN` | `RETURN` | Return from CALL | 3 |
| `START` | `START(id)` | Start parallel sequence (no loco) | 2 |
| `SENDLOCO` | `SENDLOCO(loco, seq_id)` | Start sequence with given loco | 2 |
| `START_SEND` | `START_SEND(seq_id)` | Hand off current loco to new seq | 2 |
| `START_SHARED` | `START_SHARED(seq_id)` | Share loco with new seq | 3 |
| `RESTART` | `RESTART(id)` | Restart a sequence from beginning | 2 |
| `STOP` | `STOP(id)` | Stop a running sequence | 2 |
| `PAUSE` | `PAUSE` | Pause ALL automation | 3 |
| `RESUME` | `RESUME` | Resume ALL automation | 3 |
| `KILLALL` | `KILLALL` | Kill all running tasks | 3 |
| `ENDTASK` | `ENDTASK` | Same as DONE | 1 |
| `RANDOM_FOLLOW` | `RANDOM_FOLLOW(id...)` | Randomly FOLLOW one | 3 |
| `RANDOM_CALL` | `RANDOM_CALL(id...)` | Randomly CALL one | 3 |

---

### 1.13 Display / Serial / Communication

| Command | Syntax | Description | MVP Priority |
|---------|--------|-------------|:---:|
| `PRINT` | `PRINT("text")` | Serial log | 2 |
| `PRINTLN` | `PRINTLN("text")` | Serial log with newline | 2 |
| `BROADCAST` | `BROADCAST(msg)` | Send to all throttles (DCC-EX protocol) | 3 |
| `MESSAGE` | `MESSAGE(msg)` | Send throttle message | 3 |
| `WITHROTTLE` | `WITHROTTLE(msg)` | Send WiThrottle protocol message | 3 |
| `PARSE` | `PARSE(msg)` | Parse and execute DCC-EX command | 3 |
| `SERIAL` | `SERIAL(msg)` | Raw serial to specific port | 3 |
| `LCD` | `LCD(row, "text")` | LCD display (16x2 etc) | 3 |
| `OLED` | `OLED(row, "text")` | OLED display | 3 |

---

### 1.14 Power / Track Control

| Command | Syntax | Description | MVP Priority |
|---------|--------|-------------|:---:|
| `POWERON` | `POWERON` | Main track power ON | 2 |
| `POWEROFF` | `POWEROFF` | Main track power OFF | 2 |
| `SET_POWER` | `SET_POWER(track, onoff)` | Per-track power (MAIN/PROG) | 2 |
| `SET_TRACK` | `SET_TRACK(track, mode)` | Track mode: DCC/DC/PROG/BOOST | 3 |
| `JOIN` | `JOIN` | Join PROG to MAIN | 3 |
| `UNJOIN` | `UNJOIN` | Unjoin PROG from MAIN | 3 |

---

### 1.15 Misc / Other

| Command | Syntax | Description | MVP Priority |
|---------|--------|-------------|:---:|
| `STEALTH` | `STEALTH(code...)` | Embed raw C++ code | 1 |
| `STEALTH_GLOBAL` | `STEALTH_GLOBAL(code...)` | Embed at global scope | 1 |
| `BUILD_INFO` | `BUILD_INFO` | Compile-time build info | 2 |
| `FORGET` | `FORGET` | Forget current loco | 2 |

---

## 2. EXRAIL Output Structure

The Rail compiler produces a single `myAutomation.h` file. The structure follows this template:

```cpp
#include "EXRAIL.h"

// ===== 1. Device Declarations (from layout / startup) =====
// Pin aliases
ALIAS(SIGNAL_RED, 22)
ALIAS(SIGNAL_AMBER, 23)
ALIAS(SIGNAL_GREEN, 24)
ALIAS(GATE_SERVO, 9)
ALIAS(SENSOR_A, A0)
ALIAS(SENSOR_B, A1)

// ===== 2. Global lock token =====
ALIAS(LOCK_TOKEN, 255)

// ===== 3. Actor virtual resources =====
// Each actor instance gets:
//   - State bitmap vpin
//   - State value aliases (1 << N for each state)
//   - Optional timer vpin
ALIAS(CROSSING_STATE, 200)
ALIAS(CROSSING_IDLE, 1)       // 1 << 0
ALIAS(CROSSING_WARNING, 2)    // 1 << 1
ALIAS(CROSSING_CROSSING, 4)   // 1 << 2

// ===== 4. Device declaration commands =====
SIGNAL(SIGNAL_RED, SIGNAL_AMBER, SIGNAL_GREEN)
CONFIGURE_SERVO(GATE_SERVO, 0, 90, MEDIUM)

// ===== 5. Init sequence (AUTOSTART) =====
// One per actor instance, runs once at boot
SEQUENCE(crossing_init)
  AUTOSTART
  SETLOCO(9999)
  BITMAP_SET(CROSSING_STATE, CROSSING_IDLE)
DONE

// ===== 6. Event handlers =====
// One ON* handler per unique event source per actor
ONSENSOR(SENSOR_A)
  RESERVE(LOCK_TOKEN)
  IFBITMAP_ALL(CROSSING_STATE, CROSSING_IDLE)
    BITMAP_SET(CROSSING_STATE, CROSSING_WARNING)
    RED(SIGNAL_RED)
    SERVO(GATE_SERVO, 90, MEDIUM)
    FON(9999, 1)
  ENDIF
  FREE(LOCK_TOKEN)

ONSENSOR(SENSOR_B)
  RESERVE(LOCK_TOKEN)
  IFBITMAP_ALL(CROSSING_STATE, CROSSING_WARNING)
    BITMAP_SET(CROSSING_STATE, CROSSING_IDLE)
    SERVO(GATE_SERVO, 0, MEDIUM)
    GREEN(SIGNAL_GREEN)
  ENDIF
  FREE(LOCK_TOKEN)

// ===== 7. Automation blocks (from layout automation sections) =====
AUTOMATION(myAuto, "My Automation")
  SETLOCO(9999)
  // automation instructions...
DONE
```

**Structure rules**:
1. **Preamble**: `#include "EXRAIL.h"` + device declarations
2. **Body**: For each actor instantiation, emit ON* handlers + init SEQUENCE (with AUTOSTART)
3. **Automations**: Emit AUTOMATION(id, "desc") blocks for automation sections
4. Pin declarations (`pin name = N`) → `ALIAS(NAME, N)` (uppercased)
5. Device instantiations → declaration commands placed before event handlers
6. Event handlers are edge-triggered: one `ON*` per unique event source, serialized via `RESERVE`/`FREE`

Source: `semantics.md` — Section 17: EXRAIL Output Structure

---

## 3. Intrinsic Name Mapping

This table documents every Rail method name and the target EXRAIL command emitted by the codegen.

### 3.1 Pin

| Rail Method | Target EXRAIL | Parameters |
|-------------|---------------|------------|
| `pin.on()` | `SET(vpin)` | vpin = pin number or alias |
| `pin.off()` | `RESET(vpin)` | vpin = pin number or alias |
| `pin.write(value)` | `WRITE(vpin, value)` | value = 0-255 (PWM) |
| `pin.pwm(value)` | `PWM(vpin, value)` | value = 0-255 |

### 3.2 Sensor

| Rail Method | Target EXRAIL | Parameters |
|-------------|---------------|------------|
| `sensor.active` (property) | `IF(vpin)` / `IFNOT(vpin)` | Used in condition context |
| `sensor.wait_until_active()` | `AT(vpin)` | Blocking |
| `sensor.wait_until_inactive()` | `SENSOROFF(vpin)` | Blocking |
| `sensor.latch_on()` | `LATCH(vpin)` | Software lock ON |
| `sensor.latch_off()` | `UNLATCH(vpin)` | Software unlock |

### 3.3 Turnout

| Rail Method | Target EXRAIL | Parameters |
|-------------|---------------|------------|
| `turnout.throw()` | `THROW(id)` | id = turnout ID |
| `turnout.close()` | `CLOSE(id)` | id = turnout ID |
| `turnout.toggle()` | `TOGGLE_TURNOUT(id)` | id = turnout ID |
| `turnout.thrown` (property) | `IFTHROWN(id)` | Used in condition context |
| `turnout.closed` (property) | `IFCLOSED(id)` | Used in condition context |

### 3.4 Signal

| Rail Method | Target EXRAIL | Parameters |
|-------------|---------------|------------|
| `signal.red()` | `RED(signal_id)` | id = red pin (pin signal) or declared id |
| `signal.amber()` | `AMBER(signal_id)` | id = red pin (pin signal) or declared id |
| `signal.green()` | `GREEN(signal_id)` | id = red pin (pin signal) or declared id |
| `signal.aspect(n)` | `ASPECT(addr, n)` | DCC signals only |

### 3.5 Servo

| Rail Method | Target EXRAIL | Parameters |
|-------------|---------------|------------|
| `servo.set(position)` | `SERVO(vpin, position [,profile])` | position in degrees |
| `servo.move(position, duration)` | `SERVO2(vpin, position, duration)` | Timed move |

### 3.6 Loco (within actor with `for loco`)

| Rail Method | Target EXRAIL | Parameters |
|-------------|---------------|------------|
| `loco.forward(speed)` | `FWD(speed)` | speed 0-127 |
| `loco.reverse(speed)` | `REV(speed)` | speed 0-127 |
| `loco.speed(n)` | `SPEED(n)` | speed 0-127 (respects current direction) |
| `loco.stop()` | `STOP` | — |
| `loco.estop()` | `ESTOP` | — |
| `loco.function_on(n)` | `FON(n)` | n = function number |
| `loco.function_off(n)` | `FOFF(n)` | n = function number |
| `loco.function_toggle(n)` | `FTOGGLE(n)` | n = function number |

### 3.7 Bitmap / Flag

| Rail Method | Target EXRAIL | Parameters |
|-------------|---------------|------------|
| `flag.set()` | `SET(vpin)` | Inter-actor communication |
| `flag.reset()` | `RESET(vpin)` | Inter-actor communication |
| `flag.active` (property) | `IF(vpin)` | Used in condition context |
| `bitmap.set(value)` | `BITMAP_SET(vpin, value)` | value = bitmap integer |
| `bitmap.clear()` | `BITMAP_CLR(vpin)` | — |
| `bitmap.increment()` | `BITMAP_INC(vpin)` | Add 1 |
| `bitmap.decrement()` | `BITMAP_DEC(vpin)` | Subtract 1 |

### 3.8 Free Functions / Intrinsics

| Rail Intrinsic | Target EXRAIL | Parameters |
|----------------|---------------|------------|
| `delay(ms)` | `DELAY(ms)` | ms = milliseconds (non-blocking) |
| `delay_random(min, max)` | `DELAYRANDOM(min, max)` | min/max in ms |
| `print(msg)` | `PRINT("msg")` | String literal |
| `println(msg)` | `PRINTLN("msg")` | String literal with newline |
| `power.on()` | `POWERON` | — |
| `power.off()` | `POWEROFF` | — |

### 3.9 State Machine Encoding

The actor state machine compiles using bitmap operations:

| Concept | Target EXRAIL | Description |
|---------|---------------|-------------|
| Enter state N | `BITMAP_SET(state_vpin, 1 << N)` | Set bit N in state bitmap |
| Test state N | `IFBITMAP_ALL(state_vpin, 1 << N)` | Test if in state N |
| Lock critical section | `RESERVE(LOCK_TOKEN)` | Prevent concurrent access |
| Unlock critical section | `FREE(LOCK_TOKEN)` | Release lock |
| State timeout | `ATTIMEOUT(vpin, ms)` + `IFTIMEOUT` | Deferred from MVP |

### 3.10 Device Constructor → Declaration Mapping

| Rail Constructor | EXRAIL Declaration |
|------------------|-------------------|
| `Pin(pin)` | *(inline — no codegen)* |
| `Sensor(pin)` | *(inline — no codegen)* |
| `PinTurnout(id, pin, desc)` | `PIN_TURNOUT(id, pin, desc)` |
| `DccTurnout(id, addr, subaddr, desc)` | `TURNOUT(id, addr, subaddr, desc)` |
| `ServoTurnout(id, pin, thrown, closed, profile, desc)` | `SERVO_TURNOUT(id, pin, thrown, closed, profile, desc)` |
| `Signal(r, a, g)` | `SIGNAL(r, a, g)` |
| `Servo(pin, p1, p2, profile)` | `CONFIGURE_SERVO(pin, p1, p2, profile)` |
| `DccSignal(id, addr, subaddr)` | `DCC_SIGNAL(id, addr, subaddr)` (deferred) |
| `ServoSignal(pin, r, a, g)` | `SERVO_SIGNAL(pin, r, a, g)` (deferred) |
| `BitmapFlag()` | *(allocates a software-only vpin, no declaration cmd)* |

---

## Command Property Quick Reference

| Property | Meaning |
|----------|---------|
| **decl** | Declaration — defines a named object/device |
| **entry** | Entry point block (AUTOMATION/ROUTE/SEQUENCE) |
| **insn** | Instruction — executes an action |
| **cond** | Conditional test (used in IF/DONE contexts) |
| **block** | Blocks sequence execution until condition met |
| **noblock** | Non-blocking (returns immediately) |
| **jump** | Transfers control to another sequence |
| **cb** | Callback registration (ON* handler) |
| **cfg** | Configuration/setup |
| **diag** | Diagnostic/debug |

---

## Sources

- **Obsidian vault**: `exrail.md` — "EXRAIL Command Language Reference — Complete Categorized List" (hybrid search matched 28 chunks)
- **Obsidian vault**: `semantics.md` — Sections 4 (Primitive Device Types), 6 (Actor State Machine), 17 (EXRAIL Output Structure), 14 (Inter-Actor Communication)
- **Official DCC-EX**: https://dcc-ex.com/exrail/exrail-command-reference.html — EXRAIL Command Reference
- **Official DCC-EX**: https://dcc-ex.com/exrail/ — EXRAIL Automation & Animation overview
