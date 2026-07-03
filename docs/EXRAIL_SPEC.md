# EXRAIL Language Specification

**Extended Railroad Automation Instruction Language**

Target Platform: DCC-EX EX-CommandStation (Arduino Mega, ESP32, STM32 Nucleo)
Language Revision: EXRAIL2 (as implemented in CommandStation-EX master branch, June 2026)

---

## 1. Overview

EXRAIL (EXtended Railroad Automation Instruction Language) is a domain-specific scripting language for model railroad automation, embedded within the DCC-EX CommandStation-EX firmware. It allows users to define sequential command sequences that control locomotives, turnouts/points, signals, sensors, turntables, and other layout accessories programmatically.

EXRAIL scripts are written in a file called `myAutomation.h`, which is compiled into the CommandStation firmware at build time. The script is transpiled into a bytecode array (`RMFT2::RouteCode[]`) at compile time via C++ macro expansion, then executed by a lightweight cooperative-multitasking virtual machine on the CommandStation.

### Key Characteristics

- **Embedded DSL**: EXRAIL is not a standalone language; it is a set of C++ macros processed during Arduino compilation
- **Single-file input**: All automation code lives in `myAutomation.h`
- **Compile-time preprocessing**: The file is included multiple times via different macro definitions to extract opcodes, descriptions, roster entries, signal definitions, etc.
- **Bytecode VM**: The compiled output is a byte array of (opcode, operand) triples executed by the `RMFT2` class
- **Cooperative multitasking**: Multiple sequences can run as independent "tasks" in a round-robin loop
- **Event-driven**: Sequences can be triggered by sensor changes, turnout changes, DCC accessory commands, timers, and other events

### Sources

This specification is derived from:
1. **DCC-EX Official Documentation**: `dcc-ex.com/exrail/exrail-command-reference.html`
2. **DCC-EX Dynamically-Built Command List**: `dcc-ex.com/mkdocs-test/products/ex-commandstation/exrail/command-list/`
3. **Source Code**: `CommandStation-EX/EXRAIL2.h`, `EXRAIL2.cpp`, `EXRAILMacros.h` (GitHub master branch)

---

## 2. Program Structure

### 2.1 File Format

EXRAIL scripts are C++ header files (`.h`) processed by the Arduino toolchain. The file `myAutomation.h` is included multiple times by `EXRAILMacros.h`, each pass using different macro definitions to extract different aspects of the program.

### 2.2 Sequence Types

There are three types of sequence containers, differentiated by how throttle software displays them:

| Directive | Description |
|-----------|-------------|
| `SEQUENCE(id)` | General-purpose sequence. Not visible to throttles as a route button. Can be CALLed, FOLLOWed, or STARTed programmatically. |
| `ROUTE(id, "description")` | A sequence visible as a "Route" button on throttle software. The description appears on the button. |
| `AUTOMATION(id, "description")` | A sequence visible as an "Automation" (handoff) button on throttle software. When activated, the throttle hands off a loco ID to EXRAIL. |

All three share the same ID namespace — `FOLLOW(n)` can refer to any of them.

### 2.3 Basic Structure

```exrail
// Simple sequence structure
SEQUENCE(1)
  // commands...
  DONE

// Route with description
ROUTE(10, "Main line route")
  // commands...
  DONE

// Automation with description
AUTOMATION(5, "Station stop")
  // commands...
  DONE
```

### 2.4 Termination Directives

Every sequence, conditional block, and event handler must be terminated appropriately:

| Directive | Purpose |
|-----------|---------|
| `DONE` | Terminates a sequence/route/automation or event handler. Stops the loco (if any) and ends the task. |
| `ENDTASK` | Synonym for `DONE`. |
| `ENDIF` | Terminates an `IF`/`IFNOT`/etc. conditional block. |
| `FOLLOW(id)` | Transfers control to another sequence (effectively a GOTO). Can be used instead of `DONE` for looping. |

### 2.5 Startup

`AUTOSTART` marks a point in the script where execution begins automatically when the CommandStation boots:

```exrail
AUTOSTART
  SETLOCO(9999)
  SPEED(0)
DONE
```

### 2.6 The `EXRAIL` and `ENDEXRAIL` Directives

These are obsolete and no longer needed. They do nothing.

### 2.7 Aliases

`ALIAS(name, value)` defines named numeric constants that can be used anywhere in the script:

```exrail
ALIAS(MAIN_SENSOR, 42)
ALIAS(STATION_STOP)
```

If no `value` is provided, a unique negative value is auto-assigned. Aliases use C++ `const int` declarations internally.

### 2.8 Embedded C++

Raw C++ code can be embedded via `STEALTH(code...)` (executed in task context) and `STEALTH_GLOBAL(code...)` (executed at global scope). This requires deep understanding of the CommandStation internals.

