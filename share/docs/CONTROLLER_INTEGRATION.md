# EX-Controller Integration Research

> Wave 4 of the EXRAIL research project.
> Date: 2026-07-03
> Status: Complete

---

## Important Clarification: What "EX-Controller" Refers To

The term "EX-Controller" does **not** refer to a single DCC-EX product. Research reveals three distinct things this term maps to:

1. **DccExController** (discontinued physical hardware throttle) — an ESP32-based handheld hardware controller
2. **EX-WebThrottle** / **EX-WebThrottle2** — the official DCC-EX web-based throttle (PWA), the primary "controller" tool
3. **"Controller" as a category** — DCC-EX documentation uses "controller" generically to mean any throttle app or device

Each is documented below.

---

## 1. What is "EX-Controller"?

### 1a. DccExController (Physical Hardware Throttle — Discontinued)

**Purpose:** A DIY handheld physical throttle/controller that uses the DCC-EX Native command protocol to control trains on an EX-CommandStation.

**Architecture:**
- ESP32 microcontroller with LiPo charger
- Rotary encoder for speed control
- 3x4 keypad for input
- OLED display for UI
- 3D-printed case available
- Connects to EX-CommandStation via WiFi using the DCC-EX Native Protocol

**Status: DISCONTINUED.** From the official docs:

> "While this controller code remains fully functional, support for DccEXcontroller has been discontinued."

Source: https://dcc-ex.com/throttles/hardware/dccexcontroller.html

**GitHub repository:** https://github.com/flash62au/DccExController (by Peter Akers / flash62au)

**Relationship to CommandStation:** It is a WiFi client that sends DCC-EX Native Protocol commands to the EX-CommandStation. It does not host or extend the CommandStation — it is a control surface only.

### 1b. EX-WebThrottle / EX-WebThrottle2 (Official Web-Based Controller)

**Purpose:** The primary DCC-EX throttle/controller — a Progressive Web App (PWA) that runs in a Chromium-based browser.

**Architecture:**
- Pure frontend single-page application (SPA)
- Version 1: HTML + jQuery + JavaScript (repo: DCC-EX/WebThrottle-EX)
- Version 2 (EX-WebThrottle2): Vue 3 + TypeScript (repo: DCC-EX/WebThrottleEx-Vue, 1 star, last updated 2022-11)
- Connects to EX-CommandStation via Web Serial API (USB) or WebSocket (WiFi/Ethernet)
- No backend server — connects directly to CommandStation
- 5 pages: Throttle, Routes/Automation, Turnouts/Points, Locomotives, CV Programmer, Settings

**App type:** PWA (Progressive Web App) — installable from browser, works offline

Source: https://dcc-ex.com/ex-webthrottle/index.html

Source: https://github.com/DCC-EX/WebThrottle-EX

### 1c. EX-Toolbox (Android App for Setup/Diagnostics)

**Not a controller per se**, but worth noting — EX-Toolbox is an Android app for configuring and debugging the EX-CommandStation:
- CV Programming (Service Mode and Operations Mode)
- Servo motor testing and adjustment
- Sensor testing
- Current meter
- Track manager
- Loco status monitoring
- Speedometer
- Roster list
- WiFi setup

Source: https://dcc-ex.com/ex-toolbox/overview.html

---

## 2. Plugin System

**Finding: NEITHER DccExController NOR EX-WebThrottle has a plugin/extension system.**

### DccExController (discontinued physical throttle):
- No plugin system. It is a fixed Arduino sketch for ESP32.
- Configuration is done at compile time via `#define` directives in `config_button.h`
- Features are hardcoded: up to 6 throttles, rotary encoder, 1-9 assignable buttons
- No runtime extensibility

Source: https://github.com/flash62au/DccExController

### EX-WebThrottle:
- No plugin system documented.
- No API for third-party extensions.
- The code is open source (GPL-3.0), so it can be forked and modified, but there is no official extension API.
- EX-WebThrottle2 (Vue/TypeScript version) has very limited activity (last push 2022-11, 1 star, 0 forks).

### EX-CommandStation Firmware (the actual integration surface):
- The firmware itself has no plugin system.
- The Hardware Abstraction Layer (HAL) supports plug-in device drivers for I2C-connected sensors, turnouts, servos, etc. These are compiled in at build time.
- User Function Overrides ("Filters") allow intercepting and redirecting commands to custom C++ functions.
- These are C++ level features, not user-space plugins.

Source: https://dcc-ex.com/mkdocs-test/reference/command-station-arch/

**Verdict:** No plugin system exists. Integration must happen at the protocol level or by modifying the open-source code directly.

---

## 3. Custom Command / Panel Support

### EX-WebThrottle:
- **5 fixed pages** accessible via hamburger menu: Throttle, Routes/Automations, Turnouts/Points, Locomotives, CV Programmer, Settings
- **Theme support**: Simple, Metallic, Dark (built-in, not extensible)
- **Speed controller types**: Vertical slider, Knob, Circular — selectable in settings
- **Function button labels**: User can save custom labels for loco function buttons (stored in browser localStorage)
- **No custom panel/button/scripting** — the UI is fixed
- **Routes/Automations page** dynamically lists EXRAIL-defined routes and automations from the CommandStation — this is the only "dynamic" content

