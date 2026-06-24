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
Record the decision and continue asking.

## Decision Captured

D-02: **Repository visibility** — public.

## Remaining topics (one per question):

1. **Default branch name** — main or master?
2. **Branch protection** — require PR reviews? Require CI passing? Require up-to-date branches?
3. **CI targets** — which Rust toolchains to test on? (stable, nightly) Which OS? (ubuntu, mac, windows)
4. **Issue templates** — any specific prompts for bug reports? Feature requests?
5. **Dependabot** — enable for cargo? Weekly or daily?
6. **Funding** — any GitHub Sponsors, Ko-fi, Patreon, etc.?
7. **Repo topics** — any specific tags? (rust, compiler, dcc-ex, model-railroad, dsl, exrail)
8. **Target audience / README focus** — who is this for? (model railroad hobbyists, Rust compiler enthusiasts)

Start with: Default branch name — main or master?

---

ASSISTANT:
Question:
**Default branch name** — `main` or `master`?

Recommendation:
`main`

Rationale:
This is a new Rust project starting in 2026. `main` is the industry-standard default since GitHub changed its default in 2020. All modern tooling (cargo, CI templates, GitHub Actions) defaults to `main`. No reason to use `master` unless there's a specific compatibility requirement.

Alternatives:
`master` — legacy default, still used by some older projects

Default if no response:
Proceed with `main`.
</conversation_update>