### 2.9 C++ Arithmetic in Parameters

Any numeric parameter can use C++ arithmetic expressions resolvable at compile time: `+`, `-`, `*`, `/`, `>>`, `<<`, `&`, `|`, `!`, `~`, and the ternary `?:` operator.

---

## 3. Commands Reference

The complete command set is defined by the EXRAIL macro expansions in `EXRAILMacros.h` (last pass, which generates `RMFT2::RouteCode[]`). The following table documents every command with its exact argument signature and semantics.

### 3.1 Loco Control

| Command | Signature | Description |
|---------|-----------|-------------|
| `SETLOCO` | `(loco)` | Sets the loco DCC address handled by the current task. |
| `FWD` | `(speed)` | Sets forward speed for current loco. Speed: 0=stop, 1=ESTOP, 2-127=normal range. |
| `REV` | `(speed)` | Sets reverse speed for current loco. Same speed convention. |
| `SPEED` | `(speed)` | Changes speed without changing direction. |
| `SPEEDUP` | `(speedstep)` | Increases speed by given amount (0-127). |
| `SLOWDOWN` | `(speedstep)` | Decreases speed by given amount (0-127). |
| `SPEED_REL` | `(percent)` | Sets speed as percentage of current speed (1-500). |
| `STOP` | — | Sets speed to 0. Equivalent to `SPEED(0)`. |
| `ESTOP` | — | Emergency stop on current loco. Sets speed to 1. |
| `ESTOPALL` | — | Emergency stop on ALL locos. |
| `ESTOP_PAUSE` | — | Emergency stop and prevent all movement until `ESTOP_RESUME`. |
| `ESTOP_RESUME` | — | Resumes loco speeds after `ESTOP_PAUSE`. |
| `MOMENTUM` | `(accel, decel...)` | Sets momentum in ms per DCC speed step. `decel` defaults to `accel` if omitted. |
| `FON` | `(func)` | Turns on function `func` for current loco. |
| `FOFF` | `(func)` | Turns off function `func` for current loco. |
| `FTOGGLE` | `(func)` | Toggles function `func` for current loco. |
| `INVERT_DIRECTION` | — | Marks current task so FWD and REV are inverted. |
| `SAVE_SPEED` | — | Saves current loco speed for later restore. |
| `RESTORE_SPEED` | — | Restores previously saved speed. |
| `FORGET` | — | Removes current loco from the task and the DCC reminders table. |
| `BUILD_CONSIST` | `(loco_id)` | Adds a loco to follow the current loco in a consist. Negative `loco_id` indicates facing backwards. |
| `BREAK_CONSIST` | — | Breaks any consist involving the current loco. |
| `READ_LOCO` | — | Reads loco ID from the programming track and sets current task loco. |
| `POM` | `(cv, value)` | Writes a CV value to the current loco using Program-on-Main. |
| `POWERON` | — | Powers ON all tracks. |
| `POWEROFF` | — | Powers OFF all tracks. |

### 3.2 Remote Loco Control (explicit cab address)

| Command | Signature | Description |
|---------|-----------|-------------|
| `XFWD` | `(cab, speed)` | Sends forward speed command to a specific loco. |
| `XREV` | `(cab, speed)` | Sends reverse speed command to a specific loco. |
| `XFON` | `(cab, func)` | Turns on function for a specific loco. |
| `XFOFF` | `(cab, func)` | Turns off function for a specific loco. |
| `XFTOGGLE` | `(cab, func)` | Toggles function for a specific loco. |
| `XPOM` | `(cab, cv, value)` | Writes CV to a specific loco. |
| `XSAVE_SPEED` | `(cab)` | Saves speed for a specific loco. |
| `XRESTORE_SPEED` | `(cab)` | Restores speed for a specific loco. |

### 3.3 Sequence Control / Flow

| Command | Signature | Description |
|---------|-----------|-------------|
| `START` | `(sequence_id)` | Starts a new independent task at the given sequence. |
| `START_SHARED` | `(sequence_id)` | Starts a new task sharing the current loco. |
| `START_SEND` | `(sequence_id)` | Starts a new task with the current loco and removes loco from current task. |
| `SENDLOCO` | `(cab, sequence_id)` | Starts a new task driving a specific loco through the given sequence. |
| `CALL` | `(sequence_id)` | Transfers control to another sequence. The called sequence should end with `RETURN`. |
| `RETURN` | — | Returns to the calling sequence after a `CALL`. |
| `FOLLOW` | `(sequence_id)` | Transfers control to another sequence (like GOTO). Does not return. |
| `KILLALL` | — | Terminates all running EXRAIL tasks. |
| `PAUSE` | — | Emergency-stops ALL locos and pauses all other tasks. Only the current task continues. |
| `RESUME` | — | Resumes all paused tasks. |
| `RANDOM_CALL` | `(id1, id2, ...)` | CALLs a randomly chosen sequence from the list. |
| `RANDOM_FOLLOW` | `(id1, id2, ...)` | FOLLOWs a randomly chosen sequence from the list. |

