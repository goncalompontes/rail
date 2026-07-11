# Plan: Phase 24 — Recode CLI

## Overview

Create a `railc-recode` binary crate with cargo-like subcommands (`init`, `check`, `build`, `config`) for Rail project management. Builds on `RecodeSession::compile()` from Phase 23. Uses clap (derive API) for argument routing, dialoguer for interactive prompts, and ariadne for diagnostic rendering.

## Requirements

- R-01: `railc-recode init [path]` — interactive wizard that scaffolds a Rail project: `src/main.rail`, `hardware.toml`, `rail.toml`, `.gitignore`, git init (D-02)
- R-02: `railc-recode check [path]` — load project, run `RecodeSession::compile()`, render diagnostics or print success (D-03)
- R-03: `railc-recode build [path] [--output-dir]` — full compile → write `myAutomation.h`, write wiring report, print structured summary (D-03)
- R-04: `railc-recode config { board add | instance add | list }` — interactive prompts to manage `hardware.toml` (D-04)
- R-05: Automated integration tests covering all 4 subcommands (D-05)

## Architecture

```
railc-recode/
├── Cargo.toml
├── src/
│   ├── main.rs              — clap derive App + entry dispatch
│   ├── project.rs           — project discovery (find rail.toml, hardware.toml)
│   └── commands/
│       ├── mod.rs           — re-exports
│       ├── init.rs          — init wizard handler
│       ├── check.rs         — compile + render diagnostics
│       ├── build.rs         — compile + write output + wiring report
│       └── config_cmd.rs    — config subcommand handlers
└── tests/
    └── integration.rs       — integration tests
```

### Data Flow

```
CLI args  →  clap parse  →  handler fn
                              │
                              ├─ init:    dialoguer prompts → write files → git init
                              ├─ check:   discover project → RecodeSession::compile()
                              │            → success: print OK / failure: ariadne render
                              ├─ build:   discover project → RecodeSession::compile()
                              │            → success: write myAutomation.h + wiring report
                              │            → print structured summary
                              └─ config:  read hardware.toml → dialoguer prompts
                                           → serialize back to hardware.toml
```

### Error Conversion

```
RecodeError::Diagnostics(Vec<Diagnostic>)   → already Vec<Diagnostic>, render directly
RecodeError::CompileErrors(Vec<CompileError>) → .into_iter().map(Diagnostic::from).collect()
RecodeError::LowerErrors(Vec<LowerError>)    → .into_iter().map(Diagnostic::from).collect()
```

All diagnostic variants feed into the same ariadne rendering pipeline from `railc/src/render.rs`.

---

## Implementation Steps

### Wave 1: Create railc-recode crate scaffold

**Files to create/modify:**

1. **`Cargo.toml`** (root workspace) — MODIFY
   - Add `"railc-recode"` to workspace `members`

2. **`railc-recode/Cargo.toml`** — NEW
   ```toml
   [package]
   name = "railc-recode"
   version.workspace = true
   description = "Rail DSL project manager — init, check, build, config"
   license.workspace = true
   edition.workspace = true

   [dependencies]
   rail-core = { path = "../rail-core" }
   clap = { version = "4", features = ["derive"] }
   dialoguer = "0.11"
   toml = "0.8"
   serde = { version = "1", features = ["derive"] }
   ariadne = "0.4"
   bumpalo = "3"
   ```

3. **`railc-recode/src/main.rs`** — NEW
   - clap derive struct `#[derive(Parser)]` with subcommands:
     ```rust
     enum Cli {
         Init { project_dir: Option<PathBuf> },
         Check { manifest_path: Option<PathBuf> },
         Build { manifest_path: Option<PathBuf>, output_dir: Option<PathBuf> },
         Config { subcommand: ConfigCmd },
     }
     enum ConfigCmd {
         Board { action: BoardAction },
         Instance { action: InstanceAction },
         List,
     }
     enum BoardAction { Add { .. } }
     enum InstanceAction { Add { .. } }
     ```
   - Match dispatch to command handlers in `commands::*`

4. **`railc-recode/src/commands/mod.rs`** — NEW
   - `pub mod init; pub mod check; pub mod build; pub mod config_cmd;`