Source: https://dcc-ex.com/ex-webthrottle/index.html

### DccExController:
- 6 hardcoded throttles (up to)
- "Assign commands directly to the 1-9 buttons (in the sketch)" — button assignments are compile-time only
- Command menu for: loco select, turnout control, route activation, track power, consist management
- No UI customization at runtime

Source: https://github.com/flash62au/DccExController

---

## 4. Integration Surface for Rail

This is the critical section. The integration surface is **not** a controller tool — it is the **DCC-EX Native Protocol** and the **EXRAIL compilation model**.

### 4a. How EXRAIL Scripts Are Deployed

**CRITICAL FINDING: EXRAIL scripts are NOT uploaded to the CommandStation at runtime. They are compiled into the firmware.**

The workflow is:
1. User writes EXRAIL commands in `myAutomation.h`
2. This file is placed in the `CommandStation-EX` sketch folder
3. The Arduino sketch is compiled (with EXRAIL code baked in) and uploaded to the microcontroller
4. The CommandStation must be restarted for changes to take effect

From the DCC-EX documentation:

> "myAutomation.h is actually generating compiled code as an integral part of the Command Station. To have this file loaded separately at run time would require that the Command Station contained all the code necessary to read the file and interpret the contents. This would be a significant additional code burden on the Command Station (>1000 lines of code) and also require huge amounts of precious RAM to store the interpreted version of the file because it cannot be written into flash memory at run time."

Source: https://dcc-ex.com/exrail/about.html

This means Rail's output (compiled EXRAIL) cannot be dynamically uploaded to a running CommandStation. The deployment pipeline must be:

```
Rail DSL source → Rail compiler → EXRAIL code → myAutomation.h → Arduino compile + upload → CommandStation restart
```

### 4b. EXRAIL Runtime Control

Once EXRAIL sequences are compiled into the firmware, they can be controlled at runtime via the DCC-EX Native Protocol:

- `<START [cab] id>` — Start an EXRAIL sequence
- `<KILL id>` — Kill/stop an EXRAIL sequence
- `<JS>` — Request a list of defined sequences
- `<JT>` — Request a list of defined turnouts
- `<JL>` — Request a list of locos

Source: https://dcc-ex.com/reference/software/command-summary-consolidated.html

### 4c. No File Management for EXRAIL Scripts

There is no file system or SD card support for EXRAIL scripts. As documented:

> "we are asked why we can't put automation scripts (the contents of a myAutomation.h file) on an SDCard or load it into EEPROM storage on the Arduino. This is not possible..."

Source: https://dcc-ex.com/exrail/about.html

### 4d. The Real Integration Opportunities

**For Rail deployment, integration would involve:**

1. **Compilation tooling**: Rail replaces manual `myAutomation.h` editing. Rail output should be valid EXRAIL that can be inserted into the Arduino build process.

2. **EX-Installer integration**: The EX-Installer (Python-based) can accept a `myAutomation.h` file during its configuration workflow. Rail could integrate with or wrap the EX-Installer to automate the firmware compilation + upload:
   - Source: https://github.com/DCC-EX/EX-Installer
   - EX-Installer supports config file saving/restoring, so custom `myAutomation.h` can be injected

3. **EX-Installer-Configs**: A separate repo containing configuration info. Could potentially be used to distribute Rail-generated configs.
   - Source: https://github.com/DCC-EX/EX-Installer-Configs

4. **Arduino CLI**: The underlying tool that EX-Installer and manual workflows use. Rail could invoke `arduino-cli` directly for headless firmware compilation + upload.

---

## 5. Web / API Interface

### 5a. DCC-EX Native Protocol (the ONLY programmatic API)

The EX-CommandStation exposes a **text-based protocol over Serial/USB/TCP**:

**Message format:**
```
<OPCODE Param1 Param2 … ParamX>
```

**Transport options:**
- USB Serial (direct connection)
- WiFi TCP (port: 2560 default)
- Ethernet TCP

