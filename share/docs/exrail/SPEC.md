# EXRAIL Language Specification

> **Status:** Final Assembly (Wave 5)
> **Compiled:** 2026-07-03
> **Updated:** 2026-07-21 — verified against current compiler codegen (`loco-core/src/codegen/**`) and GAP_REGISTER.md.
>   Fixed `SERVO_SIGNAL` grammar (was showing a non-existent separate `signal_id` param; confirmed via dcc-ex.com that
>   the signal ID is derived from the vpin, same as plain `SIGNAL`). Added §9.3 note that `SERVO_SIGNAL`'s ID follows
>   the same VPIN-as-ID rule as `SIGNAL`/`SIGNALH`, matching the compiler's `lower/device.rs` behavior (confirmed correct
>   per GAP_REGISTER "Signal/Sensor ID semantics" entry). Cross-checked `Ty::Condition` device methods
>   (`is_red`/`is_closed`/`is_active`, etc.) against §6.3/§7.3 IF-opcode semantics — no spec changes needed, they lower
>   directly to the documented `IF*` opcode family. Flagged a suspected renderer bug (opcode name mismatches) in
>   QUIRKS.md §5 for the code reviewer — not fixed here since it's a code issue, not a doc issue.
> **Sources:** CommandStation-EX source code (commit `23df5ae`), DCC-EX web documentation, direct C++ macro analysis

---

## Checklist

- [x] Section 1: Introduction & Scope
- [x] Section 2: EXRAIL Grammar (EBNF)
- [x] Section 3: Lexical Structure
- [x] Section 4: Types & Values
- [x] Section 5: Variables & Aliases
- [x] Section 6: Expressions
- [x] Section 7: Statements & Control Flow
- [x] Section 8: Procedures / Functions
- [x] Section 9: Built-in Commands
- [x] Section 10: EXRAIL to DCC Binding
- [x] Section 11: Runtime Model
- [x] Section 12: CommandStation-EX Implementation Notes
- [x] Section 13: EX-Controller Integration
- [x] Section 14: Rail Codegen Considerations

---

## 1. Introduction & Scope

### 1.1 Purpose

This document is the definitive specification for the **EXRAIL** (EXtended Railroad Automation Instruction Language) — the domain-specific language used by DCC-EX CommandStation firmware to automate model railroad layouts. It serves as the **target specification** for the Rail compiler's EXRAIL codegen backend.

**Scope:** Everything documented here is derived from reading the C++ source code of CommandStation-EX (commit `23df5ae`), not from web documentation alone. Where web docs and source code disagree, the source code is authoritative.

### 1.2 Research Methodology

| Wave | Focus | Sources |
|------|-------|---------|
| 1 | Syntax & semantics (web discovery) | dcc-ex.com documentation, EXRAIL command reference |
| 2 | Codebase structure map | Full repository analysis, file inventory, architecture |
| 3 | Deep-dive runtime analysis | EXRAIL2.cpp, EXRAIL2.h, EXRAILMacros.h, EXRAILSensor.cpp, EXRAILAsserts.h |
| 4 | Edge cases & quirks | Implementation details, undocumented behaviors, deviations from docs |
| 5 | EX-Controller integration | EX-WebThrottle, DccExController, DCC-EX Native Protocol, deployment pipeline |

### 1.3 Relationship to the Rail Compiler

Rail is a higher-level DSL that compiles to EXRAIL. This document defines the EXRAIL target language that Rail's codegen backend must produce. The document is organized so that each section maps to a codegen concern:

| Rail Feature | EXRAIL Target | Section |
|-------------|---------------|---------|
| Rail types | Integer/VPIN mapping | §4 Types & Values |
| Rail variables | ALIAS, FLAG, STASH | §5 Variables & Aliases |
| Rail expressions | Compile-time folding | §6 Expressions |
| Rail control flow | IF/ELSE/ENDIF, WHILE, FOLLOW | §7 Statements & Control Flow |
| Rail functions | CALL/RETURN, #define macros | §8 Procedures / Functions |
| Rail built-ins | EXRAIL command set | §9 Built-in Commands |
| Rail deployment | myAutomation.h → Arduino flash | §13 EX-Controller Integration |
| Codegen backend | All the above | §14 Rail Codegen Considerations |

### 1.4 Key Architectural Insight

EXRAIL is **not** a standalone compiled language. It is a set of **C preprocessor macros** that expand to bytecode embedded in a C++ array during Arduino compilation. The "EXRAIL compiler" is a multi-pass C preprocessor engine (`EXRAILMacros.h`) that includes the user's script ~20 times, each time with different macro definitions to extract different facets (route IDs, descriptions, bytecode, etc.).

There is:
- **No lexer** — the C preprocessor tokenizes
- **No parser** — macros provide the syntactic structure
- **No AST** — `RouteCode[]` byte array is the "IR"
- **No dynamic loading** — EXRAIL is baked into the firmware at compile time

---

## 2. EXRAIL Grammar (EBNF)

### 2.1 Notation

This EBNF uses the following conventions:

| Notation | Meaning |
|----------|---------|
| `"keyword"` | Literal terminal (appears in script exactly as shown) |
| `'('` `')'` `','` | Literal punctuation terminals |
| `<rule>` | Non-terminal rule marked with angle brackets |
| `A \| B` | Choice |
| `A B` | Sequence |
| `[ A ]` | Optional (zero or one) |
| `{ A }` | Repetition (zero or more) |
| `A+` | One or more |
| `A*` | Zero or more |
| `(* comment *)` | EBNF comment |
| `// comment` | In-text comment |
| `terminal` | Lowercase = non-terminal |
| `NUMBER` | Uppercase = lexical token |

### 2.2 Grammar derived from C++ macro implementation

The grammar is derived by analyzing `EXRAIL2MacroBase.h` (macro stubs) and `EXRAILMacros.h` (code generation macros). The structure of each macro's parameter list and its expansion into opcodes defines the language.

#### Program Structure

```ebnf
program             = { statement | object_definition | preprocessor_directive | alias_definition | event_handler }
                    ;

preprocessor_directive = "#" "include" string_literal
                       | "#" "define" identifier [ macro_params ] replacement_list
                       ;

object_definition   = turnout_definition
                    | signal_definition
                    | turntable_definition
                    | roster_entry
                    | hal_declaration
                    ;

sequence_definition = sequence_header statement_list sequence_terminator
                    ;

sequence_header     = "SEQUENCE" '(' sequence_id ')'
                    | "ROUTE" '(' sequence_id ',' string_literal ')'
                    | "AUTOMATION" '(' sequence_id ',' string_literal ')'
                    ;

sequence_terminator = "DONE"
                    | "RETURN"
                    | "FOLLOW" '(' sequence_id ')'
                    ;

statement_list      = { statement }
                    ;

statement           = action_command
                    | conditional
                    | blocking_wait
                    | loop_construct
                    | branch_command
                    | task_command
                    | sequence_terminator
                    | "AUTOSTART"
                    | "PAUSE"
                    | "RESUME"
                    | event_handler_body
                    ;
```

#### Aliases

```ebnf
alias_definition    = "ALIAS" '(' identifier [ ',' expression ] ')'
                    ;
```

#### Object Definitions

```ebnf
(* Turnout definitions *)
turnout_definition  = "TURNOUT" '(' turnout_id ',' addr ',' subaddr [ ',' string_literal | "HIDDEN" ] ')'
                    | "TURNOUTL" '(' turnout_id ',' linear_addr [ ',' string_literal | "HIDDEN" ] ')'
                    | "PIN_TURNOUT" '(' turnout_id ',' vpin [ ',' string_literal | "HIDDEN" ] ')'
                    | "SERVO_TURNOUT" '(' turnout_id ',' vpin ',' angle ',' angle ',' profile [ ',' string_literal | "HIDDEN" ] ')'
                    | "VIRTUAL_TURNOUT" '(' turnout_id [ ',' string_literal | "HIDDEN" ] ')'
                    | "CONFIGURE_SERVO" '(' vpin ',' angle ',' angle ',' profile ')'
                    ;

(* Signal definitions *)
signal_definition   = "SIGNAL" '(' vpin ',' vpin ',' vpin ')'
                    | "SIGNALH" '(' vpin ',' vpin ',' vpin ')'
                    | "VIRTUAL_SIGNAL" '(' signal_id ')'
                    | "DCC_SIGNAL" '(' signal_id ',' addr ',' subaddr ')'
                    | "DCCX_SIGNAL" '(' signal_id ',' aspect ',' aspect ',' aspect ')'
                    | "SERVO_SIGNAL" '(' vpin ',' position ',' position ',' position ')'
                    | "NEOPIXEL_SIGNAL" '(' signal_id ',' colour ',' colour ',' colour ')'
                    ;

(* Turntable definitions *)
turntable_definition = "DCC_TURNTABLE" '(' turntable_id ',' angle [ ',' string_literal ] ')'
                    | "EXTT_TURNTABLE" '(' turntable_id ',' vpin ',' angle [ ',' string_literal ] ')'
                    | "TT_ADDPOSITION" '(' turntable_id ',' position_id ',' value ',' angle [ ',' string_literal ] ')'
                    ;

(* Roster *)
roster_entry        = "ROSTER" '(' loco_id ',' string_literal ',' string_literal ')'
                    ;

(* HAL *)
hal_declaration     = "HAL" '(' identifier ',' params ')'
                    | "HAL_IGNORE_DEFAULTS"
                    ;
```

#### Action Commands

```ebnf
action_command      = turnout_command
                    | signal_command
                    | loco_command
                    | output_command
                    | section_command
                    | stash_command
                    | power_command
                    | programming_command
                    | display_command
                    | sound_command
                    | lcc_command
                    | accessory_command
                    | route_state_command
                    | timing_command
                    | diagnostic_command
                    ;

turnout_command     = "THROW" '(' turnout_id ')'
                    | "CLOSE" '(' turnout_id ')'
                    | "TOGGLE_TURNOUT" '(' turnout_id ')'
                    ;

signal_command      = "RED" '(' signal_id ')'
                    | "AMBER" '(' signal_id ')'
                    | "GREEN" '(' signal_id ')'
                    | "ASPECT" '(' addr ',' value ')'
                    | "WAIT_WHILE_RED" '(' signal_id ')'
                    ;

loco_command        = "FWD" '(' speed ')'
                    | "REV" '(' speed ')'
                    | "SPEED" '(' speed ')'
                    | "STOP"
                    | "ESTOP"
                    | "ESTOPALL"
                    | "SETLOCO" '(' loco_id ')'
                    | "SENDLOCO" '(' loco_id ',' sequence_id ')'
                    | "FORGET"
                    | "FON" '(' function_number ')'
                    | "FOFF" '(' function_number ')'
                    | "FTOGGLE" '(' function_number ')'
                    | "MOMENTUM" '(' accel ',' decel ')'
                    | "SPEEDUP" '(' step ')'
                    | "SLOWDOWN" '(' step ')'
                    | "SPEED_REL" '(' percent ')'
                    | "INVERT_DIRECTION"
                    | "SAVE_SPEED"
                    | "RESTORE_SPEED"
                    | "XFWD" '(' cab ',' speed ')'
                    | "XREV" '(' cab ',' speed ')'
                    | "XFON" '(' cab ',' func ')'
                    | "XFOFF" '(' cab ',' func ')'
                    | "XFTOGGLE" '(' cab ',' func ')'
                    | "XSAVE_SPEED" '(' cab ')'
                    | "XRESTORE_SPEED" '(' cab ')'
                    | "BUILD_CONSIST" '(' loco_id ')'
                    | "BREAK_CONSIST"
                    ;

output_command      = "SET" '(' vpin [ ',' count ] ')'
                    | "RESET" '(' vpin [ ',' count ] ')'
                    | "BLINK" '(' vpin ',' ms ',' ms ')'
                    | "FADE" '(' vpin ',' value ',' ms ')'
                    | "SERVO" '(' vpin ',' position ',' profile [ ',' duration ] ')'
                    | "SERVO2" '(' vpin ',' position ',' ms ')'
                    | "NEOPIXEL" '(' vpin ',' r ',' g ',' b [ ',' count ] ')'
                    | "LATCH" '(' vpin ')'
                    | "UNLATCH" '(' vpin ')'
                    | "WAITFOR" '(' vpin ')'
                    | "DRIVE" '(' vpin ')'
                    | "ANOUT" '(' vpin ',' value ',' p1 ',' p2 ')'
                    | "BITMAP_AND" '(' vpin ',' mask ')'
                    | "BITMAP_OR" '(' vpin ',' mask ')'
                    | "BITMAP_XOR" '(' vpin ',' mask ')'
                    | "BITMAP_INC" '(' vpin ')'
                    | "BITMAP_DEC" '(' vpin ')'
                    ;

section_command     = "RESERVE" '(' block_id ')'
                    | "FREE" '(' block_id ')'
                    | "FREEALL"
                    ;

stash_command       = "STASH" '(' stash_id ')'
                    | "PICKUP_STASH" '(' stash_id ')'
                    | "CLEAR_STASH" '(' stash_id ')'
                    | "CLEAR_ALL_STASH"
                    | "CLEAR_ANY_STASH"
                    ;

power_command       = "POWERON"
                    | "POWEROFF"
                    | "SET_POWER" '(' track ',' onoff ')'
                    | "SET_TRACK" '(' track ',' mode ')'
                    | "SETFREQ" '(' freq ')'
                    | "ESTOP_PAUSE"
                    | "ESTOP_RESUME"
                    ;

programming_command = "READ_LOCO"
                    | "JOIN"
                    | "UNJOIN"
                    | "POM" '(' cv ',' value ')'
                    | "XPOM" '(' cab ',' cv ',' value ')'
                    ;

display_command     = "PRINT" '(' msg ')'
                    | "SERIAL" '(' msg ')'
                    | "SERIAL1" '(' msg ')'
                    | "SERIAL2" '(' msg ')'
                    | "SERIAL3" '(' msg ')'
                    | "SERIAL4" '(' msg ')'
                    | "SERIAL5" '(' msg ')'
                    | "SERIAL6" '(' msg ')'
                    | "BROADCAST" '(' msg ')'
                    | "WITHROTTLE" '(' msg ')'
                    | "LCD" '(' integer ',' msg ')'
                    | "SCREEN" '(' integer ',' integer ',' msg ')'
                    | "LCN" '(' msg ')'
                    | "MESSAGE" '(' msg ')'
                    | "PARSE" '(' msg ')'
                    ;

sound_command       = "PLAY_TRACK" '(' vpin ',' track ',' volume ')'
                    | "PLAY_REPEAT" '(' vpin ',' track ',' volume ')'
                    | "PLAY_STOP" '(' vpin ')'
                    | "PLAY_PAUSE" '(' vpin ')'
                    | "PLAY_RESUME" '(' vpin ')'
                    | "PLAY_RESET" '(' vpin ')'
                    | "PLAY_VOLUME" '(' vpin ',' volume ')'
                    | "PLAY_EQ" '(' vpin ',' eqname ')'
                    | "PLAY_FOLDER" '(' vpin ',' folder ')'
                    ;

lcc_command         = "LCC" '(' event_id ')'
                    | "LCCX" '(' sender ',' event_id ')'
                    | "ACON" '(' event_id ')'
                    | "ACOF" '(' event_id ')'
                    ;

accessory_command   = "ACTIVATE" '(' addr ',' subaddr ')'
                    | "DEACTIVATE" '(' addr ',' subaddr ')'
                    | "ACTIVATEL" '(' linear_addr ')'
                    | "DEACTIVATEL" '(' linear_addr ')'
                    ;

route_state_command = "ROUTE_ACTIVE" '(' id ')'
                    | "ROUTE_INACTIVE" '(' id ')'
                    | "ROUTE_HIDDEN" '(' id ')'
                    | "ROUTE_DISABLED" '(' id ')'
                    | "ROUTE_CAPTION" '(' id ',' string_literal ')'
                    ;

timing_command      = "DELAY" '(' ms ')'
                    | "DELAYMINS" '(' minutes ')'
                    | "DELAYRANDOM" '(' ms ',' ms ')'
                    ;
```

