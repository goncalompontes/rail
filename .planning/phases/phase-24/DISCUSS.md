# Discussion: Recode CLI — init, check, build, config commands

**Phase:** 24
**Date:** 2026-07-11T17:15:00Z
**Topic:** CLI design for railc-recode binary with cargo-like subcommands

## Preflight Evidence Used

- Tech stack: Rust (nightly 2024), cargo workspace (rail-core + railc)
- Prior decisions loaded: Yes — Phase 23 DISCUSS.md (RecodeSession API), FEATURE.md
- Questions suppressed by evidence: 6
- codegraph status: installed, stale

## Decisions

D-01: **Argument parsing** — clap (derive API) for subcommand routing. 4+ subcommands with nesting (config board/instance/list) is exactly clap's sweet spot. (Asked as RQ-01, answered by user)

D-02: **Init command** — Interactive wizard (not cargo-style `init [path]`). Prompts for project details and creates src/main.rail, hardware.toml, rail.toml, .gitignore, git init. (Asked as RQ-02, answered by user)

D-03: **Build output report** — Structured summary showing VPIN assignment / wiring table, and paths to both output files (myAutomation.h + wiring report). (Asked as RQ-03, answered by user)

D-04: **Config subcommands** — Interactive prompts for each field, consistent with init wizard. config board add / config instance add prompt for fields; config list prints current hardware.toml. (Asked as RQ-04, answered by user)

D-05: **Acceptance criteria** — Automated integration tests covering all 4 subcommands: init creates files, check passes, build produces myAutomation.h, config list shows config. (Asked as RQ-05, answered by user)

## Answered Recommendations

RQ-01: Which arg parsing library for railc-recode?
  Recommendation: clap (derive API)
  User choice: Approved
  Asked by: discusser
  Stage: discuss
  Timestamp: 2026-07-11T17:05:00Z

RQ-02: What should init scaffold and how should path work?
  Recommendation: `init [path]` defaults to `.`, creates src/main.rail + hardware.toml + rail.toml + .gitignore + git init
  User choice: MODIFIED — Interactive wizard (not cargo-style)
  Asked by: discusser
  Stage: discuss
  Timestamp: 2026-07-11T17:08:00Z

RQ-03: What goes in the build report?
  Recommendation: Structured summary (procedures, devices, VPIN table, file path)
  User choice: Approved, with emphasis on VPIN wiring table + explicit paths to both output files
  Asked by: discusser
  Stage: discuss
  Timestamp: 2026-07-11T17:10:00Z

RQ-04: How should config subcommands work?
  Recommendation: Interactive prompts for each field
  User choice: Approved
  Asked by: discusser
  Stage: discuss
  Timestamp: 2026-07-11T17:12:00Z

RQ-05: How will we verify CLI is done?
  Recommendation: 5-point automated integration tests covering all subcommands
  User choice: Approved
  Asked by: discusser
  Stage: discuss
  Timestamp: 2026-07-11T17:14:00Z

## Suppressed Questions

- "What does the existing railc CLI look like?" → answered by: railc/src/main.rs — manual args, single file compile only
- "Is there an existing arg parser dependency?" → answered by: railc/Cargo.toml — no clap, just bumpalo + ariadne
- "What does RecodeSession::compile() return?" → answered by: compile.rs — returns Result<RecodeOutput, RecodeError>
- "What workspace members exist?" → answered by: root Cargo.toml — "rail-core", "railc"
- "How does ExrailProgram produce output?" → answered by: render.rs — write_to_file(path) and write(&mut Write)
- "What is HardwareConfig?" → answered by: config.rs — board types + instances, TOML-parsed via serde

## Open Questions

None — all required topics covered.

## Next Steps

The workflow class is `explore`. Next step is `/fd-plan` to create the implementation plan from these 5 decisions.
