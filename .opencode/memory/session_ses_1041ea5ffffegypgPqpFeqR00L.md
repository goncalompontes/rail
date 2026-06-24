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

D-03: **Default branch** — main.

## Next topic: Branch protection rules

GitHub branch protection settings (configured in repo Settings, not in files):

- Require pull request reviews before merging? (How many reviewers? Dismiss stale reviews?)
- Require status checks to pass before merging? (CI must pass)
- Require branches to be up-to-date before merging?
- Require conversation resolution before merging?
- Allow force pushes? Allow deletions?

Recommendation:
- Require PR reviews (1 reviewer)
- Require CI passing
- Require branches up-to-date
- Require conversation resolution
- Block force pushes to main
- Block branch deletions

---

ASSISTANT:
D-04: **Branch protection rules** — confirmed adopting the recommendation as stated.

## Decision Recorded

D-04: Branch protection rules — as recommended:
- Require PR reviews (1 reviewer)
- Require CI passing before merging
- Require branches up-to-date before merging
- Require conversation resolution
- Block force pushes to main
- Block branch deletions
- Rationale: Standard safety settings for a shared main branch. PR reviews catch issues, CI prevents broken merges, up-to-date requirement avoids conflicts, conversation resolution ensures discussions are settled. Force push and deletion blocks prevent accidental destructive operations.

## Suppressed Questions

- "How many reviewers?" → answered by recommendation: 1 reviewer (standard for small team)
- "Dismiss stale reviews?" → implied by "Require branches up-to-date" — stale reviews are dismissed when branch updates
- "Allow force pushes?" → answered by recommendation: no
- "Allow deletions?" → answered by recommendation: no

## Open Questions

None remaining on branch protection. What's the next topic?

Possible next topics:
- Issue templates / PR templates
- Repository description and topics
- CI/CD setup preference (GitHub Actions?)
- Project documentation expectations (README, CONTRIBUTING, LICENSE)
- Branch naming conventions (already covered by git rules, but can formalize)
- Code owners file (/.github/CODEOWNERS)
- Merge strategy preference (squash vs merge commit vs rebase)
</conversation_update>