#### Conditionals

```ebnf
conditional         = if_statement statement_list [ else_clause ] "ENDIF"
                    ;

if_statement        = simple_if
                    | compound_if
                    ;

simple_if           = "IF" '(' vpin ')'
                    | "IFNOT" '(' vpin ')'
                    ;

compound_if         = "IFCLOSED" '(' turnout_id ')'
                    | "IFTHROWN" '(' turnout_id ')'
                    | "IFRED" '(' signal_id ')'
                    | "IFAMBER" '(' signal_id ')'
                    | "IFGREEN" '(' signal_id ')'
                    | "IFGTE" '(' vpin ',' value ')'
                    | "IFLT" '(' vpin ',' value ')'
                    | "IFRE" '(' vpin ',' value ')'
                    | "IFRESERVE" '(' block_id ')'
                    | "IFTIMEOUT"
                    | "IFRANDOM" '(' percent ')'
                    | "IFSTASH" '(' stash_id ')'
                    | "IFSTASHED_HERE" '(' stash_id ')'
                    | "IFLOCO" '(' loco_id_list ')'
                    | "IFBITMAP_ALL" '(' vpin ',' mask ')'
                    | "IFBITMAP_ANY" '(' vpin ',' mask ')'
                    | "IFTTPOSITION" '(' turntable_id ',' position ')'
                    | "IFROUTE_ACTIVE" '(' id ')'
                    | "IFROUTE_INACTIVE" '(' id ')'
                    | "IFROUTE_HIDDEN" '(' id ')'
                    | "IFROUTE_DISABLED" '(' id ')'
                    | "IF_ALL" '(' vpin_list ')'
                    | "IF_ANY" '(' vpin_list ')'
                    ;

else_clause         = "ELSE" statement_list
                    ;
```

#### Blocking Waits

```ebnf
blocking_wait       = "AT" '(' vpin ')'
                    | "AFTER" '(' vpin [ ',' ms ] ')'
                    | "ATTIMEOUT" '(' vpin ',' ms ')'
                    | "ATGTE" '(' vpin ',' value ')'
                    | "ATLT" '(' vpin ',' value ')'
                    | "WAITFOR" '(' vpin ')'
                    | "WAITFORTT" '(' turntable_id ')'
                    | "WAIT_WHILE_RED" '(' signal_id ')'
                    | "AFTEROVERLOAD" '(' track_id ')'
                    ;
```

#### Branch Commands

```ebnf
branch_command      = "FOLLOW" '(' sequence_id ')'
                    | "CALL" '(' sequence_id ')'
                    | "RETURN"
                    | "RANDOM_FOLLOW" '(' sequence_id_list ')'
                    | "RANDOM_CALL" '(' sequence_id_list ')'
                    ;
```

#### Task Commands

```ebnf
task_command        = "START" '(' sequence_id ')'
                    | "START_SHARED" '(' sequence_id ')'
                    | "START_SEND" '(' sequence_id ')'
                    | "ENDTASK"
                    | "KILLALL"
                    ;
```

#### Event Handlers

```ebnf
event_handler       = "ONCLOSE" '(' turnout_id ')' event_handler_body "DONE"
                    | "ONTHROW" '(' turnout_id ')' event_handler_body "DONE"
                    | "ONRED" '(' signal_id ')' event_handler_body "DONE"
                    | "ONAMBER" '(' signal_id ')' event_handler_body "DONE"
                    | "ONGREEN" '(' signal_id ')' event_handler_body "DONE"
                    | "ONCHANGE" '(' vpin ')' event_handler_body "DONE"
                    | "ONBUTTON" '(' vpin ')' event_handler_body "DONE"
                    | "ONSENSOR" '(' vpin ')' event_handler_body "DONE"
                    | "ONACTIVATE" '(' addr ',' subaddr ')' event_handler_body "DONE"
                    | "ONDEACTIVATE" '(' addr ',' subaddr ')' event_handler_body "DONE"
                    | "ONACTIVATEL" '(' linear_addr ')' event_handler_body "DONE"
                    | "ONDEACTIVATEL" '(' linear_addr ')' event_handler_body "DONE"
                    | "ONOVERLOAD" '(' track_id ')' event_handler_body "DONE"
                    | "ONCLOCKTIME" '(' hours ',' minutes ')' event_handler_body "DONE"
                    | "ONCLOCKMINS" '(' minutes ')' event_handler_body "DONE"
                    | "ONTIME" '(' minute_of_day ')' event_handler_body "DONE"
                    | "ONROTATE" '(' turntable_id ')' event_handler_body "DONE"
                    | "ONLCC" '(' sender ',' event_id ')' event_handler_body "DONE"
                    | "ONBLOCKENTER" '(' block_id ')' event_handler_body "DONE"
                    | "ONBLOCKEXIT" '(' block_id ')' event_handler_body "DONE"
                    | "ONRAILSYNCON" event_handler_body "DONE"
                    | "ONRAILSYNCOFF" event_handler_body "DONE"
                    | "ONACON" '(' event_id ')' event_handler_body "DONE"
                    | "ONACOF" '(' event_id ')' event_handler_body "DONE"
                    | "ONBITMAP" '(' vpin ')' event_handler_body "DONE"
                    ;

event_handler_body  = statement_list
                    ;
```

#### Test/Debug Commands

```ebnf
diagnostic_command  = "STEALTH" '(' code ')'
                    | "STEALTH_GLOBAL" '(' code ')'
                    | "ZTEST" '(' string_literal ',' test_code ')'
                    | "ZTEST2" '(' string_literal ',' reply ')'
                    | "ZTEST3" '(' string_literal ',' reply ',' test_code ')'
                    ;
```

#### Loop Construct

```ebnf
(* EXRAIL has no explicit loop keyword. Loops are implemented via FOLLOW *)
loop_construct      = "FOLLOW" '(' sequence_id ')' (* to create infinite loop *)
                    ;
```

#### Terminal Tokens

```ebnf
(* Lexical tokens — defined in §3 *)
sequence_id         = integer ; (* 1-32767, shared across SEQUENCE/ROUTE/AUTOMATION *)
turnout_id          = integer ;
signal_id           = integer ;
sensor_id           = integer ;
block_id            = integer ; (* 0-255, overlaps with FLAG system *)
stash_id            = integer ;
turntable_id        = integer ;
loco_id             = integer ; (* DCC address: 1-127 short, 128-9999 long *)
address             = integer ; (* DCC accessory address *)
linear_addr         = integer ; (* DCC linear accessory address *)
subaddr             = integer ; (* 0-3 for DCC accessory *)
cab                 = integer ; (* DCC loco address for remote control *)
vpin                = integer ; (* -32768..32767, negative = inverted read *)
speed               = integer ; (* 0-127: 0=stop, 1=estop, 2-127=normal *)
ms                  = integer ; (* milliseconds *)
minutes             = integer ;
percent             = integer ; (* 1-100 for IFRANDOM, 1-500 for SPEED_REL *)
step                = integer ; (* 0-127 for SPEEDUP/SLOWDOWN *)
value               = integer ;
mask                = integer ;
angle               = integer ; (* servo position *)
profile             = identifier ; (* Instant | Fast | Medium | Slow | Bounce *)
count               = integer ; (* range count *)
track_id            = integer ;
mode                = identifier ; (* MAIN | PROG | JOIN *)
onoff               = integer ; (* 0 | 1 *)
freq                = integer ;
cv                  = integer ; (* DCC CV number *)
func                = integer ; (* 0-28 DCC function number *)
colour              = integer ; (* RGB565 packed colour *)
r, g, b             = integer ;
event_id            = integer ; (* LCC event identifier *)
sender              = integer ; (* LCC sender identifier *)
identifier          = letter { letter | digit | '_' } ;
string_literal      = '"' { character } '"' ;
integer             = digit { digit } ; (* no leading zeros! *) 
msg                 = string_literal | integer_list ;
code                = (* raw C++ code for STEALTH/ZTEST *) ;
test_code           = (* C++ expression returning bool *) ;
reply               = (* expected reply string *) ;
loco_id_list        = loco_id { ',' loco_id } ;
sequence_id_list    = sequence_id { ',' sequence_id } ;
vpin_list           = vpin { ',' vpin } ;
params              = expression { ',' expression } ;
```

---

## 3. Lexical Structure

### 3.1 Character Set

- ASCII only (Arduino environment constraint)
- Commands are **case-sensitive and must be UPPERCASE**
- User-provided text (aliases, descriptions) is case-insensitive
- C preprocessor directives (`#include`, `#define`) follow C preprocessor rules

### 3.2 Tokens

| Token Type | Pattern | Example |
|------------|---------|---------|
| Keyword | Uppercase command name | `ROUTE`, `IF`, `THROW`, `DONE` |
| Identifier | `[A-Za-z_][A-Za-z0-9_]*` optionally ending with `+` or `-` | `MY_TURNOUT`, `PLATFORM+` |
| Integer | `[0-9]+` (no leading zeros!) | `42`, `10000` |
| String | `"` ... `"` | `"Coal Yard exit"` |
| Punctuation | `( ) ,` | — |

### 3.3 Comments

Two styles, inherited from C++:

```cpp
// Single-line — everything after // is ignored to end of line

/* Multi-line
   comment block */
```

Comments are stripped by the C preprocessor before macro expansion.

### 3.4 Number Literals

- **Decimal integers only** — no floating point, no hex, no binary
- **CRITICAL: No leading zeros allowed.** The C preprocessor interprets `010` as octal (= 8 decimal). This is a pervasive source of bugs.
- DCC speed values: 0-127 (0 = stop, 1 = emergency stop, 2-127 = normal)
- Delay values: milliseconds (e.g., `5000` = 5 seconds)
- Angle values: servo positions (typically 105-490 for PCA9685)

### 3.5 Preprocessor Directives

Two C preprocessor directives are used:

**`#include "filename"`** — Splits EXRAIL scripts across multiple files:
```cpp
#include "myTurnouts.h"
#include "myShuttle.h"
```
Order matters: files are included sequentially. Dependencies must be respected — aliases and macros must be defined before use.