5. **`railc-recode/src/commands/init.rs`** — NEW (stub)
   - `pub fn run(dir: Option<PathBuf>) -> Result<(), anyhow::Error>`
   - Initially prints "init stub"

6. **`railc-recode/src/commands/check.rs`** — NEW (stub)
   - `pub fn run(manifest: Option<PathBuf>) -> Result<(), anyhow::Error>`
   - Initially prints "check stub"

7. **`railc-recode/src/commands/build.rs`** — NEW (stub)
   - `pub fn run(manifest: Option<PathBuf>, output: Option<PathBuf>) -> Result<(), anyhow::Error>`
   - Initially prints "build stub"

8. **`railc-recode/src/commands/config_cmd.rs`** — NEW (stub)
   - `pub fn run(cmd: ConfigCmd) -> Result<(), anyhow::Error>`
   - Initially prints "config stub"

9. **`railc-recode/src/project.rs`** — NEW
   - `Project` struct with `root: PathBuf`, methods:
     - `Project::discover(path: Option<&Path>) -> Result<Self, ...>` — find rail.toml
     - `fn hardware_toml_path(&self) -> PathBuf`
     - `fn source_dir(&self) -> PathBuf`
     - `fn load_hardware_config(&self) -> Result<HardwareConfig, ...>`
     - `fn rail_toml_path(&self) -> PathBuf`

**Decisions traced:** D-01 (clap derive)
**Dependencies on other waves:** Foundation — all other waves depend on this
**Estimated lines:** ~220 (main: 80, project: 70, command stubs: 50, Cargo.toml: 20)
**Verify:** `cargo build -p railc-recode` compiles

---

### Wave 2: Implement `init` command

**Files to create/modify:**

1. **`railc-recode/src/commands/init.rs`** — IMPLEMENT

**Key functions:**
- `run(dir: Option<PathBuf>) -> Result<(), anyhow::Error>`
  - Determine project root (arg or current dir)
  - Use `dialoguer::Input` to prompt for:
    - Project name (default: directory basename)
    - Description (optional, default: empty)
    - Author (optional, default: from `$AUTHOR` env or "Rail developer")
  - Create `src/` subdirectory
  - Create `src/main.rail` with minimal Rail program
  - Create `hardware.toml` with example board types + empty instances
  - Create `rail.toml` with project metadata
  - Create `.gitignore` with standard Rust + build ignores
  - Run `git init` if not already a git repo
  - Print success message with project path

**Decisions traced:** D-02 (interactive wizard)
**Dependencies:** Wave 1 (scaffold)
**Estimated lines:** ~150
**Verify:** `cargo run -p railc-recode -- init /tmp/test-project` creates all files

---

### Wave 3: Implement `check` command

**Files to modify:**

1. **`railc-recode/src/commands/check.rs`** — IMPLEMENT
2. **`railc-recode/src/render.rs`** — NEW (diagnostic rendering, adapted from railc)

**Key functions:**
- `run(manifest: Option<PathBuf>) -> Result<(), anyhow::Error>`
  - `Project::discover()` → load `hardware.toml` → `RecodeSession::compile()`
  - On success: print "Check succeeded — no errors found" + summary
  - On error: convert `RecodeError` to `Vec<Diagnostic>`, render with ariadne

**`railc-recode/src/render.rs`:**
- Adapted from `railc/src/render.rs` — renders `Vec<Diagnostic>` using ariadne

**Decisions traced:** D-03 (build report)
**Dependencies:** Waves 1, 2
**Estimated lines:** ~120 (check: 70, render: 50)
**Verify:** `cargo run -p railc-recode -- check` prints success

---

### Wave 4: Implement `build` command

**Files to modify:**

1. **`railc-recode/src/commands/build.rs`** — IMPLEMENT

**Key functions:**
- `run(manifest: Option<PathBuf>, output_dir: Option<PathBuf>) -> Result<(), anyhow::Error>`
  - Same pipeline as check
  - On success:
    - Write `myAutomation.h` via `output.exrail.write_to_file()`
    - Write wiring report (`.wiring.txt`): board allocations + pin allocations in tabular format
    - Print structured summary: procedures, devices, EXRAIL sequences, VPINs, output file paths
  - On error: same diagnostic rendering as check

