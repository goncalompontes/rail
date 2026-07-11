# Feature: Recode CLI — init, check, build, config commands

**Phase:** 24
**Created:** 2026-07-11T17:00:00Z
**Status:** defined

## Description

Create a `railc-recode` binary crate with cargo-like subcommands for project management:
- `init <path>` — scaffold a new Rail project (src/main.rail, hardware.toml, .gitignore, git init)
- `check` — parse and type-check without generating EXRAIL output
- `build [--output-dir]` — full compile to myAutomation.h, print wiring report
- `config board add` / `config instance add` / `config list` — interactively manage hardware configuration

The CLI uses the RecodeSession::compile() orchestrator from Phase 23 for compilation.

## Acceptance Criteria

(to be defined in /fd-discuss)

## Out of Scope

(to be defined in /fd-discuss)