**`#define name [params] replacement`** — C preprocessor macros (see §8.2):
```cpp
#define PULSE 50
#define FLIPFLOP(led) BLINK(led,500,500) DELAY(500) BLINK(led+1,500,500)
```
Macro parameters are text-substituted. Continuation across lines uses `\`.

### 3.6 Reserved Words

Every EXRAIL command name is a reserved word. Full list (derived from `EXRAIL2MacroBase.h`):

Turnout: `THROW`, `CLOSE`, `TOGGLE_TURNOUT`, `TURNOUT`, `TURNOUTL`, `PIN_TURNOUT`, `SERVO_TURNOUT`, `VIRTUAL_TURNOUT`, `CONFIGURE_SERVO`

Signal: `RED`, `AMBER`, `GREEN`, `SIGNAL`, `SIGNALH`, `VIRTUAL_SIGNAL`, `DCC_SIGNAL`, `DCCX_SIGNAL`, `SERVO_SIGNAL`, `NEOPIXEL_SIGNAL`, `ASPECT`, `WAIT_WHILE_RED`

Loco: `FWD`, `REV`, `SPEED`, `STOP`, `ESTOP`, `ESTOPALL`, `SETLOCO`, `SENDLOCO`, `FORGET`, `FON`, `FOFF`, `FTOGGLE`, `MOMENTUM`, `SPEEDUP`, `SLOWDOWN`, `SPEED_REL`, `INVERT_DIRECTION`, `SAVE_SPEED`, `RESTORE_SPEED`, `XFWD`, `XREV`, `XFON`, `XFOFF`, `XFTOGGLE`, `XSAVE_SPEED`, `XRESTORE_SPEED`, `BUILD_CONSIST`, `BREAK_CONSIST`

Flow: `IF`, `IFNOT`, `ELSE`, `ENDIF`, `FOLLOW`, `CALL`, `RETURN`, `DONE`, `ENDTASK`, `KILLALL`, `PAUSE`, `RESUME`, `START`, `START_SHARED`, `START_SEND`, `RANDOM_CALL`, `RANDOM_FOLLOW`

Sequence: `SEQUENCE`, `ROUTE`, `AUTOMATION`, `AUTOSTART`

I/O: `SET`, `RESET`, `BLINK`, `FADE`, `SERVO`, `SERVO2`, `NEOPIXEL`, `ANOUT`, `DRIVE`, `WAITFOR`, `LATCH`, `UNLATCH`

Block: `RESERVE`, `FREE`, `FREEALL`

Stash: `STASH`, `PICKUP_STASH`, `CLEAR_STASH`, `CLEAR_ALL_STASH`, `CLEAR_ANY_STASH`

Wait: `AT`, `AFTER`, `ATTIMEOUT`, `ATGTE`, `ATLT`, `WAITFORTT`, `AFTEROVERLOAD`

Conditional: `IFCLOSED`, `IFTHROWN`, `IFRED`, `IFAMBER`, `IFGREEN`, `IFGTE`, `IFLT`, `IFRE`, `IFTIMEOUT`, `IFRANDOM`, `IFRESERVE`, `IFSTASH`, `IFSTASHED_HERE`, `IFLOCO`, `IFBITMAP_ALL`, `IFBITMAP_ANY`, `IFTTPOSITION`, `IFROUTE_ACTIVE`, `IFROUTE_INACTIVE`, `IFROUTE_HIDDEN`, `IFROUTE_DISABLED`, `IF_ALL`, `IF_ANY`

Bitmap: `BITMAP_AND`, `BITMAP_OR`, `BITMAP_XOR`, `BITMAP_INC`, `BITMAP_DEC`

Timer: `DELAY`, `DELAYMINS`, `DELAYRANDOM`

Power: `POWERON`, `POWEROFF`, `SET_POWER`, `SET_TRACK`, `SETFREQ`, `ESTOP_PAUSE`, `ESTOP_RESUME`

Programming: `READ_LOCO`, `JOIN`, `UNJOIN`, `POM`, `XPOM`

Display: `PRINT`, `SERIAL`, `SERIAL1`-`SERIAL6`, `BROADCAST`, `WITHROTTLE`, `LCD`, `SCREEN`, `LCN`, `MESSAGE`, `PARSE`

Turntable: `DCC_TURNTABLE`, `EXTT_TURNTABLE`, `TT_ADDPOSITION`, `ROTATE`, `MOVETT`, `ROTATE_DCC`

LCC: `LCC`, `LCCX`, `ACON`, `ACOF`, `ONACON`, `ONACOF`

Accessory: `ACTIVATE`, `DEACTIVATE`, `ACTIVATEL`, `DEACTIVATEL`

Route State: `ROUTE_ACTIVE`, `ROUTE_INACTIVE`, `ROUTE_HIDDEN`, `ROUTE_DISABLED`, `ROUTE_CAPTION`

Event: `ONCLOSE`, `ONTHROW`, `ONRED`, `ONAMBER`, `ONGREEN`, `ONCHANGE`, `ONBUTTON`, `ONSENSOR`, `ONACTIVATE`, `ONDEACTIVATE`, `ONACTIVATEL`, `ONDEACTIVATEL`, `ONOVERLOAD`, `ONCLOCKTIME`, `ONCLOCKMINS`, `ONTIME`, `ONROTATE`, `ONLCC`, `ONBLOCKENTER`, `ONBLOCKEXIT`, `ONRAILSYNCON`, `ONRAILSYNCOFF`, `ONBITMAP`

Sound: `PLAY_TRACK`, `PLAY_REPEAT`, `PLAY_STOP`, `PLAY_PAUSE`, `PLAY_RESUME`, `PLAY_RESET`, `PLAY_VOLUME`, `PLAY_EQ`, `PLAY_FOLDER`

Other: `ALIAS`, `ROSTER`, `HAL`, `HAL_IGNORE_DEFAULTS`, `EXRAIL`, `NOTHING`, `STEALTH`, `STEALTH_GLOBAL`, `ZTEST`, `ZTEST2`, `ZTEST3`, `PPM`

---

## 4. Types & Values

### 4.1 Type System Overview

EXRAIL has **no runtime type system**. Everything at runtime is an `int16_t`. The "types" below are semantic categories for documentation purposes:

| Category | Runtime Representation | Range | Usage |
|----------|----------------------|-------|-------|
| **VPIN** | `int16_t` | -32768..32767 | Virtual pin number for I/O, flags, latches |
| **ID** | `int16_t` | 0..32767 | Sequence, turnout, sensor, signal, block identifiers |
| **Speed** | `int16_t` | 0..127 | DCC locomotive speed (0=stop, 1=estop) |
| **Delay** | `int16_t` | 0..32767 | Milliseconds or centiseconds (see §4.2) |
| **Angle** | `int16_t` | 0..4095 | Servo position (PWM pulse width) |
| **Percent** | `int16_t` | 1..100 or 1..500 | Percentage for IFRANDOM or SPEED_REL |
| **Colour** | `int16_t` | 0..65535 | RGB565 packed colour for neopixels |
| **String** | (PROGMEM pointer) | N/A | Description strings; stored in Flash, not manipulated at runtime |

### 4.2 Delay Encoding

The `DELAY` macro chooses between two opcodes based on the value:
- `< 30000` ms: uses `OPCODE_DELAYMS` (millisecond precision, max ~32.7s)
- `>= 30000` ms: uses `OPCODE_DELAY` (centisecond precision, value / 100, max ~54 min)

The `DELAYMINS` opcode stores minutes directly (max ~22 days at int16).

### 4.3 The VPIN System

VPIN (Virtual Pin Number) is the central addressing mechanism. All I/O, sensors, flags, latches, and blocks are addressed through VPINs.

**VPIN Ranges:**

| Range | Purpose |
|-------|---------|
| 0-255 | Flag system: block reservations, latch state, task allocation, signal state |
| 0-255 | RESERVE/FREE/IFRESERVE block IDs (must be < MAX_FLAGS) |
| 0-32767 | Physical Arduino pins, I2C expander pins, HAL device pins |
| Negative | Inverted sensor read (`readSensor` XORs result when negative) |

**Negative VPIN Semantics:**
```cpp
VPIN vpin = abs(sensorId);
bool s = IODevice::read(vpin) ^ (sensorId < 0);
```
A negative VPIN inverts the sensor reading (useful for break-beam sensors where detection = OFF). However, `LATCH_FLAG` always uses the absolute VPIN, so latching an inverted sensor is not distinguishable from latching its non-inverted version.

### 4.4 The FLAG System

The flag system is a single array of 256 bytes (`RMFT2::flags[256]`) that serves four distinct purposes simultaneously:

**Byte Layout:**

| Bit | Mask | Name | Purpose |
|-----|------|------|---------|
| 7 | `0x80` | `SECTION_FLAG` | Block/section reservation state |
| 6 | `0x40` | `LATCH_FLAG` | Sensor latched (readSensor always returns true) |
| 5 | `0x20` | `TASK_FLAG` | Task ID in use |
| 4 | `0x10` | (unused) | Spare |
| 3-2 | `0x0C` | `SIGNAL_MASK` | Signal aspect: `0x08`=RED, `0x0C`=AMBER, `0x04`=GREEN |
| 1-0 | `0x03` | (unused) | — |

**Flag operations:**
- `getFlag(id, mask)` — test if mask bits are set
- `setFlag(id, onMask, offMask)` — atomic set/clear

**Important constraint:** Flags 0-255 are shared between block reservations, latch state, task allocation, and signal state. Signal state uses the **slot index** in `SignalDefinitions[]`, not the signal VPIN — this is NOT documented.

### 4.5 ID Namespaces

EXRAIL has four distinct ID namespaces that can overlap:

| Namespace | Range | Used By |
|-----------|-------|---------|
| Sequence IDs | 0-32767 | SEQUENCE/ROUTE/AUTOMATION (shared namespace) |
| Turnout IDs | Any int16 | TURNOUT, PIN_TURNOUT, SERVO_TURNOUT, VIRTUAL_TURNOUT |
| VPINs | -32768..32767 | I/O, sensors, flags |
| Block IDs | 0-255 (must be < MAX_FLAGS) | RESERVE, FREE, IFRESERVE |

IDs 0-255 are reserved for the FLAG/RESERVE/LATCH system.

### 4.6 DCC Speed Semantics

| Speed Value | Meaning |
|-------------|---------|
| 0 | STOP (loco halts) |
| 1 | EMERGENCY STOP (immediate stop, DCC convention) |
| 2-127 | Normal speed range |

### 4.7 Boolean Conditions

There are no boolean literals. Boolean conditions are implicit in IF-style opcodes:
- Sensor active/inactive: `IF(vpin)`, `IFNOT(vpin)`
- Turnout state: `IFCLOSED`, `IFTHROWN`
- Signal aspect: `IFRED`, `IFAMBER`, `IFGREEN`
- Analog comparison: `IFGTE(vpin, value)`, `IFLT(vpin, value)`, `IFRE(vpin, value)`
- Test-and-set: `IFRESERVE(block_id)`
- Random: `IFRANDOM(percent)`
- Stash state: `IFSTASH`, `IFSTASHED_HERE`

### 4.8 Bitmap System

Bitmaps provide integer counters/storage on HAL devices that support `readAnalogue()`/`writeAnalogue()`. Available operations:

| Operation | Effect |
|-----------|--------|
| `BITMAP_AND(vpin, mask)` | `value = value & mask` |
| `BITMAP_OR(vpin, mask)` | `value = value \| mask` |
| `BITMAP_XOR(vpin, mask)` | `value = value ^ mask` |
| `BITMAP_INC(vpin)` | `value = value + 1` |
| `BITMAP_DEC(vpin)` | `value = max(0, value - 1)` |

---

## 5. Variables & Aliases

### 5.1 ALIAS — Compile-Time Named Constants

EXRAIL has **no mutable runtime variables** (except FLAGS and STASH which are special-purpose). The ALIAS mechanism is the primary "variable" system:

```cpp
ALIAS(COAL_YARD_TURNOUT, 19)     // named constant: 19
ALIAS(MY_THING)                    // auto-generated unique negative ID
```

**Implementation** (`EXRAILMacros.h`, Pass 1):
```cpp
#define ALIAS(name,value...) \
    const int name = #value[0] ? value+0 : -__COUNTER__;
