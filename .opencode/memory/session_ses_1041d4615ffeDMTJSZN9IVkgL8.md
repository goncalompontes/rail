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
Record the decision and continue.

## Decision Captured

D-05: **CI configuration** — All three OS (ubuntu, windows, macos). Nightly + stable toolchains. Triggers: push to main, PRs to main, scheduled.

## Remaining topics (one per question):

1. **Issue templates** — custom prompts for bug reports and feature requests? Or use GitHub's defaults?
2. **Dependabot** — enable for cargo? Weekly or daily updates? Grouped or individual PRs?
3. **Funding** — GitHub Sponsors? Ko-fi? Patreon? Liberapay? Or skip for now?
4. **Repo topics** — tags like: rust, compiler, dcc-ex, model-railroad, dsl, exrail?
5. **README focus** — who is the target audience? Model railroaders? Compiler devs? Both?

Ask about Issue templates first.

---

ASSISTANT:
Question:
**Issue templates** — Should we add custom issue templates for bug reports and feature requests, or rely on GitHub's defaults?

Recommendation:
Custom templates. Provide a **bug report template** and a **feature request template** as `.github/ISSUE_TEMPLATE/`.

Rationale:
The project has a specific domain (model railroad DSL → EXRAIL compiler) where good bug reports need specific context: Rail DSL source snippet, expected EXRAIL output, actual output, DCC-EX version. Generic GitHub templates won't capture this. Custom templates reduce back-and-forth and produce actionable reports from the start.

Suggested fields for bug report:
- Rail DSL source code (the input)
- Expected EXRAIL output
- Actual EXRAIL output (or error)
- DCC-EX CommandStation version (if relevant)
- railc version (`railc --version`)
- OS

Suggested fields for feature request:
- What Rail concept do you want to express?
- Proposed syntax (if you have one)
- What EXRAIL output should be generated?
- Use case / layout scenario

Alternatives:
- GitHub default templates — zero effort, but generic, will miss domain-specific context
- No templates at all — lowest overhead, least useful reports
- Single combined template — simpler, but makes it harder to triage bugs vs features

Default if no response:
Create custom bug report and feature request templates with the domain-specific fields outlined above.
</conversation_update>