### 3.4 Timing and Delays

| Command | Signature | Description |
|---------|-----------|-------------|
| `DELAY` | `(delay_ms)` | Waits for given milliseconds (non-blocking — task yields). |
| `DELAYMINS` | `(delay_minutes)` | Waits for given minutes. |
| `DELAYRANDOM` | `(min_delay, max_delay)` | Waits for a random period between min and max ms. |
| `BLINK` | `(vpin, onDuty, offDuty)` | Starts a blinking process on a pin (typically LED). `onDuty`/`offDuty` in ms. Stop blink with `SET` or `RESET`. |

### 3.5 Turnout/Point Control

| Command | Signature | Description |
|---------|-----------|-------------|
| `THROW` | `(turnout_id)` | Throws (switches) a turnout. |
| `CLOSE` | `(turnout_id)` | Closes a turnout. |
| `TOGGLE_TURNOUT` | `(turnout_id)` | Toggles a turnout's state. |

### 3.6 Turnout/Point Definitions

| Command | Signature | Description |
|---------|-----------|-------------|
| `TURNOUT` | `(id, addr, subaddr, description...)` | Defines a DCC accessory turnout. `description` can be quoted text or `HIDDEN`. |
| `TURNOUTL` | `(id, addr, description...)` | Defines a DCC accessory turnout with linear address. |
| `PIN_TURNOUT` | `(id, vpin, description...)` | Defines a turnout operated by a single digital output pin. |
| `SERVO_TURNOUT` | `(id, vpin, activeAngle, inactiveAngle, profile, description...)` | Defines a servo-driven turnout. Profile: `Instant`, `Fast`, `Medium`, `Slow`, `Bounce`. |
| `VIRTUAL_TURNOUT` | `(id, description...)` | Defines a virtual turnout with no hardware (use ONTHROW/ONCLOSE to handle). |
| `CONFIGURE_SERVO` | `(vpin, pos1, pos2, profile)` | Sets up servo movement parameters for non-turnout use. |

### 3.7 Signal Definitions and Control

| Command | Signature | Description |
|---------|-----------|-------------|
| `SIGNAL` | `(redpin, amberpin, greenpin)` | Defines a signal with LOW=ON LEDs. `redpin` also acts as signal ID. |
| `SIGNALH` | `(redpin, amberpin, greenpin)` | Defines a signal with HIGH=ON LEDs. |
| `SERVO_SIGNAL` | `(vpin, redpos, amberpos, greenpos)` | Defines a servo-based 3-aspect signal. |
| `DCC_SIGNAL` | `(id, addr, subaddr)` | Defines a DCC accessory signal. |
| `DCCX_SIGNAL` | `(id, redAspect, amberAspect, greenAspect)` | Defines an advanced DCC signal with aspect values. |
| `NEOPIXEL_SIGNAL` | `(id, redRGB, amberRGB, greenRGB)` | Defines a signal using a NeoPixel. Use `NEORGB(r,g,b)` for color values. |
| `VIRTUAL_SIGNAL` | `(id)` | Defines a virtual signal with no hardware. |
| `RED` | `(signal_id)` | Sets signal to RED. |
| `AMBER` | `(signal_id)` | Sets signal to AMBER. |
| `GREEN` | `(signal_id)` | Sets signal to GREEN. |
| `ASPECT` | `(address, value)` | Sends a DCC aspect value to an accessory address. |

### 3.8 Sensor/Input Handling

| Command | Signature | Description |
|---------|-----------|-------------|
| `AT` | `(vpin)` | Blocks until a sensor becomes active. Negative VPIN inverts logic. |
| `AFTER` | `(vpin, timer...)` | Blocks until sensor activates then deactivates for given time (default 500ms). |
| `ATTIMEOUT` | `(vpin, timeout_ms)` | Blocks until sensor activates or timeout. Use `IFTIMEOUT` to check which. |
| `ATGTE` | `(vpin, value)` | Blocks until analog sensor >= value. |
| `ATLT` | `(vpin, value)` | Blocks until analog sensor < value. |
| `WAITFOR` | `(pin)` | Waits for completion of servo movement. |
| `WAIT_WHILE_RED` | `(signal_id)` | Keeps loco at speed 0 while signal is RED. |
| `LATCH` | `(vpin)` | Latches a sensor ON (makes `AT`/`IF` see it as HIGH). VPIN limited to 0-255. |
| `UNLATCH` | `(vpin)` | Removes a latch. |
| `JMRI_SENSOR` | `(vpin, count...)` | Defines JMRI sensor feedback entries with INPUT_PULLUP. |
| `JMRI_SENSOR_NOPULLUP` | `(vpin, count...)` | Defines JMRI sensor feedback entries without pullup. |