**Decisions traced:** D-03 (structured build report with VPIN wiring table + output paths)
**Dependencies:** Waves 1, 3
**Estimated lines:** ~140
**Verify:** `cargo run -p railc-recode -- build` creates `myAutomation.h` and `.wiring.txt`

---

### Wave 5: Implement `config` commands

**Files to modify:**

1. **`railc-recode/src/commands/config_cmd.rs`** — IMPLEMENT

**Key functions:**
- `ConfigCmd::List`: read + display hardware.toml in readable tabular format
- `ConfigCmd::Board { action: BoardAction::Add }`: dialoguer prompts for name, description, address range, pin kinds — append to hardware.toml
- `ConfigCmd::Instance { action: InstanceAction::Add }`: dialoguer prompts for type (select from existing boards), count, address — append to hardware.toml

**Decisions traced:** D-04 (interactive config prompts)
**Dependencies:** Wave 1 (project discovery)
**Estimated lines:** ~200
**Verify:** `config list` displays config; `config board add` appends a board

---

### Wave 6: Integration tests

**Files to create:**

1. **`railc-recode/tests/integration.rs`** — NEW

**Test cases:**
1. `test_init_creates_files` — verify `src/main.rail`, `hardware.toml`, `rail.toml`, `.gitignore`, `.git/` exist
2. `test_check_succeeds` — init → check → verify success
3. `test_build_produces_output` — init → build → verify `myAutomation.h` exists with header guard, wiring report exists
4. `test_config_list_displays_config` — init → config list → verify output shows board types
5. `test_config_board_add` — init → config board add (via stdin) → verify board appended

**Testing approach:** Use handler functions directly (not subprocess). For interactive prompts, use dialoguer's test input injection or pipe stdin via `std::process::Command`.

**Dev dependencies:** `tempfile = "3"`

**Dependencies:** Waves 2–5
**Estimated lines:** ~200
**Verify:** `cargo test -p railc-recode` — all pass

---

### Wave 7: Verify

**Commands:**
1. `cargo build --workspace` — all crates compile
2. `cargo test -p railc-recode` — integration tests pass
3. `cargo clippy -p railc-recode -- -D warnings` — no warnings
4. Help text verification for all subcommands

---

## Summary

| Wave | Files | Lines | Key Dependencies |
|------|-------|-------|-----------------|
| 1 — Scaffold | 9 new, 1 modified | ~220 | None |
| 2 — Init | 1 modified | ~150 | Wave 1 |
| 3 — Check | 2 modified, 1 new | ~120 | Waves 1, 2 |
| 4 — Build | 1 modified | ~140 | Waves 1, 3 |
| 5 — Config | 1 modified | ~200 | Wave 1 |
| 6 — Tests | 1 new | ~200 | Waves 2–5 |
| 7 — Verify | — | 0 | All prior |

**Total:** ~1,030 lines across ~12 files (11 new, 1 modified)

## Success Criteria

- [ ] `railc-recode init /tmp/test-project` creates `src/main.rail`, `hardware.toml`, `rail.toml`, `.gitignore`, runs git init
- [ ] `railc-recode check` succeeds on a fresh init project
- [ ] `railc-recode build` produces `myAutomation.h` and a wiring report
- [ ] `railc-recode config list` displays human-readable hardware configuration
- [ ] `railc-recode config board add` appends a new board type to hardware.toml
- [ ] `railc-recode config instance add` appends a new board instance to hardware.toml
- [ ] `cargo test -p railc-recode` — all integration tests pass
- [ ] `cargo clippy -p railc-recode -- -D warnings` — no warnings
- [ ] `cargo build --workspace` — all workspace crates compile

## Test Plan

| Test | Type | What it verifies |
|------|------|-----------------|
| init creates files | Integration | 4 expected files + .git exist |
| check succeeds | Integration | RecodeSession::compile() returns Ok |
| build produces output | Integration | myAutomation.h + wiring report exist |
| config list display | Integration | Hardware config printed to stdout |
| config board add | Integration | Board appended to hardware.toml |

## Rollback Plan

Since `railc-recode` is a new crate (additive), rollback is simple:
1. `git revert HEAD~N` where N is the number of commits for this phase
2. Remove `"railc-recode"` from workspace members list
3. `rm -rf railc-recode/`
4. Existing `railc` and `rail-core` binaries are unaffected
