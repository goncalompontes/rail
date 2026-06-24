<!-- stm:v1 -->
## Session Memory

### User Instructions
- …

### Long Horizon Context
- …

### Decisions
- …

### Conclusions
- …

### Active References
- …

<existing_memory>
## Session Memory

### User Instructions
- None captured yet.

### Long Horizon Context
- None captured yet.

### Decisions
- None captured yet.

### Conclusions
- None captured yet.

### Active References
- None captured yet.

</existing_memory>

<conversation_update>
USER:
Run a structured discussion for setting up a full GitHub repository infrastructure for the rail compiler project at /home/pontes/rail.

## Context

The rail compiler is a Rust project (edition 2024, nightly toolchain). No GitHub repo exists yet — the project is currently local only. The user wants to set up:

- CI (GitHub Actions)
- .gitignore
- Repository directory organization
- Issue templates (bug report, feature request, config)
- Project board
- Dependabot
- CODEOWNERS
- Labels
- Branch protection rules (configured in settings, not files)
- License
- README template
- CONTRIBUTING.md
- SECURITY.md
- FUNDING.yml
- Repo topics/description
- Default branch config

## Instructions

Ask ONE question at a time. Don't ask about things that are already determined by the project:
- Tech stack is Rust 2024 nightly (known)
- Project type is compiler for Rail DSL (known)
- License — ask about this (MIT, Apache 2.0, dual?)

## Topics to cover (one per question):

1. **License** — MIT, Apache 2.0, dual MIT/Apache 2.0, or GPL?
2. **Repository visibility** — public or private?
3. **Default branch name** — main or master?
4. **Branch protection** — require PR reviews? Require CI passing? Require up-to-date branches?
5. **CI targets** — which Rust toolchains to test on? (stable, nightly) Which OS? (ubuntu, mac, windows)
6. **Issue templates** — any specific prompts for bug reports? Feature requests?
7. **Dependabot** — enable for cargo? Weekly or daily?
8. **Funding** — any GitHub Sponsors, Ko-fi, Patreon, etc.?
9. **Repo topics** — any specific tags? (rust, compiler, dcc-ex, model-railroad, dsl, exrail)
10. **Target audience** — who is this for? (model railroad hobbyists, Rust compiler enthusiasts, both)

Start with License.

---

ASSISTANT:
Let me first check the existing project state and any previous planning context.

---

ASSISTANT:
Good, I have the lay of the land. The project is a mature Rust compiler workspace (rail-core + railc) with 8 phases of development done. Now let's start the structured discussion.

---

**Question:**

What license should the rail project use?

**Recommendation:**

MIT OR Apache 2.0 dual-license.

**Rationale:**

This is the Rust ecosystem standard — the vast majority of Rust projects (including rustc, serde, clap, tokio, etc.) use dual MIT/Apache 2.0 licensing. It gives users maximum flexibility: MIT for permissive use, Apache 2.0 for projects needing patent protection. Single-licensing would be unusual for a Rust compiler project.

**Alternatives:**

- MIT only — simpler, one file, no patent grant. Works but less common in Rust ecosystem.
- Apache 2.0 only — patent protection but slightly more restrictive than MIT.
- GPL v3 — copyleft, would prevent use in proprietary projects. Not recommended for a DSL compiler.
- Unlicense / CC0 — public domain dedication. Unusual for Rust projects.

**Default if no response:**

Proceed with MIT OR Apache 2.0 dual-license (Rust ecosystem standard).
</conversation_update>