### 3.9 Output Control

| Command | Signature | Description |
|---------|-----------|-------------|
| `SET` | `(vpin, count...)` | Sets digital output pin HIGH. Optional `count` for consecutive pins (default 1). |
| `RESET` | `(vpin, count...)` | Sets digital output pin LOW. |
| `FADE` | `(vpin, value, ms)` | Changes analog value (servo/PCA9685) over time. |
| `SERVO` | `(vpin, position, profile)` | Moves a servo to position with movement profile. |
| `SERVO2` | `(vpin, position, duration)` | Moves a servo to position over a given duration (ms). |
| `ANOUT` | `(vpin, value, param1, param2)` | Writes to the HAL analog output interface of a device driver. |
| `NEOPIXEL` | `(vpin, r, g, b, count...)` | Sets NeoPixel(s) to RGB color. `count` defaults to 1. |

### 3.10 DCC Accessory Control

| Command | Signature | Description |
|---------|-----------|-------------|
| `ACTIVATE` | `(addr, subaddr)` | Sends DCC accessory activate packet (gate on then off). |
| `ACTIVATEL` | `(linearaddr)` | Sends DCC accessory activate for linear address. |
| `DEACTIVATE` | `(addr, subaddr)` | Sends DCC accessory deactivate packet. |
| `DEACTIVATEL` | `(addr)` | Sends DCC accessory deactivate for linear address. |

### 3.11 Track Management

| Command | Signature | Description |
|---------|-----------|-------------|
| `SET_TRACK` | `(track, mode)` | Sets output track type. Track: `A`-`H`. Mode: `NONE`, `MAIN`, `PROG`, `DC`, `EXT`, `BOOST`, `BOOST_INV`, `BOOST_AUTO`, `MAIN_INV`, `MAIN_AUTO`, `DC_INV`, `DCX`. |
| `SET_POWER` | `(track, onoff)` | Sets track power. `onoff`: `ON` or `OFF`. |
| `JOIN` | — | Switches PROG track to receive MAIN DCC packets (drive on prog track). |
| `UNJOIN` | — | Disconnects PROG track from MAIN. |
| `SETFREQ` | `(freq)` | Sets DC track PWM frequency (0-3). |

### 3.12 Virtual Block Control

| Command | Signature | Description |
|---------|-----------|-------------|
| `RESERVE` | `(token_id)` | Reserves a virtual block. If unavailable, current loco is stopped until available. Token ID: 0-255. |
| `FREE` | `(token_id)` | Frees a reserved block. |
| `FREEALL` | — | Frees all reserved blocks. |
| `STASH` | `(stash_id)` | Saves current loco ID in a stash slot. |
| `PICKUP_STASH` | `(stash_id)` | Loads a stashed loco ID into the current task. |
| `CLEAR_STASH` | `(stash_id)` | Clears a stash slot. |
| `CLEAR_ALL_STASH` | — | Clears all stash slots. |
| `CLEAR_ANY_STASH` | — | Clears any stash entry matching the current loco. |

### 3.13 Communication and Display

| Command | Signature | Description |
|---------|-----------|-------------|
| `PRINT` | `(msg)` | Prints diagnostic message to USB serial. |
| `SERIAL` | `(msg)` | Writes to `Serial` output. |
| `SERIAL1`-`SERIAL6` | `(msg)` | Writes to specific serial port outputs. |
| `MESSAGE` | `(msg)` | Sends human-readable message to all throttles. |
| `BROADCAST` | `(msg)` | Sends raw DCC-EX protocol message to all throttles. |
| `WITHROTTLE` | `(msg)` | Broadcasts a string in WiThrottle protocol format. |
| `LCD` | `(row, msg)` | Writes message to default LCD/OLED display row. |
| `SCREEN` | `(display, row, msg)` | Sends message to external display handler. |
| `LCN` | `(msg)` | Reserved for LCN communication. |
| `PARSE` | `(msg)` | Executes a `<>` command as if entered from serial. |

### 3.14 Route State Management

| Command | Signature | Description |
|---------|-----------|-------------|
| `ROUTE_ACTIVE` | `(sequence_id)` | Tells throttle to show the route button as active. |
| `ROUTE_INACTIVE` | `(sequence_id)` | Tells throttle to show the route button as inactive. |
| `ROUTE_HIDDEN` | `(sequence_id)` | Tells throttle to hide the route button. |
| `ROUTE_DISABLED` | `(sequence_id)` | Tells throttle to show the route button as disabled. |
| `ROUTE_CAPTION` | `(sequence_id, caption)` | Changes the route button caption. |

