# CLI — loco-cli

**File:** `loco-cli/src/main.rs` (clap v4, derive API)

## Commands

### `init [project-dir]`
Scaffolds a new Rail project:
```
my-project/
├── rail.toml         # Project metadata
├── hardware.toml     # Board types + instances (empty template)
└── src/main.rail     # Entry point (template)
```
- `--force` — overwrite existing files
- Project dir defaults to current directory

### `check --manifest-path <path>`
Runs [[Pipeline]] stages 1–3 only: parse, type-check, HIR build. Reports [[ErrorModel#Diagnostic|Diagnostics]] and [[ErrorModel#CompileError|CompileErrors]]. Exits with non-zero on error. Path defaults to `"."` with **no walk-up** — running from a subdirectory fails.

### `build --manifest-path <path> --output-dir <path>`
Runs the full [[Pipeline]]. Produces:
- `myAutomation.h` — compiled EXRAIL header
- `wiring_report.txt` — pin assignment report

Auto-discovers `rail.toml` by walking up from manifest path. **Note:** `check` and `build` have inconsistent discovery: `check` defaults to literal `"."` with no walk-up; `build` walks up. See [[KnownIssues]].

### `config list`
Prints current hardware configuration from `hardware.toml`.

### `config board add`
Interactive wizard (via `dialoguer`) to add a new board type:
- Name, description
- I2C address range (start, end)
- Pin kinds (multi-select: DigitalIn, DigitalOut, PWM, AnalogIn, AnalogOut)
- Pin count

### `config instance add`
Interactive wizard to add a board instance:
- Select board type (from existing)
- Count
- Optional explicit I2C address

## Project File Layout

```
my-project/
├── rail.toml           # [project] name, version
├── hardware.toml       # [[board]], [[instance]]
└── src/main.rail       # Entry point (imports other modules)
```

## rail.toml

```toml
[project]
name = "my-layout"
version = "0.1.0"
```