```

- If a value is given: becomes `const int NAME = value;` (compile-time constant)
- If no value: becomes `const int NAME = -__COUNTER__;` (unique negative ID, auto-numbered)
- The value participates in C++ compile-time constant folding
- Aliases are defined in a dedicated pass (Pass 1) before any code generation passes

**Alias naming rules:**
- Must not be an existing EXRAIL command name or reserved word
- Must start with `[A-Za-z_]`, may contain `[A-Za-z0-9_]`
- May end with `+` or `-` (used for arithmetic offsets: `PLATFORM+` → `PLATFORM + 1`)
- Must not contain spaces or special characters

### 5.2 STASH — Loco Roster Storage

The STASH system provides runtime storage for loco DCC addresses. It's a simple linked list of `(stash_id, loco_id)` pairs:

```cpp
class Stash {
    static Stash* first;
    Stash* next;
    int16_t stashId;
    int16_t locoId;
};
```

**Operations:**

| Command | Effect |
|---------|--------|
| `STASH(id)` | Store current loco address in stash slot |
| `PICKUP_STASH(id)` | Retrieve loco from stash, set as current loco |
| `CLEAR_STASH(id)` | Clear stash slot |
| `CLEAR_ALL_STASH` | Clear all stash slots |
| `CLEAR_ANY_STASH` | Clear any stash containing current loco |
| `IFSTASH(id)` | Test if stash slot has a value |
| `IFSTASHED_HERE(id)` | Test if stash contains current loco |

**Stash recycling:** When cleared, stash slot `stashId` is set to 0. Future `set()` calls reuse the slot before allocating a new node.

**Invert encoding:** The `invert` flag is encoded as the sign bit on the stored loco value: `Stash::set(id, invert ? -loco : loco)`. On retrieval, the sign is checked and `invert` is restored.

### 5.3 FLAG System — Bitmapped State

The flag system provides 256 single-bit state values shared across four uses (see §4.4). From a "variable" perspective:

- **Section/Block flags** — `RESERVE(id)` and `FREE(id)` (0-255 only)
- **Latch flags** — `LATCH(vpin)` and `UNLATCH(vpin)` lock sensor state ON
- **Task allocation** — `TASK_FLAG` is set on task creation, cleared on destruction
- **Signal state** — `RED/AMBER/GREEN` tracked through SIGNAL_MASK bits

### 5.4 Scope and Naming Rules

- **ALIAS names** are file-scoped C++ `const int` definitions. They are visible in all subsequent includes.
- **Sequence IDs** share a single flat namespace across `SEQUENCE`, `ROUTE`, and `AUTOMATION`. IDs must be unique across all three.
- **Turnout IDs** are in a separate namespace from sequence IDs.
- **VPINs** are a third namespace (can overlap with sequence IDs and turnout IDs).
- **Block IDs** (0-255) overlap with the FLAG namespace.

### 5.5 Contradiction: ID Uniqueness

- **Web docs say:** "all IDs simply need to be unique"
- **Implementation shows:** sequence IDs, turnout IDs, VPINs, and block IDs are in **separate namespaces**. You CAN have sequence 1, turnout 1, and VPIN 1 simultaneously.
- **Verdict:** The docs are misleading. The actual rule is: IDs are unique **within their namespace**.

---

## 6. Expressions

### 6.1 Compile-Time Constant Expressions

EXRAIL does not have general-purpose runtime expressions. Arithmetic is limited to **compile-time constant folding** via the C++ compiler.

Any numeric parameter can use C++ constant expressions:

```cpp
SPEED(20 + 10)          // → SPEED(30)
DELAY(5 * 1000)         // → DELAY(5000)
IF(PLATFORM + 3)        // alias with compile-time offset
```

### 6.2 Supported Operators

All C++ compile-time operators are available (from the C++ constant expression evaluator):

| Operator | Description | Example |
|----------|-------------|---------|
| `+` | Addition | `PLATFORM + 1` |
| `-` | Subtraction | `SPEED_MAX - 10` |
| `*` | Multiplication | `5 * 1000` |
| `/` | Integer division | `TIMEOUT / 100` |
| `%` | Modulo | `(counter % 10)` |
| `>>` | Right shift | `(value >> 8)` |
| `<<` | Left shift | `(1 << 3)` |
| `&` | Bitwise AND | `(flags & 0xFF)` |
| `\|` | Bitwise OR | `(a \| b)` |
| `~` | Bitwise NOT | `~mask` |
| `!` | Logical NOT | `!flag` |
| `?:` | Ternary | `(cond ? A : B)` |

### 6.3 Runtime Conditions (via Opcodes)

Runtime conditional logic is expressed through dedicated opcodes, NOT general expressions:

| Category | Opcodes |
|----------|---------|
| Sensor state | `IF(vpin)`, `IFNOT(vpin)` |
| Turnout state | `IFCLOSED`, `IFTHROWN` |
| Signal aspect | `IFRED`, `IFAMBER`, `IFGREEN` |
| Analog comparison | `IFGTE(vpin, value)`, `IFLT(vpin, value)`, `IFRE(vpin, value)` |
| Block state | `IFRESERVE(block_id)` |
| Timeout | `IFTIMEOUT` |
| Random | `IFRANDOM(percent)` |
| Stash state | `IFSTASH`, `IFSTASHED_HERE` |
| Loco match | `IFLOCO(id1, id2, ...)` |
| Bitmap | `IFBITMAP_ALL(vpin, mask)`, `IFBITMAP_ANY(vpin, mask)` |
| Route state | `IFROUTE_ACTIVE`, `IFROUTE_INACTIVE`, etc. |
| Turntable | `IFTTPOSITION(tt_id, pos)` |
| Multi-sensor | `IF_ALL(vpin...)`, `IF_ANY(vpin...)` |

### 6.4 Operator Precedence

Standard C++ precedence applies (since expressions are evaluated by the C++ compiler):

| Precedence | Operators | Associativity |
|------------|-----------|---------------|
| 1 (highest) | `~` `!` | Right-to-left |
| 2 | `*` `/` `%` | Left-to-right |
| 3 | `+` `-` | Left-to-right |
| 4 | `<<` `>>` | Left-to-right |
| 5 | `<` `<=` `>` `>=` | Left-to-right |
| 6 | `==` `!=` | Left-to-right |
| 7 | `&` | Left-to-right |
| 8 | `^` | Left-to-right |
| 9 | `\|` | Left-to-right |
| 10 | `&&` | Left-to-right |
| 11 | `\|\|` | Left-to-right |
| 12 (lowest) | `?:` | Right-to-left |

Use parentheses for clarity. **No runtime arithmetic exists** — all `+`, `-`, etc. are resolved by the C++ compiler before bytecode generation.

### 6.5 Value Lists

Certain commands accept variable-length value lists:

```cpp
IFLOCO(3, 5, 1002, 5050)       // match any of these loco addresses
RANDOM_CALL(10, 20, 30)          // pick randomly from these sequences
IF_ALL(12, 15, 18)               // all these VPINs active
IF_ANY(12, 15, 18)               // any of these VPINs active
```

These are encoded as multiple `OPCODE_PAD` operands following the primary operand.

---

## 7. Statements & Control Flow

### 7.1 Sequential Execution

Commands within a sequence execute in order, top to bottom. Each command is an opcode in the `RouteCode[]` byte array. The instruction pointer advances by 3 bytes per opcode.

### 7.2 IF/ELSE/ENDIF

```cpp
IF(vpin)
    // executes if sensor/latch is active
ELSE
    // executes if sensor/latch is inactive
ENDIF

IFNOT(vpin)
    // executes if sensor/latch is inactive
ELSE
    // executes if sensor/latch is active
ENDIF
```

**Nesting:** IF blocks can be nested. `skipIfBlock()` tracks nesting level by counting opcodes `> IF_TYPE_OPCODES`.

**Execution model:** When the IF condition is false, `skipIf=true` is set. On the next `SKIPOP`, `skipIfBlock()` scans forward:
- Skips to `ELSE` when `nest == 1`, then sets `skipIf=true` again
- Skips to `ENDIF` when `skipIf` is still true
- Errors with "missing ENDIF" if `OPCODE_ENDEXRAIL` is hit

### 7.3 Compound IF Conditions

All use the same IF/ELSE/ENDIF structure:

```cpp
IFCLOSED(5)
    THROW(1)
ENDIF

IFGTE(analog_pin, 500)
    SET(output)
ENDIF

IFRESERVE(my_block)
    FWD(50)
    AT(sensor_1)
    FREE(my_block)
ENDIF
```

### 7.4 IFRESERVE — Test-and-Set (Side Effect!)

**CRITICAL:** `IFRESERVE` is NOT a pure test. It has **test-and-set semantics**:
```cpp
// Implementation (EXRAIL2.cpp):
if (!getFlag(operand, SECTION_FLAG))
    setFlag(operand, SECTION_FLAG);  // reserves it!
else
    skipIf = true;                   // skip if already reserved
```

The IF body executes only when the reservation succeeds. If already reserved, the block is skipped. Contrast with `RESERVE` which is **blocking** (busy-waits with estop).

### 7.5 Blocking Waits

Blocking waits pause the current task until a condition is met:

```cpp
AT(42)              // wait for sensor 42 to activate
AFTER(42)           // wait for sensor 42 to activate, then release for 500ms
AFTER(42, 200)      // wait for sensor 42 to activate, then release for 200ms
ATTIMEOUT(42, 5000) // wait for sensor 42 with 5-second timeout
ATGTE(pin, 300)     // wait for analog pin >= 300
ATLT(pin, 100)      // wait for analog pin < 100
WAIT_WHILE_RED(3)   // stop loco, wait until signal 3 is not red
WAITFORTT(1)        // wait for turntable to finish moving
AFTEROVERLOAD(MAIN) // wait for track overload to clear
```

**Implementation:** Blocking waits use `delayMe(time)` which sets `delayStart` and `delayTime`. On subsequent `loop2()` calls, the time check at the top (line 540) returns early if time hasn't elapsed, keeping the PC unchanged. The opcode re-executes until the condition is met (or timeout fires).

**ATTIMEOUT** is split into two internal opcodes:
```cpp
// Macro expands to:
OPCODE_ATTIMEOUT1, 0, 0,   // phase 1: record timeoutStart = millis()
OPCODE_ATTIMEOUT2, V(id), OPCODE_PAD, V(timeout/100),  // phase 2: poll
```
Phase 1 records the start time. Phase 2 polls the sensor and checks elapsed time. The timeout operand is divided by 100 before encoding.

**IFTIMEOUT** must follow ATTIMEOUT to check if it timed out:
```cpp
ATTIMEOUT(42, 5000)
IFTIMEOUT
    // handle timeout case