### 3.15 Turntable Control

| Command | Signature | Description |
|---------|-----------|-------------|
| `DCC_TURNTABLE` | `(id, home, description...)` | Defines a DCC turntable. `home` is the home angle (0-3600). |
| `EXTT_TURNTABLE` | `(id, vpin, home, description...)` | Defines an EX-Turntable device. Requires separate `HAL()` statement for the device driver. |
| `TT_ADDPOSITION` | `(id, position_id, value, angle, description...)` | Adds a turntable track position. |
| `ROTATE` | `(id, position, activity)` | Rotates an EX-Turntable to position. Activity: `Turn`, `Turn_PInvert`, `Home`, `Calibrate`, `LED_On`, `LED_Slow`, `LED_Fast`, `LED_Off`, `Acc_On`, `Acc_Off`. |
| `ROTATE_DCC` | `(id, position_id)` | Rotates a DCC turntable to a position. |
| `MOVETT` | `(id, steps, activity)` | Moves turntable to specific step position. |
| `WAITFORTT` | `(turntable_id)` | Waits for turntable movement to complete. |

### 3.16 LCC (Layout Command Control)

| Command | Signature | Description |
|---------|-----------|-------------|
| `LCC` | `(eventid)` | Issues an event to the LCC bus. |
| `LCCX` | `(senderid, eventid)` | Issues an LCC event impersonating another sender. |
| `ACON` | `(eventid)` | Sends MERG CBUS ACON to adapter. |
| `ACOF` | `(eventid)` | Sends MERG CBUS ACOF to adapter. |

### 3.17 Roster

| Command | Signature | Description |
|---------|-----------|-------------|
| `ROSTER` | `(cab, name, funcmap...)` | Defines a loco roster entry visible to throttles. Function names separated by `/`, momentary functions prefixed with `*`. |

### 3.18 HAL and Device Configuration

| Command | Signature | Description |
|---------|-----------|-------------|
| `HAL` | `(haltype, params...)` | Defines VPIN mapping for hardware drivers. |
| `HAL_IGNORE_DEFAULTS` | — | Tells the system to ignore default HAL device mappings. |

### 3.19 Bitmap Operations (pseudo-analog values)

| Command | Signature | Description |
|---------|-----------|-------------|
| `BITMAP_AND` | `(vpin, mask)` | Bitwise AND on vpin analog value. |
| `BITMAP_OR` | `(vpin, mask)` | Bitwise OR on vpin analog value. |
| `BITMAP_XOR` | `(vpin, mask)` | Bitwise XOR on vpin analog value. |
| `BITMAP_INC` | `(vpin)` | Increments vpin analog value by 1. |
| `BITMAP_DEC` | `(vpin)` | Decrements vpin analog value by 1 (to zero minimum). |
| `BITMAP_SET` | `(vpin, value)` | Sets the vpin analog value directly. |

### 3.20 DFPlayer Sound Module Control

| Command | Signature | Description |
|---------|-----------|-------------|
| `PLAY_TRACK` | `(vpin, track, volume...)` | Plays a track. Volume: 0-30. |
| `PLAY_REPEAT` | `(vpin, track, volume...)` | Plays a track on repeat. |
| `PLAY_FOLDER` | `(vpin, folder)` | Sets DFPlayer folder. |
| `PLAY_EQ` | `(vpin, eqname)` | Sets EQ (NORMAL, POP, ROCK, JAZZ, CLASSIC, BASS). |
| `PLAY_VOLUME` | `(vpin, volume)` | Sets volume (0-30). |
| `PLAY_STOP` | `(vpin)` | Stops playback. |
| `PLAY_PAUSE` | `(vpin)` | Pauses playback. |
| `PLAY_RESUME` | `(vpin)` | Resumes playback. |
| `PLAY_RESET` | `(vpin)` | Resets DFPlayer. |

### 3.21 Developer Testing

| Command | Signature | Description |
|---------|-----------|-------------|
| `ZTEST` | `(command, testcode...)` | Developer unit testing. Do not use in user scripts. |
| `ZTEST2` | `(command, reply)` | Developer unit testing. |
| `ZTEST3` | `(command, reply, testcode...)` | Developer unit testing. |

### 3.22 Other

| Command | Signature | Description |
|---------|-----------|-------------|
| `DRIVE` | `(analogpin)` | Reserved for future use. Do not use. |
| `AFTEROVERLOAD` | `(track_id)` | Waits for an overload condition to clear. Track: A-H. |

---

## 4. Control Flow

### 4.1 Conditional Branching