**Key characteristics:**
- No HTTP/REST API (except for the WebThrottle's own Web Serial connection, which is browser-to-USB, not HTTP)
- No JSON — angle-bracket framed commands with space-separated parameters
- No authentication — physical or network access is the security model
- Multiple clients can connect simultaneously
- Broadcast messages sent to all clients
- Clients must accept and ignore commands they don't understand

Source: https://dcc-ex.com/reference/developers/api.html

### 5b. WebSocket Support

The CommandStation firmware includes WebSocket support (mentioned in diagnostics: `Websockets.cpp`, `Websockets.h`). WebSocket is used by EX-WebThrottle for browser connections over WiFi/Ethernet. There is no documented WebSocket API for external tools — it serves the WebThrottle frontend.

Source: https://dcc-ex.com/mkdocs-test/reference/serial-commands/

### 5c. Authentication and Security

**There is no authentication.** From the API reference:

> "No auth headers or tokens are documented; clients connect via serial or local network to the command station and send/receive angle-bracket framed commands."
> "Access is by direct serial or local network connectivity to the EX-CommandStation (no bearer/API key documented)."

Source: https://dlthub.com/context/source/dcc-ex

This is consistent with the model railroad domain, where physical access to the layout is the assumed security boundary.

### 5d. JMRI as Middleware

JMRI (Java Model Railroad Interface) can act as middleware between clients and the EX-CommandStation:
- JMRI can connect via USB and expose a WiThrottle Server or Web Server
- JMRI provides PanelPro (visual layout panel builder) — but this is JMRI-specific, not DCC-EX
- JMRI uses the DCC-EX Native Protocol to communicate with the CommandStation

Source: https://dcc-ex.com/throttles/protocols.html

### 5e. External Tools Using the Native Protocol

Several third-party tools demonstrate the integration pattern:

- **DCCExpress** (web-based layout editor): connects via DCC-EX TCP or Serial
  Source: https://github.com/DCCExpress/DCCExpress
- **Cloudthrottle** (web app dashboard): connects to DCC-EX CommandStation
  Source: https://github.com/cloudthrottle/cloudthrottle-web
- **YardBird** (Vue.js drag-and-drop control panel): connects via DCC-EX sub-connection
  Source: https://github.com/yamanote1138/io-thechad-trains
- **DCCEXProtocol** (Arduino library): client library for building custom throttles
  Source: https://github.com/DCC-EX/DCCEXProtocol

---

## Summary: Integration Possibilities for Rail

| Approach | Feasibility | Complexity | Notes |
|----------|-------------|-----------|-------|
| Rail compiles to `myAutomation.h` | **High** | Low | Rail's primary output; requires user to re-flash CommandStation |
| Rail wraps EX-Installer / Arduino CLI | **Medium** | Medium | Automates the flash cycle from Rail CLI |
| Rail deploys via DCC-EX Native Protocol at runtime | **Low** | High | EXRAIL changes require re-flash; runtime protocol only controls running sequences |
| Rail integrates with EX-WebThrottle | **Very Low** | High | No plugin API; would require forking the web app |
| Rail integrates with JMRI | **Medium** | Medium | JMRI can send DCC-EX commands; Rail could generate JMRI-compatible assets |

### Key Takeaway

The primary integration surface is **not a controller tool** — it is the **DCC-EX Native Protocol** for runtime interaction and the **Arduino compilation toolchain** for EXRAIL deployment. Rail's compiler output (`myAutomation.h` content) fits naturally into the existing DCC-EX workflow, but the compile-flash-restart cycle is a fundamental constraint of the platform.

---

## Sources

| Source | URL |
|--------|-----|
| DccExController (Physical Throttle) docs | https://dcc-ex.com/throttles/hardware/dccexcontroller.html |
| DccExController GitHub | https://github.com/flash62au/DccExController |
| EX-WebThrottle docs | https://dcc-ex.com/ex-webthrottle/index.html |
| EX-WebThrottle GitHub | https://github.com/DCC-EX/WebThrottle-EX |
| EX-WebThrottle2 (Vue) GitHub | https://github.com/DCC-EX/WebThrottleEx-Vue |
| EX-WebThrottle live | https://dcc-ex.com/WebThrottle-EX/ |
| EX-Toolbox docs | https://dcc-ex.com/ex-toolbox/overview.html |
| DCC-EX Native API Reference | https://dcc-ex.com/reference/developers/api.html |
| DCC-EX Native Commands Reference | https://dcc-ex.com/reference/software/command-summary-consolidated.html |
| EXRAIL About (compilation model) | https://dcc-ex.com/exrail/about.html |
| EXRAIL Overview | https://dcc-ex.com/exrail/overview.html |
| EXRAIL Command Reference | https://dcc-ex.com/exrail/exrail-command-reference.html |
| CommandStation Internal Architecture | https://dcc-ex.com/mkdocs-test/reference/command-station-arch/ |
| Throttle Developer Reference | https://dcc-ex.com/throttles/tech-reference.html |
| Protocol Explanation (Native vs WiThrottle vs JMRI) | https://dcc-ex.com/throttles/protocols.html |
| DCCEXProtocol Library | https://github.com/DCC-EX/DCCEXProtocol |
| EX-Installer GitHub | https://github.com/DCC-EX/EX-Installer |
| EX-Installer-Configs GitHub | https://github.com/DCC-EX/EX-Installer-Configs |
| DCC-EX GitHub Org | https://github.com/DCC-EX |
| CommandStation-EX GitHub | https://github.com/DCC-EX/CommandStation-EX |
| DCC-EX Python API (dlt docs) | https://dlthub.com/context/source/dcc-ex |
| Selecting a Throttle docs | https://dcc-ex.com/legacy-docs/ex-commandstation/advanced-setup/controllers.html |
| Stage 2 - Adding a Roster | https://dcc-ex.com/legacy-docs/big-picture/stage2.html |
| YardBird (third-party panel) | https://github.com/yamanote1138/io-thechad-trains |
| DCCExpress (third-party editor) | https://github.com/DCCExpress/DCCExpress |
| Cloudthrottle | https://github.com/cloudthrottle/cloudthrottle-web |
