# Traceability System Index

This directory contains the report↔implementation traceability system and change-impact tracking tools.

## Quick Links by Role

**I'm a coding agent who just finished implementing a feature:**
→ Start here: [`QUICK_START.md`](QUICK_START.md) (5 min) or [`AGENT_WORKFLOW.md`](AGENT_WORKFLOW.md) (step-by-step)

**I'm revising the report and need to know what changed:**
→ Start here: [`CHANGE_WORKFLOW.md`](CHANGE_WORKFLOW.md) § C

**I need to understand the full system:**
→ Start here: [`README.md`](README.md) or [`SYSTEM_OVERVIEW.md`](SYSTEM_OVERVIEW.md)

**I'm updating the traceability mapping:**
→ Edit: [`report-to-code.yaml`](report-to-code.yaml), then run `generate-reverse.py`

---

## All Files

### Documentation (Read These)

| File | Length | Purpose | Audience |
|------|--------|---------|----------|
| **INDEX.md** | This file | Navigation guide | Everyone |
| **README.md** | ~200 lines | Directory overview & common tasks | Everyone |
| **SYSTEM_OVERVIEW.md** | ~400 lines | Complete system explanation | Everyone |
| **TRACEABILITY.md** | ~150 lines | Bidirectional mapping workflows | Everyone |
| **QUICK_START.md** | ~100 lines | Minimal agent workflow | Coding agents |
| **AGENT_WORKFLOW.md** | ~300 lines | Step-by-step for agents | Coding agents |
| **CHANGE_WORKFLOW.md** | ~400 lines | Detailed 6-section guide (A–F) | Coding & writing agents |

### Data Files (Create/Edit These)

| File | Format | Purpose | Creator | Editor |
|------|--------|---------|---------|--------|
| **report-to-code.yaml** | YAML | ✓ Canonical mapping (report → code) | Human | Human |
| **code-to-report.yaml** | YAML | Generated reverse index (code → report) | Tool | — |
| **change-log.yaml** | YAML | Accumulated change records | Coding agent | Coding agent, writing agent |
| **unresolved-traceability.yaml** | YAML | Known gaps & uncertain mappings | Human | Human (periodic) |

### Tools (Run These)

| File | Type | Purpose | When |
|------|------|---------|------|
| **analyze-impact.py** | Python 3 | Identify affected report sections | After code changes |
| **generate-reverse.py** | Python 3 | Regenerate code-to-report.yaml | After editing report-to-code.yaml |

---

## The Workflow at a Glance

### Phase 1: Change Recording (Development)

```
┌─────────────────────────────────────────┐
│ 1. You implement a feature              │
│ 2. Identify changed files               │
│ 3. Run: python3 analyze-impact.py ...   │
│ 4. Add record to change-log.yaml        │
│ 5. (Optional) Commit                    │
└─────────────────────────────────────────┘
```

**Guide:** [`AGENT_WORKFLOW.md`](AGENT_WORKFLOW.md) (step-by-step)  
**Template:** [`QUICK_START.md`](QUICK_START.md) (minimal)

### Phase 2: Report Revision (Writing)

```
┌─────────────────────────────────────────┐
│ 1. Review change-log.yaml               │
│ 2. For each affected section:           │
│    a. Read report section               │
│    b. Inspect implementation            │
│    c. Update if needed                  │
│ 3. Mark sections reviewed               │
└─────────────────────────────────────────┘
```

**Guide:** [`CHANGE_WORKFLOW.md`](CHANGE_WORKFLOW.md) § C  
**Example:** [`SYSTEM_OVERVIEW.md`](SYSTEM_OVERVIEW.md) § Scenario 2

---

## Key Concepts

### Change Record

A YAML entry in `change-log.yaml` that documents:
- What changed (files, concepts)
- Why it matters (behavior changes)
- Which report sections are affected (from impact analysis)
- Confidence level (definite/likely/possible)
- Notes for the writing agent

**Example:**
```yaml
- id: "change-2026-0722-001"
  date: "2026-07-22"
  summary: "Implement dead code elimination pass"
  potentially_affected_sections:
    - id: "report.ch04.optimization"
      confidence: "definite"
      notes: "Update optimizer pass list."
```

### Impact Analysis

Automated tool that identifies which report sections reference changed files:

```bash
python3 analyze-impact.py loco-core/src/optimizer/driver.rs
# Output: [DEFINITE] report.ch04.optimization
#         [DEFINITE] report.ch03.architecture
```

### Confidence Levels

How certain a report section needs review:
- **definite** — section directly describes this code
- **likely** — section references it peripherally  
- **possible** — impact depends on nature of change

---

## Common Tasks

### Record a change (as coding agent)

```bash
cd /home/pontes/rail/share/traceability
python3 analyze-impact.py ../../loco-core/src/semantic/check/typechecker.rs
# Copy report IDs from output
# Edit change-log.yaml and add your record
```

See: [`AGENT_WORKFLOW.md`](AGENT_WORKFLOW.md) § 1–8

### Find which code to inspect for a report section