```
IF(vpin)
  // commands when sensor is active
ENDIF

IF(vpin)
  // commands when sensor is active
ELSE
  // commands when sensor is inactive
ENDIF

IFNOT(vpin)
  // commands when sensor is NOT active
ENDIF
```

### 4.2 Comparison Conditionals

| Command | Description |
|---------|-------------|
| `IFGTE(vpin, value)` | If analog sensor >= value |
| `IFLT(vpin, value)` | If analog sensor < value |
| `IFRE(vpin, value)` | If rotary encoder != value |
| `IFRANDOM(percent)` | Randomly satisfied at given percent probability |
| `IFTIMEOUT` | Checks if timeout occurred after `ATTIMEOUT` |
| `IFCLOSED(turnout_id)` | If turnout is closed |
| `IFTHROWN(turnout_id)` | If turnout is thrown |
| `IFRED(signal_id)` | If signal is RED |
| `IFAMBER(signal_id)` | If signal is AMBER |
| `IFGREEN(signal_id)` | If signal is GREEN |
| `IFRESERVE(token_id)` | Attempts to reserve token; if successful, token remains reserved |
| `IFLOCO(loco_id_list...)` | If current task loco matches any ID in the list |
| `IFSTASH(stash_id)` | If stash entry has non-zero value |
| `IFSTASHED_HERE(stash_id)` | If stash entry contains current loco |
| `IFTTPOSITION(turntable_id, position)` | If turntable at given position |
| `IFROUTE_ACTIVE(sequence_id)` | If route is in active state |
| `IFROUTE_INACTIVE(sequence_id)` | If route is in inactive state |
| `IFROUTE_HIDDEN(sequence_id)` | If route is hidden |
| `IFROUTE_DISABLED(sequence_id)` | If route is disabled |
| `IF_ALL(vpinList...)` | True only if ALL listed sensors are active |
| `IF_ANY(vpinList...)` | True if ANY listed sensor is active |
| `IFBITMAP_ALL(vpin, mask)` | If (value & mask) == mask |
| `IFBITMAP_ANY(vpin, mask)` | If (value & mask) != 0 |

### 4.3 Blocking vs Non-blocking

| Behavior | Commands | Description |
|----------|----------|-------------|
| **Blocking** | `AT`, `AFTER`, `ATGTE`, `ATLT`, `ATTIMEOUT`, `WAITFOR`, `WAITFORTT`, `WAIT_WHILE_RED`, `RESERVE`, `DELAY`, `DELAYMINS`, `DELAYRANDOM` | Task pauses until condition is met. Other tasks continue running. |
| **Non-blocking** | `IF*`, `IFTIMEOUT` | Test condition and either execute the block or skip to ELSE/ENDIF immediately. |

### 4.4 Sequence Looping

Use `FOLLOW(self_id)` at the end of a sequence instead of `DONE` to create a continuous loop:

```exrail
SEQUENCE(10)
  AT(46)
    // do something
  FOLLOW(10)   // loop forever
```

### 4.5 Event Handlers

Event handlers start tasks when specific events occur. They must end with `DONE`:

```exrail
ONCLOSE(turnout_id)
  // commands when turnout is closed
DONE

ONTHROW(turnout_id)
  // commands when turnout is thrown
DONE
```

Full list of event directives:

| Event Handler | Trigger |
|---------------|---------|
| `ONCLOSE(id)` | Turnout closed |
| `ONTHROW(id)` | Turnout thrown |
| `ONACTIVATE(addr, subaddr)` | DCC accessory activate packet (short address) |
| `ONACTIVATEL(linear)` | DCC accessory activate (linear address) |
| `ONDEACTIVATE(addr, subaddr)` | DCC accessory deactivate |
| `ONDEACTIVATEL(linear)` | DCC accessory deactivate (linear) |
| `ONRED(signal_id)` | Signal set to RED |
| `ONAMBER(signal_id)` | Signal set to AMBER |
| `ONGREEN(signal_id)` | Signal set to GREEN |
| `ONCHANGE(vpin)` | Rotary encoder change |
| `ONSENSOR(vpin)` | Sensor state change (debounced) |
| `ONBUTTON(vpin)` | Sensor HIGH-to-LOW transition |
| `ONBITMAP(vpin)` | Bitmap sensor change |
| `ONBLOCKENTER(block_id)` | Loco enters Railcom block |
| `ONBLOCKEXIT(block_id)` | Loco exits Railcom block |
| `ONTIME(minute_in_day)` | FastClock matches time (0-1439 minutes) |
| `ONCLOCKTIME(hours, mins)` | FastClock matches specific time |
| `ONCLOCKMINS(mins)` | Hourly when fastClock minutes match |
| `ONOVERLOAD(track_id)` | Track goes into overload |
| `ONROTATE(turntable_id)` | Turntable rotated |
| `ONLCC(sender, event)` | LCC event received from sender |
| `ONACON(eventid)` | MERG CBUS ACON received |
| `ONACOF(eventid)` | MERG CBUS ACOF received |
| `ONRAILSYNCON` | Booster input gets valid DCC signal |
| `ONRAILSYNCOFF` | Booster input loses valid DCC signal |

