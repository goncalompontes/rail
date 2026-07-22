# Change-Impact Tracking System: Complete Overview

## Executive Summary

This system ensures the thesis report stays synchronized with implementation changes through:

1. **Lightweight recording** — Coding agents document changes in a structured YAML file
2. **Automated impact analysis** — A Python tool identifies affected report sections
3. **Asynchronous review** — Writing agents use accumulated records during report revision
4. **Traceability integration** — New change workflow sits on top of existing report↔code mapping

The system is **non-invasive** (doesn't modify code or report), **repository-friendly** (YAML in git), and **scalable** (works for single changes or major revisions).

---

## The Problem

Without this system:
- Coding agents implement features without recording what changed
- Writing agents either miss affected sections or spend time manually finding them
- Report claims (counts, examples, algorithms) become stale
- No audit trail of what changed and why

---

## The Solution

Three pieces working together:

### 1. Change Log (`change-log.yaml`)

A growing YAML file where coding agents record changes:

```yaml
- id: "change-2026-0722-001"
  date: "2026-07-22"
  summary: "Implement dead code elimination pass"
  affected_files:
    - path: "loco-core/src/optimizer/passes/dce.rs"
      relationship: "direct"
  concepts_affected:
    - "dead code elimination"
    - "liveness analysis"
  potentially_affected_sections:
    - id: "report.ch04.optimization"
      confidence: "definite"
      notes: "Update optimizer pass list; verify algorithm example."
  # ... more fields
```

### 2. Impact Analysis Tool (`analyze-impact.py`)

Identifies affected report sections automatically:

```bash
python3 analyze-impact.py loco-core/src/optimizer/driver.rs
# Output:
# [DEFINITE] report.ch04.optimization
# [DEFINITE] report.ch03.architecture
```

### 3. Traceability Integration

Leverages existing mappings:
- `report-to-code.yaml` (canonical) — report → code
- `code-to-report.yaml` (reverse) — code → report

Change records reference report section IDs, not duplicate metadata.

---

## Complete Workflow

### Phase 1: Change Recording (During Development)

**A coding agent completes implementation:**

```
1. Identify changed files
   git diff --name-only HEAD~1 HEAD
   
2. Run impact analysis
   python3 analyze-impact.py <files>
   
3. Record change in change-log.yaml
   - Change ID and date
   - Affected files and concepts
   - Report sections (from step 2)
   - Confidence and notes
   - Test counts and behavior changes
   
4. Optional: commit the record
   git add change-log.yaml
   git commit -m "Record change: ..."
```

**Why this works:**
- Fast (5-10 minutes per change)
- Requires no report expertise
- Tool automates the hardest part (finding affected sections)
- Changes are recorded immediately while fresh

### Phase 2: Report Revision (During Writing)

**A writing agent prepares a major report update:**

```
1. Review accumulated changes in change-log.yaml
   - Which sections are mentioned?
   - What's the confidence level?
   - What notes did the coding agent leave?
   
2. For each affected section:
   - Read the report section
   - Inspect the implementation (use file paths in change record)
   - Verify claims, examples, and counts
   - Update if needed
   - Mark reviewed in change-log.yaml
   
3. Handle unmapped concepts:
   - Update unresolved-traceability.yaml
   - Suggest which sections to expand
   - Document as future work
```

**Why this works:**
- Writing agent starts with a prioritized checklist, not blank slate
- Change notes provide implementation context
- No need to search through code manually
- Audit trail shows what was reviewed and when

---

## Design: Key Concepts

### Semantic Concepts, Not Implementation Details

Change records use **domain concepts** that a reader of the thesis would recognize:

✓ Good:
- "type specialization"
- "dead code elimination"
- "optimizer fixed-point loop"
- "error message quality"

✗ Avoid:
- "loop in dce.rs line 42"
- "HashMap iteration"
- "match statement on variant"
- "error type renamed"

This keeps records stable and meaningful as code evolves.

### Confidence Levels

Record how certain you are a section needs review:

| Level | Meaning | When | Example |
|---|---|---|---|
| `definite` | Report describes this code directly | File has "direct" relationship | Changed optimizer passes → definite report.ch04.optimization |
| `likely` | Report references this peripherally | File has "supporting" relationship | Changed helper type → likely report.ch03.architecture |
| `possible` | Impact depends on the change | File has "conceptual" relationship | Changed memory allocator → possible report.ch03.memory-model |

Writing agents prioritize "definite" sections first, review others as time permits.

### Change Record Schema

Minimal required fields:
```yaml
id: "change-YYYY-MMDD-NNN"       # Unique, stable ID
date: "YYYY-MM-DD"               # ISO date
summary: "One-line description"  # For scanning
author: "name"                   # Attribution
affected_files:                  # Files you changed
  - path: "..."
    relationship: "direct"       # or: supporting, conceptual
concepts_affected:               # High-level concepts
  - "..."
potentially_affected_sections:   # Report IDs (from impact tool)
  - id: "report.ch04.xxx"
    confidence: "definite"       # or: likely, possible
```

Optional fields add context:
```yaml
behavior_changes: [...]          # User-facing changes
tests: [...]                     # Test counts
notes: "..."                     # Guidance for writing agent
```

### No Duplication

Change records reference report IDs (`report.ch04.optimization`), not duplicate section metadata.

The **canonical mapping** stays in `report-to-code.yaml`. Changes just point to IDs.

---

## Use Cases

### Scenario 1: Bug Fix with No Report Impact

Implement a fix for a stack overflow in the type checker.

```bash
python3 analyze-impact.py loco-core/src/semantic/check/typechecker.rs
# [DEFINITE] report.ch04.type-checking

# Record change:
# - id: "change-2026-0722-001"
#   summary: "Fix stack overflow in specialization"
#   potentially_affected_sections:
#     - id: "report.ch04.type-checking"
#       confidence: "definite"
#       notes: "Bug fix only; error output now clearer. Verify error description in §4.3."
```

Writing agent reviews: "Report claims match; error message updated in example — article still accurate."

### Scenario 2: New Optimization Pass

Implement dead code elimination.

```bash
python3 analyze-impact.py \
  loco-core/src/optimizer/passes/dce.rs \
  loco-core/src/optimizer/driver.rs

# [DEFINITE] report.ch04.optimization
# [LIKELY] report.ch05.unit-tests
# [DEFINITE] report.ch03.architecture

# Record change with:
# - behavior_changes: ["binaries 3-8% smaller"]
# - tests: [{path: "...", kind: "inline", count: 12}]
# - notes for writing agent about validating performance claims
```

Writing agent:
1. Reviews §4.8 (optimization section)
2. Updates table of passes to include DCE
3. Verifies algorithm example matches code
4. Checks test count in §5.2
5. Validates performance claims (3-8%) against actual measurements
6. Marks section reviewed in change-log.yaml

### Scenario 3: Internal Refactoring

Reorganize code in the parser without behavior change.

```bash
# No impact analysis needed — no observable change
# No change record needed — report remains accurate
```

---

## Architecture

```
┌─────────────────────────────────────────────────────────┐
│ Existing Traceability System                            │
├─────────────────────────────────────────────────────────┤
│ report-to-code.yaml (canonical)                         │
│   ↓ generate-reverse.py                                 │
│ code-to-report.yaml (reverse index)                     │
└─────────────────────────────────────────────────────────┘
                       ↑
                       │ reads
                       │
        ┌──────────────────────────┐
        │ analyze-impact.py        │ ← Coding agent runs this
        └──────────────────────────┘
                       ↓
              report section IDs
                       │
                       ↓
┌─────────────────────────────────────────────────────────┐
│ Change-Impact Tracking System (NEW)                     │
├─────────────────────────────────────────────────────────┤
│ change-log.yaml                                         │
│   • Accumulated change records                          │
│   • References report IDs (not duplicating metadata)    │
│   • Growing during development                          │
│   • Consumed during report revision                     │
└─────────────────────────────────────────────────────────┘
           ↑
           │ consumed by
           │
      Writing Agent
   (during report revision)
```

---

## Files and Responsibilities

| File | Creator | Editor | Consumer |
|---|---|---|---|
| `report-to-code.yaml` | Human | Human (CLAUDE.md update) | `generate-reverse.py`, impact tool |
| `code-to-report.yaml` | Tool | — | Coding agent (via impact tool) |
| `change-log.yaml` | Coding agent | Coding agent, writing agent | Writing agent |
| `unresolved-traceability.yaml` | Human | Human (periodic) | Everyone (gap reference) |
| `analyze-impact.py` | Tool | Tool (enhancement) | Coding agent (on-demand) |

---

## Integration with Development

### For Coding Agents

1. After implementing a feature, run the impact tool
2. Take 5 minutes to add a change record
3. Push/commit if you want; it's optional
4. Continue with next task

### For Writing Agents

1. During report revision, open `change-log.yaml`
2. Start with sections marked `confidence: "definite"`
3. Use the notes to guide inspection
4. Update report as needed
5. Mark sections reviewed

### For Continuous Integration

Future enhancements (optional):
- Pre-commit hook: remind agent to record changes
- CI job: verify all changed files appear in mappings
- Report timestamp: detect stale sections vs. recent changes

---

## Advantages Over Alternatives

### Alternative: Automatic Report Rewriting

❌ Doesn't work because:
- Reports need human judgment, not automation
- Writing style and scope are editorial decisions
- Context matters (what counts as a breaking change?)

✓ This system:
- Provides data (what changed)
- Leaves decisions to humans (how to update)

### Alternative: No Tracking

❌ Causes:
- Sections go stale silently
- Writing agents waste time searching
- No audit trail of what changed

✓ This system:
- Tracks everything but lightly
- Checklist for review (faster)
- Audit trail (accountability)

### Alternative: Manual Impact Analysis

❌ Expensive and error-prone:
- Agents manually search mappings
- Easy to miss affected sections
- Time-consuming

✓ This system:
- Tool automates the search
- Fast and consistent
- Agents only add context/notes

---

## Minimal Viable Product (MVP)

To use the system immediately:

1. ✓ `change-log.yaml` (created) — where to record changes
2. ✓ `analyze-impact.py` (created) — automated impact analysis
3. ✓ `QUICK_START.md` (created) — agent checklister
4. ✓ `CHANGE_WORKFLOW.md` (created) — detailed guide
5. ✓ `code-to-report.yaml` (existing) — existing reverse mapping

That's it. The system is ready to use.

### Optional Enhancements (Future)

- Pre-commit hook to remind agents to record changes
- CI job to warn if changed files aren't in mappings
- Report timestamp tracking (detect stale sections)
- Dashboard to visualize change coverage
- Automated alerts when claims become outdated

---

## Getting Started

### For Coding Agents

1. Read: `QUICK_START.md` (5 min)
2. Use: `python3 analyze-impact.py <your-files>`
3. Record: Add entry to `change-log.yaml`

### For Writing Agents

1. Read: `CHANGE_WORKFLOW.md` § C (15 min)
2. Review: `change-log.yaml` entries since last revision
3. Update: Affected report sections
4. Mark: Sections as reviewed

### For Maintainers

1. Read: `TRACEABILITY.md` (understanding the full system)
2. Review: `unresolved-traceability.yaml` periodically
3. Update: `report-to-code.yaml` when report structure changes
4. Run: `python3 generate-reverse.py` after edits

---

## FAQ

**Q: Do I have to record every change?**
A: No. Skip internal refactoring or test-only changes. Record feature work and observable behavior changes.

**Q: What if my change doesn't appear in the report?**
A: Add it anyway with `confidence: "possible"` and note that the mapping is incomplete. The writing agent can decide whether to add it to the report.

**Q: Can I modify the change record format?**
A: Yes, but update `CHANGE_WORKFLOW.md` § A and `AGENT_WORKFLOW.md` to match. The YAML schema is at the top of `change-log.yaml`.

**Q: What if the impact analysis is wrong?**
A: Manually add/remove report IDs in your change record. The tool is a guide, not absolute.

**Q: Who reviews the changes during report revision?**
A: A human writing agent. Automation suggests which sections to check; humans decide whether to update.

**Q: Can this be automated further?**
A: Potentially, but not without losing editorial control. The system is intentionally lightweight and human-in-the-loop.

---

## Summary

The change-impact tracking system provides a **lightweight, repository-friendly way** to keep the thesis report synchronized with implementation changes.

**For coding agents:** Record changes in 5–10 minutes using a simple template.

**For writing agents:** Review accumulated changes and update affected sections during major revisions.

**For maintainers:** Track completeness and gaps via unresolved traceability.

The system is **built on top of** the existing traceability mapping, **requires no code changes**, and can be **adopted incrementally**.

Start recording changes today. Review and update the report during the next major revision.
