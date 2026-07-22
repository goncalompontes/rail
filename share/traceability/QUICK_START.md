# Quick Start: Recording a Change

This is the minimal workflow for a coding agent to record an implementation change.

## 1. After implementing a feature or fix, identify changed files:

```bash
git diff --name-only HEAD~1 HEAD
# or
git status --porcelain
```

## 2. Run impact analysis:

```bash
cd share/traceability/
python3 analyze-impact.py ../../loco-core/src/optimizer/driver.rs ../../loco-core/src/semantic/check/typechecker.rs
```

Copy the report section IDs from the output (e.g., `report.ch04.optimization`).

## 3. Add a change record to `change-log.yaml`:

Use this template (minimal):

```yaml
- id: "change-YYYY-MMDD-NNN"
  date: "YYYY-MM-DD"
  summary: "One-line description"
  author: "your-name-or-agent-id"

  affected_files:
    - path: "loco-core/src/semantic/check/typechecker.rs"
      relationship: "direct"  # or: supporting, conceptual, verification

  concepts_affected:
    - "your high-level concepts here"

  behavior_changes:
    - "what changed from the user's perspective"

  potentially_affected_sections:
    - id: "report.ch04.type-checking"
      confidence: "definite"  # or: likely, possible
      notes: "Optional guidance for report writing agent"
```

## 4. Optional: Add test information:

```yaml
  tests:
    - path: "loco-core/src/semantic/check/typechecker.rs"
      kind: "inline"  # or: e2e, unit, cli
      count: 3
```

## 5. Commit (if desired):

```bash
git add share/traceability/change-log.yaml
git commit -m "Record change: your description"
```

---

## Change ID Naming

Use: `change-YYYYMMDD-NNN`

- `YYYY`, `MM`, `DD` — date of change
- `NNN` — counter (001, 002, 003, ...)

Example: `change-2026-0722-001` for the first change on July 22, 2026.

---

## Relationship Types

| Type | Meaning |
|------|---------|
| `direct` | You changed this code directly; report likely describes it |
| `supporting` | You changed helper/utility code |
| `conceptual` | This embodies a design concept in the report |
| `verification` | Tests or CI that validates report claims |

Pick the closest match from the impact analysis output.

---

## Confidence Levels

| Level | Meaning |
|-------|---------|
| `definite` | Report section definitely needs review (direct relationship) |
| `likely` | Section probably needs review (supporting relationship) |
| `possible` | Section might need review (conceptual or uncertain) |

Use the output from `analyze-impact.py`.

---

## When to Record

- ✓ New feature or significant change
- ✓ Bug fix that changes behavior
- ✗ Internal refactoring (no behavior change)
- ✗ Bug fix (internal fix only, no observable change)
- ✗ Documentation update (update report directly)

---

## Full Example

```yaml
- id: "change-2026-0722-003"
  date: "2026-07-22"
  summary: "Fix stack overflow in type checker specialization"
  author: "coding-agent"

  affected_files:
    - path: "loco-core/src/semantic/check/typechecker.rs"
      relationship: "direct"

  concepts_affected:
    - "type specialization"
    - "specialization depth limit"

  behavior_changes:
    - "nested generic procedures now abort with clear error at depth 32 (was crashing)"

  potentially_affected_sections:
    - id: "report.ch04.type-checking"
      confidence: "definite"
      notes: "Verify error description in §4.3 matches new error message."

  tests:
    - path: "loco-core/src/semantic/check/typechecker.rs"
      kind: "inline"
      count: 2
```

---

## Next Steps

- **For detailed information**: Read `CHANGE_WORKFLOW.md`
- **For full traceability context**: Read `TRACEABILITY.md`
- **To analyze impact**: Run `python3 analyze-impact.py <files>`