---

## 5. Data Types

EXRAIL uses a limited set of data types:

### 5.1 VPIN (Virtual Pin)

A `VPIN` is a 16-bit unsigned integer representing a hardware pin (physical or virtual). VPINs 0-53 typically map to Arduino Mega GPIO pins. Higher numbers are used for I2C expanders, servo drivers, and other HAL-managed devices.

- VPINs can be negative in sensor commands to invert logic
- LATCH/UNLATCH and flags are limited to VPINs 0-255

### 5.2 IDs

Four independent ID namespaces exist:
1. **Sequence IDs** (SEQUENCE, ROUTE, AUTOMATION) — share the same namespace
2. **Turnout/Point IDs** — defined via TURNOUT, PIN_TURNOUT, etc.
3. **VPINs** — physical and virtual pin numbers
4. **Virtual block IDs** — used by RESERVE/FREE (0-255)

IDs across these namespaces do not conflict with each other.

### 5.3 Integers

- DCC speeds: 0-127 (0=stop, 1=emergency stop, 2-127=normal)
- Angles: 0-3600 (tenths of degrees for turntables)
- All numeric parameters are 16-bit integers
- **No leading zeros**: `ALIAS(X, 010)` is treated as octal (value 8), not decimal 10

### 5.4 Boolean Conditions

- Sensor VPIN: 0 = inactive, non-zero = active
- Turnout: closed or thrown
- Signal: RED, AMBER, or GREEN
- IF/IFNOT check sensor state (LATCH can override)

### 5.5 Strings

Descriptions and messages are quoted strings (`"text"`). The characters `<`, `>`, `"` must not appear in descriptions as they conflict with the DCC-EX protocol.

---

## 6. Comments

EXRAIL uses C++ line comments:

```exrail
// This is a comment
SEQUENCE(10)
  FWD(30)  // inline comment
  DELAY(5000)
  STOP
DONE
```

Multi-line comments (`/* ... */`) also work as the file is processed by the C++ preprocessor.

---

## 7. Execution Model

### 7.1 Compilation Pipeline

1. `myAutomation.h` is included multiple times by `EXRAILMacros.h`
2. Each pass extracts different information using different macro definitions
3. Passes:
   - **Pass 1**: Aliases defined as `const int` C++ variables
   - **Pass 1g**: `STEALTH_GLOBAL` code implanted at global scope
   - **Pass 1h**: HAL device setup function (`exrailHalSetup1`)
   - **Pass 1s**: Servo configuration (`exrailHalSetup2`), sensor group setup
   - **Pass 1c**: Compile-time feature detection (signals, LCC, roster, etc.)
   - **Pass 2/2a**: Route and automation ID extraction
   - **Pass 3**: Route/automation description text extraction
   - **Pass 4+**: Text output functions (PRINT, LCD, BROADCAST, etc.)
   - **Pass 5**: Turnout descriptions
   - **Pass 6-7**: Roster IDs, names, and function maps
   - **Pass 8**: Signal definitions table
   - **Last Pass**: Main bytecode table (`RMFT2::RouteCode[]`)

### 7.2 Bytecode Format

Each instruction is 3 bytes:
- Byte 0: Opcode (1 byte)
- Bytes 1-2: Operand (little-endian 16-bit)

For instructions requiring more parameters, `OPCODE_PAD` (padding) opcodes follow with additional operands. The `OPCODE_PAD` value is never a valid opcode, enabling forward-scanning for event lookups.

### 7.3 Task Execution

- Multiple tasks run cooperatively in a round-robin ring
- `RMFT2::loop()` is called from the main Arduino `loop()`
- Each task gets one opcode execution per cycle
- Tasks that wait (DELAY, AT, etc.) yield by setting a `delayTime` and returning
- The task is only re-entered when `delayTime` has elapsed

### 7.4 Startup Sequence

1. `RMFT2::begin()` is called during CommandStation initialization
2. Lookup tables are built for sequences, events, signals
3. Turnout objects, sensors, and turntables are created
4. All signals are set to RED
5. Any task marked with `AUTOSTART` is launched

### 7.5 Event Handling

- Event handlers (`ONCLOSE`, `ONTHROW`, `ONSENSOR`, etc.) create new tasks when triggered
- A recursion guard prevents the same handler from running twice for the same event
- Events include a loco parameter where applicable (e.g., block events)

