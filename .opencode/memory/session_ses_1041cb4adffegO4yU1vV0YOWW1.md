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

D-06: **Issue templates** — Custom bug report + feature request templates with domain-specific fields (Rail source, expected EXRAIL output, DCC-EX version, etc.)

## Next topic: Dependabot

Enable Dependabot for cargo dependency updates?
- Weekly or daily?
- Open individual PRs per dependency, or group updates?

Recommendation:
- Enable for cargo
- Weekly schedule (daily is too noisy for a compiler)
- Group non-breaking updates into single PRs where possible (minor + patch)

## Topics after dependabot:
- Funding (GitHub Sponsors, Ko-fi, etc. or skip)
- Repository topics / tags
- README focus / target audience

Ask about Dependabot first.

---

ASSISTANT:
No existing Dependabot config or prior decisions on this. Since you've given both the topic and a clear recommendation, I'll record the decision directly.

However, there's a nuance worth checking on the grouping recommendation:

**Grouping non-breaking updates** is straightforward for `Cargo.lock`-aware projects, but for a workspace with two crates (`rail-core`, `railc`), we need to decide:
- Do we group **all** minor+patch cargo deps into a single weekly PR?
- Or group **by ecosystem** (cargo only — there's no npm/etc.)?

For a single-ecosystem workspace, grouping everything into one weekly PR makes sense. But some projects prefer individual PRs per dependency even for minors, because group PRs can hide a breaking transitive change and make bisection harder.

---

Question:
**Dependabot grouping** — single weekly PR for all minor+patch cargo updates, or individual PRs per dependency?

Recommendation:
**Single weekly PR per ecosystem** (cargo). For a compiler project in active development, the window of available time is tight — reviewing one Dependabot PR per week is sustainable. Individual PRs would create noise. If a grouped update breaks something, we can bisect manually.

Rationale:
- Two-crate workspace, single ecosystem — no benefit to splitting
- Weekly cadence avoids daily noise for a compiler project
- Grouped updates are the Dependabot-recommended pattern and reduce review burden
- Breaking changes (major versions) still get individual PRs automatically

Default if no response:
Single weekly grouped PR for all cargo minor+patch updates.
</conversation_update>
