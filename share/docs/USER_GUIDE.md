# Rail CLI User Guide

## Installation

```bash
git clone https://github.com/pontes/rail
cd rail
cargo build --release
./target/release/loco-cli --help
```

Requires Rust nightly. The binary is named `loco-cli`.

## Commands

### `init` — Create a new project

```bash
loco-cli init [project-dir]
```

Interactive prompts for project name, description, and author. Creates:

| File | Contents |
|------|----------|
| `src/main.rail` | Entry point with a starter `startup` block |
| `hardware.toml` | Hardware configuration (board types and instances) |
| `rail.toml` | Project metadata (name, version, description, authors) |
| `.gitignore` | Standard ignores (target/, swap files, .DS_Store) |

Optionally initializes a git repository.

```bash
loco-cli init my-layout       # Create new project in my-layout/
loco-cli init --force .       # Overwrite existing project in current dir
```

### `check` — Validate a project

```bash
loco-cli check [--manifest-path <path>]
```

Parses and type-checks the project without generating output. Reports errors with source spans and notes.

The check command:
1. Reads `hardware.toml` for hardware configuration
2. Parses all source files
3. Resolves names
4. Type-checks everything
5. Prints a summary (procedure count, device allocations)

```bash
loco-cli check                              # Check current directory
loco-cli check --manifest-path my-layout    # Check specific project
```

### `build` — Compile to EXRAIL

```bash
loco-cli build [--manifest-path <path>] [--output-dir <path>]
```

Runs the full compilation pipeline and generates output files.

**Pipeline stages:**
1. Parse source files
2. Resolve names
3. Type-check
4. Construct HIR
5. Allocate hardware pins (VPINs)
6. Optimize (constant folding, specialization, inlining, DCE)
7. Lower HIR to EXRAIL instructions
8. Render EXRAIL to C++ header

**Generated output:**

| File | Description |
|------|-------------|
| `build/myAutomation.h` | Compiled EXRAIL C++ header — upload this to your DCC-EX CommandStation |
| `build/wiring_report.txt` | VPIN assignment table showing which board/pin maps to which device |

```bash
loco-cli build                              # Build current dir, output to build/
loco-cli build --manifest-path my-layout    # Build specific project
loco-cli build --output-dir out             # Custom output directory
```

### `config` — Manage hardware configuration

```bash
loco-cli config list
loco-cli config board add
loco-cli config instance add
```

Interactive subcommands for managing `hardware.toml`.

```bash
loco-cli config list              # Show current board types and instances
loco-cli config board add         # Add a new board type definition
loco-cli config instance add      # Add a board instance
```

## Project File Format

### `rail.toml`

Minimal project metadata:

```toml
[project]
name = "my-layout"
version = "0.1.0"
description = "My model railroad automation"
authors = ["Your Name"]
```

### `hardware.toml`

Defines board types and instances for physical hardware. The compiler uses this to assign VPINs during compilation.

```toml
# Board type definition
[[board]]
name = "MCP23017_16io"
description = "16-channel GPIO expander"
address_range = { start = "0x20", end = "0x27" }
pins = { kind = ["DigitalIn", "DigitalOut"], count = 16 }

# Board instance
[[instance]]
type = "MCP23017_16io"
count = 2
```

**Board types** describe what kind of hardware is available (I2C address range, pin kinds, pin count).

**Board instances** describe how many of each board type are physically present.

**Pin kinds:** `DigitalIn`, `DigitalOut`, `PWM`, `AnalogIn`, `AnalogOut`.

### `src/main.rail`

The entry point for your layout automation:

```rust
startup {
    pin PB7 = output
    loop {
        on PB7
        delay 1000
        off PB7
        delay 1000
    }
}
```

See [RAIL_SYNTAX.md](RAIL_SYNTAX.md) for the complete language reference.

## Troubleshooting

| Symptom | Likely Cause |
|---------|-------------|
| `no main.rail found` | Wrong directory — run from a project initialized with `loco-cli init` |
| `type error: expected type ..., found ...` | Type mismatch in your Rail source — check the reported source span |
| `lowering error:` | An expression cannot be represented in EXRAIL — check device definitions |
| `Error in hardware.toml` | Malformed TOML or invalid hardware configuration |

## Language Reference

See [share/docs/RAIL_SYNTAX.md](RAIL_SYNTAX.md) for the complete language grammar and examples.