### 7.6 PAUSE/RESUME

- `PAUSE` stops all locos and sets a `pausingTask` pointer
- Only the `pausingTask` gets execution cycles
- Other tasks' locos are stopped until `RESUME`

---

## 8. Limitations

### 8.1 Platform Constraints
- Maximum 256 flag/block entries (`MAX_FLAGS=256`)
- Maximum call stack depth of 4 (`MAX_STACK_DEPTH=4`)
- Task IDs are 0-255 (derived from the flags table)
- Route code stored in flash (limited by microcontroller memory; ~256KB on ESP32, less on Mega)

### 8.2 Language Constraints
- **No leading zeros** — numbers with leading zeros are interpreted as octal
- **No dynamic memory allocation** at runtime for scripts (all structures are compile-time)
- **No runtime expression evaluation** — all arithmetic must be resolved at compile time
- **No local variables** — only ALIAS constants and flag/bitmap/vpin storage
- **No floating point** — all values are integers
- **No string concatenation** in messages
- **No nested IF blocks past the 4-level call stack** limit

### 8.3 Documentation Gaps

The official documentation (`dcc-ex.com/exrail/exrail-command-reference.html`) explicitly notes it is incomplete and that some recently added commands may only appear in the code-generated command list at `https://dcc-ex.com/mkdocs-test/products/ex-commandstation/exrail/command-list/`.

Commands missing from the older reference but present in the code include:
- `IF_ALL`, `IF_ANY`
- `IFBITMAP_ALL`, `IFBITMAP_ANY`
- `IFROUTE_ACTIVE/INACTIVE/HIDDEN/DISABLED`
- `BITMAP_AND/OR/XOR/INC/DEC/SET`
- `BUILD_CONSIST`, `BREAK_CONSIST`
- `ESTOPALL`, `ESTOP_PAUSE`, `ESTOP_RESUME`
- `FREEALL`
- `NEOPIXEL`, `NEOPIXEL_SIGNAL`
- `ONBLOCKENTER`, `ONBLOCKEXIT`
- `ONRAILSYNCON`, `ONRAILSYNCOFF`
- `PLAY_*` (DFPlayer sound commands)
- `RANDOM_CALL`, `RANDOM_FOLLOW`
- `ROUTE_ACTIVE/INACTIVE/HIDDEN/DISABLED/CAPTION`
- `SERIAL1`-`SERIAL6`
- `SETFREQ`
- `SLOWDOWN`
- `SPEED_REL`
- `SPEEDUP`
- `START_SHARED`, `START_SEND`
- `TOGGLE_TURNOUT`
- `WAIT_WHILE_RED`
- `ZTEST`, `ZTEST2`, `ZTEST3`

### 8.4 Known Quirks

- `SENSOR` and `ONCHANGE` have subtly different behavior (noted in source: "obscurely different... will be merged in a later release")
- `PLAYSOUND` is deprecated and retained only as an alias for `ANOUT` to prevent extraction into documentation
- The `DRIVE` command is reserved and non-functional
- `EXRAIL` and `ENDEXRAIL` are no-ops (legacy compatibility)

---

## 9. Command Count Summary

| Source | Count | Notes |
|--------|-------|-------|
| **Code-generated list** (mkdocs-test) | ~160 commands | Dynamically built from source; considered authoritative |
| **Official documentation** (dcc-ex.com) | ~120 commands | Older, explicitly marked as incomplete |
| **Source opcodes** (EXRAIL2.h enum) | ~110 opcodes | Some macro-only commands (e.g., `ALIAS`, `ROSTER`) don't generate opcodes |

The code-generated command list at `https://dcc-ex.com/mkdocs-test/products/ex-commandstation/exrail/command-list/` is the most complete and accurate reference, as it is built directly from the `EXRAILMacros.h` source.

---

## 10. References

1. DCC-EX EXRAIL Command Reference (official): https://dcc-ex.com/exrail/exrail-command-reference.html
2. DCC-EX EXRAIL Full Command List (code-generated): https://dcc-ex.com/mkdocs-test/products/ex-commandstation/exrail/command-list/
3. DCC-EX Getting Started with Sequences: https://dcc-ex.com/exrail/getting-started.html
4. EXRAIL2.h (opcode definitions): https://github.com/DCC-EX/CommandStation-EX/blob/master/EXRAIL2.h
5. EXRAIL2.cpp (runtime engine): https://github.com/DCC-EX/CommandStation-EX/blob/master/EXRAIL2.cpp
6. EXRAILMacros.h (macro definitions): https://github.com/DCC-EX/CommandStation-EX/blob/master/EXRAILMacros.h
7. DCC-EX CommandStation-EX repository: https://github.com/DCC-EX/CommandStation-EX