ENDIF
```

### 7.6 AFTER Semantics

`AFTER` is **not** a standalone wait. The macro emits both `OPCODE_AT` AND `OPCODE_AFTER`:
```cpp
#define AFTER(sensor_id, timer...) \
    OPCODE_AT, V(sensor_id), \
    OPCODE_AFTER, V(sensor_id), OPCODE_PAD, V(#timer[0] ? timer+0 : 500),
```

The `AT` phase waits for sensor activation. The `AFTER` phase then waits for the sensor to **remain released** for the debounce period. This is an "AT + debounce" compound operation.

### 7.7 WHILE / FOLLOW Loop

EXRAIL has **no explicit loop keyword**. Loops are constructed by jumping back to the start:

```cpp
SEQUENCE(2)
    IF(sensor_entry)
        FWD(50)
    ENDIF
    IF(sensor_exit)
        STOP
    ENDIF
    FOLLOW(2)     // jump back — infinite loop
```

`FOLLOW(id)` is a **true GOTO** — it replaces the current task's progCounter. No return address is saved.

### 7.8 FOLLOW (GOTO)

```cpp
FOLLOW(sequence_id)     // unconditional branch — jump to sequence
```

The current task continues execution from the target sequence's first opcode. This is NOT a subroutine call — no return address is saved. The only way to return is if the target also contains a `FOLLOW` back.

### 7.9 CALL / RETURN

```cpp
CALL(subroutine_id)     // call another sequence, save return address
RETURN                   // return to caller
```

- CALL pushes `progCounter + 3` onto `callStack[]` and jumps to the target sequence
- RETURN pops the stack and resumes the caller
- Nested up to **MAX_STACK_DEPTH = 4** levels
- Stack overflow kills the task with "CALL stack" error
- RETURN from empty stack kills with "RETURN stack" error
- If the called sequence executes `DONE` instead of `RETURN`, the entire task terminates

### 7.10 RANDOM_CALL / RANDOM_FOLLOW

```cpp
RANDOM_CALL(seq1, seq2, seq3)
RANDOM_FOLLOW(seq1, seq2, seq3)
```

Randomly selects one sequence from the argument list. Uses `millis() % count` for randomness (not cryptographically random; predictable based on system uptime).

### 7.11 START / Task Spawn

```cpp
START(seq_id)           // create new task at sequence (no loco)
START_SHARED(seq_id)    // create new task sharing current loco
START_SEND(seq_id)      // create new task, give it current loco, current loses it
SENDLOCO(cab, seq_id)   // create new task with specific cab address
```

These create a new `RMFT2` task that runs concurrently. The original task continues immediately.

### 7.12 Timing

```cpp
DELAY(5000)             // wait 5 seconds
DELAYMINS(2)            // wait 2 minutes
DELAYRANDOM(500, 2000)  // wait random 0.5-2 seconds
```

All delays are non-blocking at the system level (using `delayMe()` with millis()). The task yields to other tasks during the delay.

### 7.13 PAUSE / RESUME

```cpp
PAUSE       // emergency stop all locos, pause this task only
RESUME      // restore all loco speeds, resume normal operation
```

When paused, only the pausing task (or nobody) gets service. All other tasks' locos are stopped.

### 7.14 DONE / ENDTASK

```cpp
DONE        // terminate current sequence/task
ENDTASK     // terminate current task (alias for same opcode)
```

Both expand to `OPCODE_ENDTASK, 0, 0,` which kills the task. The destructor estops the loco (unless the task is an event handler with `onEventStartPosition != -1`).

### 7.15 ABORT / KILLALL

```cpp
KILLALL     // kill ALL running tasks (including blink tasks)
```

### 7.16 WAIT

```cpp
WAITFOR(vpin)    // wait for HAL device to finish (servo/I2C busy check)
```

**Important:** `WAITFOR` is servo/I2C-device-specific. It calls `IODevice::isBusy()`, not a digital pin read. The documentation implying it waits for "pin state" is misleading for non-servo/I2C devices.

---

## 8. Procedures / Functions

### 8.1 Sequence as Subroutine

EXRAIL's primary procedural mechanism is the sequence as subroutine:

```cpp
ROUTE(1, "Main route")
    CALL(911)
    THROW(1)
DONE

SEQUENCE(911)
    SERVO(123, 100, Slow)
    DELAYRANDOM(5000, 10000)
RETURN
```

**Rules:**
- Any sequence (SEQUENCE/ROUTE/AUTOMATION) can be CALL'd
- CALL saves return address on callStack (max 4 levels)
- The called sequence must end with `RETURN` to go back; `DONE` terminates the entire task
- `FOLLOW` is NOT a call — no return address saved

### 8.2 C Preprocessor Macros as Functions

The `#define` directive provides text-substitution "functions":

```cpp
#define FLIPFLOP(led) \
    BLINK(led, 500, 500) \
    DELAY(500) \
    BLINK(led + 1, 500, 500)

ONBUTTON(30)
    FLIPFLOP(32)     // expands to BLINK(32,500,500) DELAY(500) BLINK(33,500,500)
    DELAY(4000)
DONE
```

**Macro limitations:**
- Must be a single logical line (use `\` for continuation)
- Defined before use (C preprocessor rule)
- Parameters are text-substituted — no type checking
- Macros can expand to any EXRAIL constructs including entire event handlers

### 8.3 The LIST Feature

The `LIST` macro (if available) allows defining parameter lists. Not widely documented but present in the source.

### 8.4 RETURN Variants

There is only one `RETURN` — it pops the call stack and jumps back to the saved address. If the call stack is empty, it kills the task with "RETURN stack" error.

### 8.5 STEALTH — Raw C++ Embedding

`STEALTH` allows embedding arbitrary C++ code inside EXRAIL scripts:

```cpp
STEALTH(IODevice::write(42, true); delay(100); IODevice::write(42, false);)
```

This is the ultimate "escape hatch" that completely bypasses the VM. **Implementation:**
```cpp
#define STEALTH(code...) case (__COUNTER__ - StringMacroTracker1) : {code} return;
```

`STEALTH_GLOBAL` embeds code in the global scope (Pass 1g), executed once at startup.

---

## 9. Built-in Commands

### 9.1 Turnouts & Servos

| Command | Syntax | Parameters | Behavior | DCC Output |
|---------|--------|------------|----------|------------|
| `THROW` | `THROW(id)` | turnout_id | Throws turnout (diverts) | `Turnout::setClosed(id, false)` |
| `CLOSE` | `CLOSE(id)` | turnout_id | Closes turnout (straight) | `Turnout::setClosed(id, true)` |
| `TOGGLE_TURNOUT` | `TOGGLE_TURNOUT(id)` | turnout_id | Toggles turnout state | `setClosed(!isThrown)` |
| `TURNOUT` | `TURNOUT(id,addr,sub[,desc\|HIDDEN])` | id, DCC addr, subaddr, desc | Define DCC accessory turnout | Creates `DCCTurnout` |
| `TURNOUTL` | `TURNOUTL(id,lin_addr[,desc\|HIDDEN])` | id, linear_addr, desc | Define DCC turnout (linear addr) | Creates `DCCTurnout` with linear address |
| `PIN_TURNOUT` | `PIN_TURNOUT(id,vpin[,desc\|HIDDEN])` | id, vpin, desc | Define pin-operated turnout | Creates `VpinTurnout` |
| `SERVO_TURNOUT` | `SERVO_TURNOUT(id,vpin,a1,a2,prof[,desc\|HIDDEN])` | id, vpin, angle1, angle2, profile, desc | Define servo turnout | Creates `ServoTurnout` |
| `VIRTUAL_TURNOUT` | `VIRTUAL_TURNOUT(id[,desc\|HIDDEN])` | id, desc | Virtual turnout (no hardware) | Creates `VpinTurnout` with VPIN=0 |
| `CONFIGURE_SERVO` | `CONFIGURE_SERVO(vpin,a1,a2,prof)` | vpin, angle1, angle2, profile | Configure servo parameters | Configures PCA9685 servo |

**Servo profiles:** `Instant`, `Fast`, `Medium`, `Slow`, `Bounce`

**Hidden turnouts:** Turnouts with `HIDDEN` instead of description string are hidden from throttle UIs.

### 9.2 Sensors

| Command | Syntax | Parameters | Behavior |
|---------|--------|------------|----------|
| `SENSOR` | (procedurally in begin()) | — | Sensor definitions are embedded in the bytecode and processed at startup |
| `SENSORSON` | (global command) | — | Enable all EXRAIL sensors |
| `SENSORSOFF` | (global command) | — | Disable all EXRAIL sensors |
| `PINSENSOR` | (via PIN_TURNOUT mechanism) | — | Pin-based sensor |

Sensors are polled by `EXRAILSensor::checkAll()` in each `loop()` cycle. Debounce is configurable per sensor with `minReadCount` and `cycleInterval`.

### 9.3 Signals

| Command | Syntax | Parameters | Behavior |
|---------|--------|------------|----------|
| `RED` | `RED(id)` | signal_id | Set signal to red aspect |
| `AMBER` | `AMBER(id)` | signal_id | Set signal to amber aspect |
| `GREEN` | `GREEN(id)` | signal_id | Set signal to green aspect |
| `SIGNAL` | `SIGNAL(r,a,g)` | redpin, amberpin, greenpin | 3-pin LED signal (LOW=on) |
| `SIGNALH` | `SIGNALH(r,a,g)` | redpin, amberpin, greenpin | 3-pin LED signal (HIGH=on) |
| `VIRTUAL_SIGNAL` | `VIRTUAL_SIGNAL(id)` | signal_id | Software-only signal |
| `DCC_SIGNAL` | `DCC_SIGNAL(id,addr,sub)` | id, DCC addr, subaddr | DCC accessory signal |
| `DCCX_SIGNAL` | `DCCX_SIGNAL(id,r,a,g)` | id, redAsp, amberAsp, greenAsp | DCC extended signal (aspect-based) |
| `SERVO_SIGNAL` | `SERVO_SIGNAL(vpin,r,a,g)` | vpin, redPos, amberPos, greenPos | Servo semaphore signal (no separate id — see below) |
| `NEOPIXEL_SIGNAL` | `NEOPIXEL_SIGNAL(id,rc,ac,gc)` | id, redCol, amberCol, greenCol | Neopixel signal |
| `ASPECT` | `ASPECT(addr,value)` | addr (<<5\|value) | Send DCC extended accessory aspect |
| `WAIT_WHILE_RED` | `WAIT_WHILE_RED(id)` | signal_id | Stop loco, wait until signal is not red |

**Signal implementation details:**
- `SIGNAL()` ID is actually the red pin number (not a user-assigned ID)
- `SERVO_SIGNAL()` has the same rule: there is no separate `signal_id` parameter — the ID used in
  `RED`/`AMBER`/`GREEN`/`IFRED`/etc. is the `vpin` argument itself (verified against dcc-ex.com/exrail; an
  earlier draft of this doc's §2.2 grammar incorrectly listed a 5-param form with a distinct `signal_id`).
  This matches the Rail compiler's `codegen/lower/device.rs`, which sets
  `id = SignalId::new_checked(vpin.get())` for both `Signal` and `ServoSignal` device kinds — confirmed correct,
  not a codegen bug.
- `DCC_SIGNAL`, `DCCX_SIGNAL`, and `NEOPIXEL_SIGNAL` DO take a genuine separate `signal_id`/`Address` parameter —
  only the pin-driven signal kinds (`SIGNAL`, `SIGNALH`, `SERVO_SIGNAL`) collapse ID and pin.
- `SIGNAL` uses LOW = active; `SIGNALH` uses HIGH = active
- Synthesized amber: if `amberpin == 0`, both red and green pins light simultaneously
- Neopixel signals take 2 slots in `SignalDefinitions[]` (RG + B split)
- Signal state is tracked in `flags[signal_slot_index]` using `SIGNAL_MASK`, NOT the signal VPIN

### 9.4 Routes

| Command | Syntax | Parameters | Behavior |
|---------|--------|------------|----------|
| `ROUTE` | `ROUTE(id,"desc")` | id, description | Define route (visible to throttles as button) |
| `SETROUTE` | (same as ROUTE) | — | Alias for ROUTE |
| `ROUTE_ACTIVE` | `ROUTE_ACTIVE(id)` | id | Make route active/visible |
| `ROUTE_INACTIVE` | `ROUTE_INACTIVE(id)` | id | Make route inactive (greyed) |
| `ROUTE_HIDDEN` | `ROUTE_HIDDEN(id)` | id | Hide route from throttles |
| `ROUTE_DISABLED` | `ROUTE_DISABLED(id)` | id | Disable route |
| `ROUTE_CAPTION` | `ROUTE_CAPTION(id,"txt")` | id, text | Change route button caption |

Routes are sequences visible to throttles. `ROUTE_CAPTION` uses the `PRINT` mechanism internally (fragile — depends on case ordering in `printMessage()`).

### 9.5 Locos

| Command | Syntax | Parameters | DCC Output |
|---------|--------|------------|------------|
| `FWD` | `FWD(speed)` | 0-127 | `DCC::setThrottle(loco, speed, !invert)` |
| `REV` | `REV(speed)` | 0-127 | `DCC::setThrottle(loco, speed, invert)` |
| `SPEED` | `SPEED(speed)` | 0-127 | `DCC::setThrottle(loco, speed, current_dir)` |
| `STOP` | `STOP` | — | `SPEED(0)` |
| `ESTOP` | `ESTOP` | — | `SPEED(1)` |
| `ESTOPALL` | `ESTOPALL` | — | `DCC::estopAll()` |
| `SETLOCO` | `SETLOCO(id)` | DCC address | Sets current task's loco field |
| `SENDLOCO` | `SENDLOCO(cab,seq)` | address, seq_id | Creates new task with cab at seq |
| `FORGET` | `FORGET` | — | `DCC::forgetLoco()` |
| `FON` | `FON(func)` | 0-28 | `DCC::setFn(loco, func, true)` |
| `FOFF` | `FOFF(func)` | 0-28 | `DCC::setFn(loco, func, false)` |
| `FTOGGLE` | `FTOGGLE(func)` | 0-28 | `DCC::setFn(loco, func, toggle)` |
| `WHISTLE` | (same as FON(2)) | — | Alias for function 2 |
| `MOMENTUM` | `MOMENTUM(a,d)` | accel, decel | Sets DCC momentum CVs |
| `SPEEDUP` | `SPEEDUP(n)` | 0-127 | Increases speed by n (skips estop) |
| `SLOWDOWN` | `SLOWDOWN(n)` | 0-127 | Decreases speed by n (min 0) |
| `SPEED_REL` | `SPEED_REL(pct)` | 1-500 | `(speed * pct) / 100` |
| `INVERT_DIRECTION` | `INVERT_DIRECTION` | — | Toggles invert flag |
| `SAVE_SPEED` | `SAVE_SPEED` | — | Saves speed for restore |
| `RESTORE_SPEED` | `RESTORE_SPEED` | — | Restores saved speed |
| `XFWD` | `XFWD(cab,speed)` | cab, speed | Remote loco forward |
| `XREV` | `XREV(cab,speed)` | cab, speed | Remote loco reverse |
| `XFON` | `XFON(cab,func)` | cab, func | Remote loco function on |
| `XFOFF` | `XFOFF(cab,func)` | cab, func | Remote loco function off |
| `XFTOGGLE` | `XFTOGGLE(cab,func)` | cab, func | Remote loco function toggle |
| `XSAVE_SPEED` | `XSAVE_SPEED(cab)` | cab | Save remote loco speed |
| `XRESTORE_SPEED` | `XRESTORE_SPEED(cab)` | cab | Restore remote loco speed |

**DRIVE** opcode exists but is **non-functional** (`EXRAIL2.cpp:989-993`, comment: "Non functional but reserved").

### 9.6 Outputs

| Command | Syntax | Parameters | Behavior |
|---------|--------|------------|----------|
| `SET` | `SET(vpin[,count])` | vpin, [count] | Set vpin(s) HIGH. Kills blink on range. |
| `RESET` | `RESET(vpin[,count])` | vpin, [count] | Set vpin(s) LOW. Kills blink on range. |
| `OUTPUTON` | (same as SET) | — | Alias |
| `OUTPUTOFF` | (same as RESET) | — | Alias |
| `BLINK` | `BLINK(vpin,on,off)` | vpin, onMs, offMs | Blink output at interval. Creates separate task. |
| `FADE` | `FADE(vpin,val,ms)` | vpin, value, ms | Fade output (PWM) via SERVO mechanism |

**SET/RESET range:** `SET(4, 3)` sets VPINs 4, 5, 6 HIGH. This is **not documented** in the command reference.

**BLINK** creates a dedicated `RMFT2` task that toggles the pin. Cannot be stopped from EXRAIL except by SET/RESET on the same pin (which calls `killBlinkOnVpin()`).

### 9.7 Display

| Command | Syntax | Parameters | Behavior |
|---------|--------|------------|----------|
| `LCD` | `LCD(row,msg)` | row, text | Display on LCD (maps to PRINT internally) |
| `OLED` | (same as LCD) | — | Alias |
| `DISPLAY` | `DISPLAY(disp,row,msg)` | display, row, text | Display on specific screen |
| `DISPLAYCLEAR` | `DISPLAYCLEAR` | — | Clear display |

All display commands route through `printMessage()` → `thrungeString()`, which dispatches to the appropriate output device based on the THRUNGE mode.

### 9.8 Timing

| Command | Syntax | Parameters | Behavior |
|---------|--------|------------|----------|
| `AFTER` | `AFTER(vpin[,ms])` | vpin, [debounce=500ms] | Wait for sensor + release for debounce period |
| `AT` | `AT(vpin)` | vpin | Wait for sensor activation (polls every 50ms) |
| `EVERY` | (use ONCLOCKMINS) | — | Periodic trigger via clock system |
| `TIMEOUT` | `ATTIMEOUT(vpin,ms)` | vpin, timeout | Wait with timeout |
| `IFTIMEOUT` | `IFTIMEOUT` | — | Check if ATTIMEOUT timed out |
| `CANCEL` | (no direct cancel) | — | No built-in cancel mechanism |
| `DELAY` | `DELAY(ms)` | ms | Wait milliseconds (or centiseconds if >= 30000) |

### 9.9 Diagnostics

| Command | Syntax | Parameters | Behavior |
|---------|--------|------------|----------|
| `DIAG` | `DIAG(msg)` | text | Send diagnostic message |
| `PRINT` | `PRINT(msg)` | text | Send to all serial connections |
| `PRINTF` | (use PRINT) | — | Formatted print (via THRUNGE mechanism) |
| `digitalWrite` | (use SET/RESET) | — | Direct Arduino pin write |

### 9.10 Power / System

| Command | Syntax | Parameters | Behavior |
|---------|--------|------------|----------|
| `POWERON` | `POWERON` | — | Main track power on, unjoin prog track |
| `POWEROFF` | `POWEROFF` | — | Main track power off, unjoin prog track |
| `POWER` | (same as POWERON) | — | Alias |
| `RESET` | `RESET(vpin)` | vpin | Set output LOW (same as OUTPUTOFF) |
| `NOTHING` | `NOTHING` | — | No-op (useful as placeholder) |
| `SET_POWER` | `SET_POWER(track,on)` | track, 0/1 | Per-track power control |
| `SET_TRACK` | `SET_TRACK(track,mode)` | track, mode | Set track mode (MAIN/PROG/JOIN) |
| `SETFREQ` | `SETFREQ(freq)` | freq | Set DC track frequency |

### 9.11 Analog

| Command | Syntax | Parameters | Behavior |
|---------|--------|------------|----------|
| `ADC` | (via ATGTE/ATLT/IFGTE/IFLT) | — | Analog sensor read via comparison opcodes |
| `ADCSCALE` | (not a standard EXRAIL command) | — | Scaling is done in IODevice HAL |
| `SET` | `SET(vpin,value)` | vpin, value | Analog write via HAL writeAnalogue |

### 9.12 I2C

| Command | Syntax | Parameters | Behavior |
|---------|--------|------------|----------|
| `I2C_GET` | (via IODevice) | — | I2C read through HAL |
| `I2C_SET` | (via IODevice) | — | I2C write through HAL |
| `I2C_WRITE` | (via IODevice) | — | I2C write through HAL |
| `I2C_READ` | (via IODevice) | — | I2C read through HAL |

I2C devices are accessed transparently through the VPIN system. The `IODevice` abstraction dispatches to the correct driver based on VPIN range.

### 9.13 Extension / Misc

| Command | Syntax | Parameters | Behavior |
|---------|--------|------------|----------|
| `PPM` | `PPM(vpin,ch,value)` | vpin, channel, value | PPM signal output |
| `ONEXRAILCOMMAND` | (see event handlers) | — | Trigger on EXRAIL command |
| `STEALTH` | `STEALTH(code...)` | C++ code | Embed arbitrary C++ |
| `STEALTH_GLOBAL` | `STEALTH_GLOBAL(code...)` | C++ code | Embed C++ in global scope |
| `ZTEST` | `ZTEST(cmd,code)` | command, test code | Built-in test framework |
| `ZTEST2` | `ZTEST2(cmd,reply)` | command, expected reply | Test with reply check |
| `ZTEST3` | `ZTEST3(cmd,reply,code)` | command, reply, test code | Test with reply + code |

---

## 10. EXRAIL to DCC Binding

### 10.1 Turnout Addresses

EXRAIL turnouts map to DCC accessory decoder addresses:

| Definition | DCC Mapping |
|------------|-------------|
| `TURNOUT(id, addr, subaddr)` | DCC accessory address `addr`, sub-address `subaddr` (0-3) |
| `TURNOUTL(id, linear_addr)` | DCC linear accessory address |
| `PIN_TURNOUT(id, vpin)` | Direct GPIO — no DCC packet |
| `SERVO_TURNOUT(id, vpin, ...)` | Servo via PCA9685 — no DCC packet |
| `VIRTUAL_TURNOUT(id)` | Software only — no DCC packet |

DCC accessory address calculation:
- Short address: `(addr - 1) * 4 + subaddr` (1-based turnout number)
- Long address: via `TURNOUTL` with linear addressing

### 10.2 Sensor Numbers

| Type | ID Range | Hardware |
|------|----------|----------|
| Direct pin sensor | 0-32767 | Arduino GPIO or I2C expander |
| JMRI sensor | (via JMRI_SENSOR macro) | JMRI feedback |

Sensors are polled via `IODevice::read(vpin)` and debounced by `EXRAILSensor`.

### 10.3 Loco Addresses

DCC loco addresses:
- Short addresses: 1-127
- Long addresses: 128-9999
- Address encoding: `DCC::setThrottle(loco, speed, direction)` where `loco` is the DCC address

The SETLOCO opcode sets `task->loco = operand` where operand is the literal DCC address.

### 10.4 Function Numbers

DCC functions 0-28:
- F0: Headlight (typically)
- F1-F12: Standard functions
- F13-F28: Extended functions (NMRA)

### 10.5 Accessory Decoder Control

DCC accessory packets:
- Short: address (1-511) + sub-address (0-3) + activate/deactivate
- Long: extended accessory format with aspect value

Encoding in EXRAIL:
```cpp
// ACTIVATE/DEACTIVATE:
OPCODE_DCCACTIVATE, V(addr<<3 | subaddr<<1 | active),

// ASPECT:
OPCODE_ASPECT, V(addr<<5 | aspect_value),
```

### 10.6 Signal Aspects

Signal aspects map to DCC extended accessory values. The three standard aspects are:
- RED (stop)
- AMBER (caution)
- GREEN (clear)

For DCCX_SIGNAL, each aspect is user-assigned to a specific DCC value.

---

## 11. Runtime Model

### 11.1 Bytecode Virtual Machine

**Instruction format:** Every instruction is exactly 3 bytes:
```
Byte 0: OPCODE (byte)
Byte 1: Operand LSB
Byte 2: Operand MSB
```

The `V(val)` macro packs int16 as LSB/MSB:
```cpp
#define V(val) (byte)(((int16_t)(val))&0x00FF), (byte)(((int16_t)(val)>>8)&0x00FF)
```

**Multi-operand instructions** use `OPCODE_PAD` for subsequent parameters:
```
OPCODE_SERVO, V(vpin),        // operand 0: vpin
OPCODE_PAD, V(position),      // operand 1: position
OPCODE_PAD, V(profile),       // operand 2: profile
OPCODE_PAD, V(duration),      // operand 3: duration
```

`getOperand(n)` reads at offset `progCounter + 1 + (n * 3)`.

**Instruction pointer:** `progCounter` is a byte offset into `RouteCode[]`. `SKIPOP` advances by 3.

### 11.2 Opcode Table (~115 opcodes)

Complete opcode enum from `EXRAIL2.h`:

| Category | Opcodes |
|----------|---------|
| **Definitions** | `ROUTE`, `AUTOMATION`, `SEQUENCE`, `TURNOUT`, `SERVOTURNOUT`, `PINTURNOUT`, `DCCTURNTABLE`, `EXTTTURNTABLE`, `TTADDPOSITION`, `SIGNAL`, `SIGNALH`, `DCC_SIGNAL`, `DCCX_SIGNAL`, `SERVO_SIGNAL`, `NEOPIXEL_SIGNAL`, `VIRTUAL_SIGNAL`, `ROSTER`, `LCC`, `LCCX`, `ACON`, `ACOF`, `STEALTH_GLOBAL` |
| **Turnout** | `THROW`, `CLOSE`, `TOGGLE_TURNOUT` |
| **Loco** | `FWD`, `REV`, `SPEED`, `SPEEDUP`, `SLOWDOWN`, `SPEED_REL`, `MOMENTUM`, `INVERT_DIRECTION`, `ESTOPALL`, `FORGET`, `CONSIST` |
| **Function** | `FON`, `FOFF`, `FTOGGLE`, `XFON`, `XFOFF`, `XFTOGGLE`, `XFWD`, `XREV` |
| **Speed Save** | `SAVE_SPEED`, `RESTORE_SPEED`, `XSAVE_SPEED`, `XRESTORE_SPEED` |
| **Signal** | `RED`, `GREEN`, `AMBER`, `DRIVE`, `WAIT_WHILE_RED`, `ASPECT`, `DCCACTIVATE` |
| **Output** | `SET`, `RESET`, `BLINK`, `SERVO`, `NEOPIXEL`, `ANOUT`, `FADE`, `BITMAP_AND`, `BITMAP_OR`, `BITMAP_XOR`, `BITMAP_INC`, `BITMAP_DEC` |
| **Sensor Wait** | `AT`, `ATGTE`, `ATLT`, `AFTER`, `AFTEROVERLOAD`, `ATTIMEOUT1`, `ATTIMEOUT2` |
| **Timing** | `DELAY`, `DELAYMINS`, `DELAYMS`, `RANDWAIT` |
| **Flow** | `IF`, `IFNOT`, `IFGTE`, `IFLT`, `IFRANDOM`, `IFRED`, `IFAMBER`, `IFGREEN`, `IFCLOSED`, `IFTHROWN`, `IFLOCO`, `IFSTASH`, `IFSTASHED_HERE`, `IFTIMEOUT`, `IFRESERVE`, `IFRE`, `IFBITMAP_ALL`, `IFBITMAP_ANY`, `IFROUTE_ACTIVE`, `IFROUTE_INACTIVE`, `IFROUTE_HIDDEN`, `IFROUTE_DISABLED`, `IFTTPOSITION`, `IF_ALL`, `IF_ANY`, `ELSE`, `ENDIF` |
| **Subroutine** | `FOLLOW`, `CALL`, `RETURN`, `RANDOM_FOLLOW`, `RANDOM_CALL` |
| **Task** | `START`, `START_SHARED`, `START_SEND`, `SENDLOCO`, `SETLOCO`, `SETFREQ`, `ENDTASK`, `KILLALL`, `PAUSE`, `RESUME`, `AUTOSTART` |
| **Section** | `RESERVE`, `FREE`, `FREEALL`, `LATCH`, `UNLATCH` |
| **Stash** | `STASH`, `CLEAR_STASH`, `CLEAR_ALL_STASH`, `CLEAR_ANY_STASH`, `PICKUP_STASH` |
| **Power** | `POWERON`, `POWEROFF`, `SET_POWER`, `SET_TRACK`, `JOIN`, `UNJOIN` |
| **Programming** | `POM`, `XPOM`, `READ_LOCO1`, `READ_LOCO2` |
| **Event** | `ONCLOSE`, `ONTHROW`, `ONACTIVATE`, `ONDEACTIVATE`, `ONRED`, `ONAMBER`, `ONGREEN`, `ONCHANGE`, `ONTIME`, `ONCLOCKTIME`, `ONROTATE`, `ONOVERLOAD`, `ONBLOCKENTER`, `ONBLOCKEXIT`, `ONRAILSYNCON`, `ONRAILSYNCOFF`, `ONLCC`, `ONACON`, `ONACOF`, `ONBUTTON`, `ONSENSOR`, `ONBITMAP` |
| **Output** | `PRINT`, `BROADCAST`, `PARSE`, `SERIAL1`-`SERIAL6`, `MESSAGE`, `WITHROTTLE`, `LCN`, `LCD`, `SCREEN` |
| **Other** | `PAD`, `ENDEXRAIL`, `STEALTH` |

### 11.3 Storage

The compiled bytecode is stored in `RouteCode[]` — a `const` byte array in **PROGMEM** (Flash memory):

```cpp
const HIGHFLASH3 byte RMFT2::RouteCode[] = {
    OPCODE_ROUTE, V(100),
    OPCODE_SET, V(42), OPCODE_PAD, V(1),
    OPCODE_DELAYMS, V(500),
    OPCODE_ENDTASK, 0, 0,
    OPCODE_ENDEXRAIL, 0, 0
};
```

- On AVR: stored in far PROGMEM beyond 64KB (`HIGHFLASH3`/`GETHIGHFLASH`)
- On 32-bit (ESP32, STM32): just `const`
- Terminated by `OPCODE_ENDEXRAIL`

### 11.4 Cooperative Round-Robin Task Scheduler

**Execution model:**
```
Arduino loop():
  1. EXRAILSensor::checkAll()          — poll debounced sensors (if FEATURE_SENSOR)
  2. loopTask = loopTask->next         — advance to next task in ring
  3. loopTask->loop2()                 — execute ONE instruction
```

- **One instruction per `loop()` call, per task**
- **Non-preemptive** — a single instruction runs to completion (or yields via `delayMe()`)
- **Round-robin** — tasks are in a circular linked list
- **Non-blocking I/O** — blocking operations set `delayTime` and return early without advancing PC

### 11.5 Task Lifecycle

**Task creation** (`new RMFT2(pc, loco)`):
1. Scan `flags[]` for an unused `TASK_FLAG` bit → assign `taskId`
2. Set `TASK_FLAG` in `flags[taskId]`
3. Insert into ring (after `loopTask`)
4. Initialize: `delayTime = 0`, `stackDepth = 0`, `onEventStartPosition = -1`

**Task termination** (`DONE` / `ENDTASK` / `kill()`):
1. If `loco > 0` and NOT an event handler: estop the loco (`SPEED(1)`)
2. Clear `TASK_FLAG` in `flags[taskId]`
3. Unlink from ring
4. `delete this`

### 11.6 Event Dispatch

Events (sensor change, turnout change, clock time, etc.) are dispatched through **LookList** lookup tables:

**LookList structure:**
```cpp
class LookList {
    int16_t m_size;          // capacity
    int16_t m_loaded;        // current count
    int16_t* m_lookupArray;  // event IDs
    int16_t* m_resultArray;  // program counter offsets
    LookList* m_chain;       // overflow chain
};
```

**Event types and their LookLists:**

| Event | LookList | Triggered By |
|-------|----------|--------------|
| Turnout close | `onCloseLookup` | `Turnout::setClosed()` |
| Turnout throw | `onThrowLookup` | `Turnout::setClosed()` |
| DCC activate | `onActivateLookup` | External DCC accessory command |
| DCC deactivate | `onDeactivateLookup` | External DCC accessory command |
| Signal aspect | `onRedLookup`, etc. | `doSignal()` |
| Sensor change | `onChangeLookup` | `IODevice` change callback |
| Clock time | `onClockLookup` | FastClock timer |
| Overload | `onOverloadLookup` | TrackManager |
| Block enter/exit | `onBlockEnterLookup`, `onBlockExitLookup` | Block detection |
| Turntable rotate | `onRotateLookup` | Turntable rotation |
| RailSync | `onRailSyncOnLookup`, `onRailSyncOffLookup` | Booster signal |
| LCC | `onLCCLookup[]` | LCC adapter |

**ONSENSOR, ONBUTTON, ONBITMAP** do NOT use LookList. They create `EXRAILSensor` objects during `begin()` that poll their VPINs directly.

**Recursion prevention:** Event handlers use `startNonRecursiveTask()` which checks for existing tasks with the same `(onEventStartPosition, loco)` pair. If one exists, the duplicate event is dropped.

### 11.7 Sensor Polling and Debouncing

`EXRAILSensor` implements a state machine:
- Configurable `minReadCount` (minimum consecutive readings before triggering)
- Configurable `cycleInterval` (time between checks)
- Three types: normal (`ONSENSOR`), button (`ONBUTTON`), bitmap (`ONBITMAP`)
- State change triggers `new RMFT2(progCounter)` to start the handler

### 11.8 The RMFT2 Task System

Each task instance:

```cpp
struct RMFT2 {
    RMFT2* next;                    // Ring link
    int progCounter;                // Byte offset in RouteCode[]
    unsigned long delayStart;       // millis() when delay started
    unsigned long delayTime;        // Delay duration in ms
    union {
        unsigned long waitAfter;    // For AFTER debounce
        unsigned long timeoutStart; // For ATTIMEOUT
        VPIN blinkPin;              // Blink task's VPIN
    };
    byte taskId;                    // Index into flags[] (TASK_FLAG)
    BlinkState blinkState;          // not_blink / blink_low / blink_high / at_timeout
    uint16_t loco;                  // DCC address
    bool invert;                    // Direction invert
    byte pauseSpeed;                // Saved speed for PAUSE
    int onEventStartPosition;       // Recursion detection
    byte stackDepth;                // CALL stack depth (0-4)
    int callStack[4];               // Return addresses
};
```

### 11.9 Blink Tasks

`BLINK` creates a separate `RMFT2` task that shares the parent's progCounter (stuck on `OPCODE_BLINK` forever). Its `loop2()` enters a blink state machine:

1. `blink_low`: Set pin HIGH, `delayMe(onMs)`, switch to `blink_high`
2. `blink_high`: Set pin LOW, `delayMe(offMs)`, switch to `blink_low`

Killed by `killBlinkOnVpin()` which runs before `SET`/`RESET`/signal changes on the same VPIN.

### 11.10 Resource Limits

| Resource | Limit | Storage |
|----------|-------|---------|
| Concurrent tasks | 256 (TASK_FLAG limited) | flags[] bytes |
| CALL stack depth | 4 | callStack[4] per task |
| FLAG bytes | 256 | flags[256] |
| Sequence IDs | 0-32767 | int16 range |
| VPIN range | -32768..32767 | int16 range |
| LookList size | RAM-dependent | Heap allocated |
| Delay (ms) | ~32.7s (DELAYMS) / ~54 min (DELAY) | int16 * scale |
| Delay (minutes) | ~22 days (DELAYMINS) | int16 minutes |

---

## 12. CommandStation-EX Implementation Notes

### 12.1 The Multi-Pass C Preprocessor "Compiler"

The "EXRAIL compiler" is a set of C preprocessor macros in `EXRAILMacros.h` that includes the user's `myAutomation.h` **~20 times**, each time redefining macros to extract different information.

**Pass Pipeline:**

| Pass | What it Extracts | Data Structure |
|------|-----------------|----------------|
| 1 | ALIAS definitions | `const int` constants |
| 1g | STEALTH_GLOBAL code | Raw C++ in global scope |
| 1h | HAL device creation | `exrailHalSetup1()` function |
| 1s | CONFIGURE_SERVO, JMRI_SENSOR | `exrailHalSetup2()`, `SensorGroup` |
| 1c | Feature detection | `compileFeatures` bitmask |
| 2 | Route IDs | `routeIdList[]` |
| 2a | Automation IDs | `automationIdList[]` |
| 3 | Route descriptions | `getRouteDescription()` switch |
| 4 | PRINT/BROADCAST/SERIAL text | `printMessage()` switch (via `__COUNTER__`) |
| 5 | Turnout descriptions | `getTurnoutDescription()` switch |
| 5b | Turntable descriptions | `getTurntableDescription()` switch |
| 5c | Turntable position descriptions | `getTurntablePositionDescription()` switch |
| 6 | Roster count | `rosterNameCount` |
| 6a | Roster IDs | `rosterIdList[]` |
| 7 | Roster names | `getRosterName()` switch |
| 7b | Roster functions | `getRosterFunctions()` switch |
| 8 | Signal definitions | `SignalDefinitions[]` array |
| 9 | LCC event count | `countLCCLookup`, `onLCCLookup[]` |
| **LAST** | **RouteCode bytecode** | `RouteCode[]` — the compiled program |

Between each pass, `EXRAIL2MacroReset.h` `#undef`s all macros and re-includes `EXRAIL2MacroBase.h` for fresh stubs.

### 12.2 Bytecode Generation Pattern

Each macro in its code-generation expansion emits opcode bytes directly:

```cpp
// User writes:
THROW(42) DELAY(500) DONE

// Macro expands to (LAST pass):
OPCODE_THROW, V(42),           // 3 bytes
OPCODE_DELAYMS, V(500),         // 3 bytes
OPCODE_ENDTASK, 0, 0,           // 3 bytes
```

### 12.3 PROGMEM Storage Optimization

On AVR targets:
- `RouteCode[]` is stored in **far PROGMEM** (beyond 64KB boundary): `HIGHFLASH3`
- `GETHIGHFLASH` macro handles reading from far PROGMEM on AVR
- On 32-bit platforms (ESP32, STM32): just `const` — no special access needed
- Feature detection (`compileFeatures`) allows runtime to skip unused feature code, saving Flash

### 12.4 Compile-Time Validation (EXRAILAsserts.h)

All validation uses C++ `static_assert`:

| Check | Implementation |
|-------|----------------|
| Duplicate sequence IDs | `constexpr seqCount(id)` scans `compileTimeSequenceList[]` |
| Invalid CALL/FOLLOW target | `seqCount(id) > 0` |
| Speed range | `speed >= 0 && speed < 128` |
| Flag range | `id >= 0 && id < MAX_FLAGS` (for LATCH/UNLATCH/RESERVE/FREE) |
| Pin conflicts | `unsafePin(vpin)` checks against motor shield pins |
| ASPECT address | `address <= 2044` |
| SPEED_REL range | `percent > 0 && percent <= 500` |

**Pin conflict detection:** `unsafePin()` captures pins from `MOTOR_SHIELD_TYPE` and `PIN_BLACKLIST`, then validates SET/RESET/BLINK/SIGNAL/SIGNALH pins against them.

### 12.5 Arduino Build Integration

- `CommandStation-EX.ino` is the Arduino sketch entry point
- `EXRAIL.h` conditionally includes EXRAIL based on `#ifdef EXRAIL_ACTIVE`
- User's `myAutomation.h` sits alongside the sketch
- When compiled, `EXRAILMacros.h` includes `myAutomation.h` ~20 times
- Build system: PlatformIO (`platformio.ini`) with Arduino framework
- C++17 standard (`-std=c++17`)

### 12.6 No Dynamic Loading

EXRAIL cannot be loaded at runtime. The user must:
1. Write `myAutomation.h`
2. Recompile the firmware
3. Re-flash the microcontroller
4. Restart the CommandStation

Reason: "having myAutomation.h loaded separately at run time would require the Command Station to contain all the code necessary to read the file and interpret the contents — a significant additional code burden."

### 12.7 Feature Detection

Compile-time features are detected in Pass 1c and OR'd into `compileFeatures`:

```cpp
const byte RMFT2::compileFeatures = 0
    | FEATURE_SIGNAL    // if any SIGNAL macro used
    | FEATURE_LCC       // if any LCC macro used
    | FEATURE_ROSTER    // if any ROSTER macro used
    | FEATURE_ROUTESTATE// if any ROUTE_ACTIVE/INACTIVE/HIDDEN
    | FEATURE_BLINK     // if any BLINK used
    | FEATURE_SENSOR    // if any ONBUTTON/ONSENSOR used
    | FEATURE_BLOCK     // if any ONBLOCKENTER/EXIT used
;
```

This allows the runtime to skip feature code entirely when unused, saving Flash.

### 12.8 String Storage

Description strings (route names, turnout descriptions, roster names) are stored as PROGMEM F-strings and accessed via switch/case functions generated by Pass 3-7. Each pass builds a different switch function:

```cpp
// Pass 3 generates:
const char* getRouteDescription(int n) {
    switch(n) {
        case 1: return F("Coal Yard exit");
        case 2: return F("Main line");
    }
    return F("");
}
```

The `__COUNTER__` preprocessor built-in generates unique IDs for each string, tracked across passes via `StringMacroTracker1` and `StringMacroTracker2` sentinel values.

---

## 13. EX-Controller Integration

### 13.1 What "EX-Controller" Means

The term "EX-Controller" refers to **three distinct things**:

1. **DccExController** — discontinued ESP32-based physical hardware throttle
2. **EX-WebThrottle / EX-WebThrottle2** — official DCC-EX web-based throttle (PWA)
3. **Generic "controller"** — the DCC-EX documentation uses "controller" generically for any throttle app

### 13.2 No Plugin System Exists

- **DccExController:** No plugin system. Fixed Arduino sketch. Configuration at compile time via `#define`.
- **EX-WebThrottle:** No plugin API. 5 fixed pages. Only "dynamic" content is the Routes/Automations list from the CommandStation.
- **EX-CommandStation firmware:** HAL supports plug-in device drivers (I2C-connected), but these are compiled in at build time. No runtime plugin system.

### 13.3 The Real Integration Surface: DCC-EX Native Protocol

The DCC-EX Native Protocol is a **text-based protocol over Serial/USB/TCP**:

```
<OPCODE Param1 Param2 ... ParamX>
```

**Transport:**
- USB Serial (direct connection)
- WiFi TCP (port 2560 default)
- Ethernet TCP

**Characteristics:**
- No HTTP/REST API
- No JSON — angle-bracket framed, space-separated
- No authentication — physical/network access is the security model
- Multiple clients can connect simultaneously
- Broadcast messages sent to all clients

### 13.4 Runtime Control of EXRAIL

Once EXRAIL is baked into firmware, sequences can be controlled via the protocol:

- `<START [cab] id>` — Start an EXRAIL route/sequence
- `<KILL id>` — Kill a running sequence
- `<JS>` — List defined sequences
- `<JT>` — List defined turnouts
- `<JL>` — List locos
- `<D EXRAIL ON/OFF>` — Enable/disable diagnostics
- `</ PAUSE>` — Pause all automation
- `</ RESUME>` — Resume all automation
- `</>` — Display running task status

### 13.5 Deployment Pipeline for Rail

```mermaid
flowchart LR
    A[Rail DSL source] --> B[Rail compiler]
    B --> C[EXRAIL text]
    C --> D[myAutomation.h]
    D --> E[Arduino compile]
    E --> F[Upload firmware]
    F --> G[CommandStation restart]
```

**Key constraints:**
- EXRAIL changes always require re-flash
- No SD card or filesystem support for scripts
- No runtime loading of automation
- Arduino CLI or EX-Installer can automate the flash cycle

### 13.6 Integration Possibilities

| Approach | Feasibility | Notes |
|----------|-------------|-------|
| Rail compiles to `myAutomation.h` | **High** | Primary output; requires user re-flash |
| Rail wraps Arduino CLI | **Medium** | Automates flash from Rail CLI |
| Rail uses DCC-EX Native Protocol at runtime | **Low** | Can only start/stop existing sequences, not deploy new ones |
| Rail integrates with EX-WebThrottle | **Very Low** | No plugin API; would require fork |
| Rail integrates with JMRI | **Medium** | JMRI can send DCC-EX commands |

---

## 14. Rail Codegen Considerations

### 14.1 No Runtime Type System

EXRAIL has NO runtime type system. Everything is `int16_t`. The Rail compiler must:

- **Map Rail types to integers** — Rail booleans → 0/1, Rail enums → integer constants, Rail addresses → DCC numbers
- **Generate ALIAS definitions** for all named constants and enumerations
- **No type checking at runtime** — all validation must happen in the Rail compiler

### 14.2 Structured Control Flow Only

EXRAIL's control flow is limited to:
- `IF`/`ELSE`/`ENDIF` — conditional blocks (nestable)
- `FOLLOW` — unconditional jump (GOTO)
- `CALL`/`RETURN` — subroutine call (max 4 deep)

**No arbitrary GOTO.** Rail must compile structured control flow to:
- `if/else` → `IF`/`ELSE`/`ENDIF`
- `while` loops → `FOLLOW` back to loop start
- `for` loops → ALIAS counter + IF + FOLLOW
- `break` → `FOLLOW` to exit label
- `return` from function → `RETURN`

### 14.3 Bytecode VM Limits

Rail must respect these hard limits at compile time:

| Limit | Value | EXRAIL Enforcement |
|-------|-------|-------------------|
| FLAG system | 256 bytes (flags 0-255) | Compile-time assert for LATCH/FREE/RESERVE |
| VPIN range | -32768..32767 | int16 range; negative = inverted |
| Sequence IDs | 0-32767 | Compile-time assert for duplicate IDs |
| CALL nesting | 4 levels | Runtime kill on overflow |
| Concurrent tasks | 256 max | TASK_FLAG exhaustion risk |
| Sensor VPINs | 0-255 for flag ops | Must be < MAX_FLAGS |
| Speed range | 0-127 | Compile-time assert |
| `#define` parameters | Text-substituted | No validation |

**Key risk:** The flag system serves 4 purposes (section, latch, task, signal). A Rail program that uses many blocks, latches, tasks, and signals could exhaust the 256-byte flag array silently.

### 14.4 Memory Constraints for AVR Targets

AVR Mega 2560 constraints (the most common EXRAIL target):

| Resource | Size | Notes |
|----------|------|-------|
| RAM | 8KB | LookList tables, task instances, stack |
| Flash | 256KB | RouteCode[], switch functions, feature code |
| PROGMEM (far) | 64KB+ | RouteCode[] stored here |

**Implications:**
- Large EXRAIL scripts (many sequences, event handlers, strings) consume Flash and RAM
- Each `printMessage()` case adds Flash for the string PLUS the switch case overhead
- Each LookList allocates heap RAM at startup
- Each task instance is ~50+ bytes of RAM

### 14.5 Compile-Time Expression Evaluation Only

**No runtime arithmetic.** All `+`, `-`, `*`, `/`, `%`, `&`, `|`, `<<`, `>>` are resolved by the C++ compiler at compile time.

Rail constructs that require runtime computation must be mapped to EXRAIL idioms:
- Dynamic calculations → pre-compute at compile time or use lookup tables
- Counters → BITMAP_INC/BITMAP_DEC (limited to HAL devices)
- Runtime conditionals → use IF opcodes with sensor/state tests
- Random → use IFRANDOM/IFRANDOM_CALL (predictable, not cryptographic)

### 14.6 PROGMEM Bytecode Generation Pattern

The Rail codegen must emit EXRAIL macros that expand to opcodes. The pattern is:

```cpp
// For a Rail statement like:
//   turnout(COAL_YARD).throw()
//   delay(500)
//   done()

// Generate EXRAIL:
THROW(COAL_YARD)
DELAY(500)
DONE

// Which expands to bytecode:
OPCODE_THROW, V(COAL_YARD),
OPCODE_DELAYMS, V(500),
OPCODE_ENDTASK, 0, 0,
```

**Critical:** The `V(val)` macro expects `int16_t`. Values outside -32768..32767 will overflow. Values >= 30000 for DELAY switch to centisecond encoding.

### 14.7 The `#include` Splitting Pattern

For large Rail programs, the generated EXRAIL may exceed what can be reasonably compiled in a single pass. The standard pattern is to split across files:

```cpp
// myAutomation.h
#include "myAliases.h"
#include "myTurnouts.h"
#include "mySignals.h"
#include "myRoutes.h"
#include "myHandlers.h"
```

**Order is critical:** Aliases and definitions must precede their usage. The C preprocessor processes includes sequentially within each pass of `EXRAILMacros.h`.

### 14.8 Label Resolution — Two-Pass Requirement

EXRAIL does not have labels. All branching uses **sequence IDs** resolved at startup via `routeLookup`:

```
RouteCode[] scanned at startup → (sequence_id → programCounter) mapping
```

Rail must:
1. Track all sequence IDs during code generation
2. Generate `FOLLOW(id)`/`CALL(id)` with resolved IDs (not symbolic names)
3. Validate that all referenced sequence IDs exist

The `EXRAILAsserts.h` compile-time validation provides a safety net via `constexpr seqCount()`, but Rail should catch missing targets before emitting EXRAIL.

### 14.9 The Multi-Pass Compiler Pipeline

Rail's codegen must understand the multi-pass compilation model:

1. **Rail output is included ~20 times** by `EXRAILMacros.h`
2. **Macro redefinition per pass** — each pass redefines the same macro name to emit different data
3. **`#undef` between passes** — `EXRAIL2MacroReset.h` clears macros between passes
4. **Pass order is fixed** — ALIAS first, feature detection second, data extraction middle, bytecode last

**Rail does not need to replicate this.** Rail just generates a flat `myAutomation.h` using standard EXRAIL macro calls. The existing `EXRAILMacros.h` infrastructure handles the multi-pass compilation.

### 14.10 Output Routing via THRUNGE

`PRINT`, `SERIAL`, `BROADCAST`, `LCD`, etc. all route through Pass 4's `printMessage()` switch. The routing mode is encoded when the case is generated:

```cpp
#define THRUNGE(msg, mode) \
    case (__COUNTER__ - StringMacroTracker1): { \
        static const char HIGHFLASH thrunge[] = msg; \
        strfar = (uint32_t)GETFARPTR(thrunge); \
        tmode = mode; \
        break; \
    }
```

Rail should use the standard EXRAIL output macros and let the existing infrastructure handle routing.

### 14.11 Limitations and Gotchas for Rail

| Issue | Impact on Rail | Mitigation |
|-------|---------------|------------|
| No leading zeros | `ALIAS(X, 010)` = 8, not 10 | Strip leading zeros in codegen |
| Negative VPIN inversion | `-42` inverts sensor read | Document in Rail semantics |
| IFRESERVE test-and-set | Not a pure test | Generate IFRESERVE only when test-and-set is intended |
| AFTER = AT + debounce | AFTER is NOT standalone | Ensure AT always precedes AFTER |
| BLINK = separate task | No STOP_BLINK command | Use SET/RESET to kill blink |
| DRIVE non-functional | Cannot use DRIVE | Map to SET/analog outputs instead |
| DELAY threshold at 30000ms | Values >= 30000 lose ms precision | Generate multiple delays or use DELAYMINS |
| Signal state at slot index, not VPIN | Signal flags tracked at array position | Use SIGNAL macros, not manual flag ops |
| CALL max depth = 4 | Deep call chains will crash | Limit CALL depth in Rail compiler; use FOLLOW for deep chains |
| LOCO_ID_WAITING = -99 sentinel | Address 65437 conflicts | Validate DCC address range at compile time |
| SET_TRACK track mask = 0x0F | Track ID must be 0-15 | Validate track IDs |
| Text strings are compile-time only | No runtime string construction | All strings must be literal at compile time |
| STEALTH bypasses VM | Ultimate escape hatch | Avoid for portability; use for Rail runtime support functions |
| Negative VPIN not representable in Rail | `codegen/types.rs`'s `VPin` newtype is `u16` (0–65535), so the compiler cannot currently emit an inverted-read VPIN (§4.3) even though EXRAIL supports it | Known gap — not tracked in GAP_REGISTER.md as of 2026-07-21; flag for triage if inverted sensors are needed |

### 14.12 Deployment

Rail's output is a `myAutomation.h` file. The deployment pipeline:

1. Rail DSL source → Rail compiler → `myAutomation.h`
2. User places `myAutomation.h` in CommandStation-EX sketch folder (or supply via EX-Installer)
3. Arduino compilation + upload
4. CommandStation restart

For a fully automated pipeline, Rail could wrap:
- **Arduino CLI** (`arduino-cli compile --fqbn ... && arduino-cli upload ...`)
- **EX-Installer** (Python tool for firmware management)
- **PlatformIO** (`pio run --target upload`)

### 14.13 Summary of Codegen Rules

| Rail Feature | EXRAIL Strategy | Section Reference |
|-------------|----------------|-------------------|
| Constants | `ALIAS(name, value)` | §5.1 |
| Variables | `STASH` (loco storage), `FLAG` (bit state) | §5.2, §5.3 |
| Arithmetic | Compile-time only, resolved by C++ compiler | §6 |
| if/else | `IF`/`ELSE`/`ENDIF` | §7.2 |
| while | `IF` + `FOLLOW` back | §7.7 |
| for | ALIAS counter + IF + FOLLOW | §7.7 |
| functions | `CALL`/`RETURN` (max depth 4) | §8.1 |
| concurrency | `START` (new task) | §7.11 |
| events | `ONTHROW`, `ONCLOSE`, `ONSENSOR`, etc. | §7.15 |
| blocking wait | `AT`, `AFTER`, `ATTIMEOUT` | §7.5 |
| random | `IFRANDOM`, `RANDOM_CALL`, `RANDOM_FOLLOW` | §7.10 |
| debug output | `PRINT`, `BROADCAST`, `DIAG` | §9.9 |
| timing | `DELAY`, `DELAYMINS`, `DELAYRANDOM` | §7.12 |
| deployment | `myAutomation.h` → Arduino flash | §13.5 |
| device condition methods (`.is_red()`, `.is_closed()`, `.is_active()`, etc.) | `IFRED`/`IFCLOSED`/`IF(vpin)`-family opcodes via `Ty::Condition` | §4.7, §6.3 |

### 14.14 `Ty::Condition` and Device Condition Methods (added 2026-07-21)

The Rail type checker has a dedicated `Ty::Condition` type (`loco-core/src/semantic/ir/ty.rs`) assigned to
boolean-flavored device method calls: `signal.is_red()/is_green()/is_amber()`, `turnout.is_closed()/is_thrown()`,
`sensor.is_active()`. These are NOT plain `Bool` — they can only appear as the condition of an `if`, mirroring
EXRAIL's own restriction that runtime conditionals exist only as dedicated `IF*` opcodes, never as general boolean
expressions (§6.3). `codegen/lower/expr.rs`'s `try_lower_condition` maps each `DeviceMethod` variant directly to the
corresponding `IfCondition` (e.g. `SignalIsRed` → `IfCondition::Red`, `SensorIsActive` → `IfCondition::Active`), which
the renderer then emits as `IFRED(id)`, `IF(vpin)`, etc. This is a faithful, minimal encoding of §4.7/§7.3 — no gaps
found here.

---

*End of EXRAIL Language Specification*