1. Open [`report-to-code.yaml`](report-to-code.yaml)
2. Search for your report section ID (e.g., `report.ch04.type-checking`)
3. Read the `implementation` paths

See: [`TRACEABILITY.md`](TRACEABILITY.md) § "Reverse Workflow"

### Review changes during report revision

1. Open [`change-log.yaml`](change-log.yaml)
2. Sort by `confidence` (start with "definite")
3. For each entry, read the `potentially_affected_sections`
4. Read the `notes` field (guidance from coding agent)
5. Inspect implementation, update report, mark reviewed

See: [`CHANGE_WORKFLOW.md`](CHANGE_WORKFLOW.md) § C

### Update the traceability mapping

1. Edit [`report-to-code.yaml`](report-to-code.yaml)
2. Add/modify entry with report section, implementation files, relationship
3. Run: `python3 generate-reverse.py`
4. Verify `code-to-report.yaml` is updated

See: [`TRACEABILITY.md`](TRACEABILITY.md) § "Updating the Mapping"

### Handle an unmapped concept

A change affects something not described in the report:

1. Record the change with `confidence: "possible"`
2. Add to `change-log.yaml`:
   ```yaml
   potentially_affected_sections:
     - id: null
       reason: "Concept not yet in report"
       section_suggestion: "report.ch06.future-work"
       notes: "Consider mentioning X as future work."
   ```
3. Update [`unresolved-traceability.yaml`](unresolved-traceability.yaml) if significant

See: [`CHANGE_WORKFLOW.md`](CHANGE_WORKFLOW.md) § E

---

## File Relationships

```
report-to-code.yaml (canonical mapping)
    ↓
    └── generate-reverse.py → code-to-report.yaml (reverse)
                                   ↓
                                   └── analyze-impact.py (called by agent)
                                              ↓
                                              └── change-log.yaml (agent fills in report IDs)
                                                     ↓
                                                     └── used by writing agent during revision
```

---

## Starting Points by Task

| Task | Start Here | Time |
|------|-----------|------|
| Record a change | [`AGENT_WORKFLOW.md`](AGENT_WORKFLOW.md) | 10 min |
| Quick reference | [`QUICK_START.md`](QUICK_START.md) | 5 min |
| Understand the system | [`SYSTEM_OVERVIEW.md`](SYSTEM_OVERVIEW.md) | 20 min |
| Review changes for report | [`CHANGE_WORKFLOW.md`](CHANGE_WORKFLOW.md) § C | 15 min |
| Update mappings | [`TRACEABILITY.md`](TRACEABILITY.md) | 10 min |
| Find code for a section | [`TRACEABILITY.md`](TRACEABILITY.md) § "Reverse" | 5 min |
| Audit the mapping | [`unresolved-traceability.yaml`](unresolved-traceability.yaml) | 15 min |

---

## Design Principles

1. **Lightweight** — YAML format, minimal fields required
2. **Repository-friendly** — text files, additive only, no deletions
3. **Non-invasive** — doesn't modify code or report automatically
4. **Semantic** — uses domain concepts, not implementation details
5. **Automated where possible** — impact analysis tool handles searches
6. **Human decision-making** — no automatic report updates
7. **Audit trail** — all changes recorded and attributed

---

## When to Record a Change

✓ **Do record:**
- New feature implementation
- Behavior changes (breaking or improving)
- Bug fixes that change observable output
- Performance optimizations
- Error message improvements

✗ **Don't record:**
- Internal refactoring (no behavior change)
- Test-only additions
- Documentation updates (update report directly)
- Mechanical code cleanup

---

## FAQ

**Q: Can I skip recording changes?**
A: Yes, if they're internal refactoring. But recording takes only 5 minutes and helps the writing agent.

**Q: What if impact analysis finds no affected sections?**
A: Your file might be new (not in mapping yet) or very specific to implementation details. Still record it with `confidence: "possible"`.

**Q: Who updates the report?**
A: A human writing agent, based on guidance in your change record. Automation suggests, humans decide.

**Q: Is this mandatory?**
A: Recommended, not mandatory. System is opt-in. The more changes recorded, the easier report revision becomes.

**Q: Can I modify the format?**
A: Yes, but update the documentation to match. The schema is at the top of `change-log.yaml`.

---

## Related Resources

- **Project root:** `/home/pontes/rail/`
- **Report:** `/home/pontes/rail/report/`
- **Implementation:** `/home/pontes/rail/loco-core/src/`, `/home/pontes/rail/loco-cli/src/`
- **Documentation:** `/home/pontes/rail/share/docs/`

---

## Version and Maintenance

- **System created:** 2026-07-22
- **Format version:** 1
- **Last updated:** Check git history

To update format or documentation: Edit this directory's files, test with examples, document changes.

---

## Support

Stuck? Check:
1. Your specific role's guide (see "Quick Links by Role" above)
2. The FAQ section
3. Example scenarios in [`SYSTEM_OVERVIEW.md`](SYSTEM_OVERVIEW.md)
4. Full workflow docs: [`CHANGE_WORKFLOW.md`](CHANGE_WORKFLOW.md)
