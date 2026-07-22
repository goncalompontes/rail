# Report–Implementation Traceability System

This directory contains the bidirectional traceability mapping between the Rail/Loco thesis report and the compiler implementation, plus tools for tracking implementation changes and their report impacts.

## Quick Navigation

### I just made a code change. What do I do?

👉 **Read: `QUICK_START.md`** (5 minutes)

Then:
1. Run: `python3 analyze-impact.py <your-changed-files>`
2. Add a record to `change-log.yaml`

### I'm revising the report and want to see what's changed in the code.

👉 **Read: `CHANGE_WORKFLOW.md` § C** (15 minutes)

Then:
1. Review `change-log.yaml`
2. For each affected section, read the change notes
3. Inspect implementation and update report
4. Mark sections as reviewed

### I need to understand the full traceability system.

👉 **Read: `TRACEABILITY.md`** (20 minutes)

Covers:
- What is bidirectional traceability?
- How to use the forward workflow (code → report)
- How to use the reverse workflow (report → code)
- How to update mappings
- What the relationship types mean

### I'm implementing a new feature and need to know if it's in the report.

👉 **Use: `code-to-report.yaml`**

Search for your implementation file path. The entry will show:
- Which report sections reference it
- What concepts are involved
- The relationship type (how closely related)

Then open `report-to-code.yaml` to see the full report section details.

---

## File Guide

| File | Purpose | Audience |
|------|---------|----------|
| **TRACEABILITY.md** | System overview, workflows, relationship types | Everyone |
| **QUICK_START.md** | Minimal workflow to record a change | Coding agents |
| **CHANGE_WORKFLOW.md** | Detailed guide to the change-impact workflow | Coding agents, writing agents |
| **report-to-code.yaml** | ✓ Canonical mapping: report sections → code | Editors, review |
| **code-to-report.yaml** | Generated reverse index: code → report sections | Coding agents, `analyze-impact.py` |
| **change-log.yaml** | Accumulated change records | Writing agents, audit trail |
| **unresolved-traceability.yaml** | Known gaps, uncertain mappings | Everyone, especially writers |
| **analyze-impact.py** | Tool to identify affected report sections | Coding agents |
| **generate-reverse.py** | Tool to regenerate `code-to-report.yaml` | Maintainers |

---

## The System

### Three Core Documents

1. **`report-to-code.yaml`** (canonical)
   - Maps report sections to implementation files
   - Human-maintained; describes what the report says
   - Run `generate-reverse.py` after editing this

2. **`code-to-report.yaml`** (generated)
   - Auto-generated reverse index
   - Maps implementation files to report sections
   - Use this to find affected report sections when code changes

3. **`change-log.yaml`** (growing)
   - Records implementation changes and their potential impacts
   - Added to incrementally as development happens
   - Reviewed by writing agents during report revisions

### Two Workflows

**Forward: "Which report sections should I review when I change code?"**
1. Run: `python3 analyze-impact.py <files>`
2. Get: list of report sections sorted by confidence
3. Record: impact in `change-log.yaml`

**Reverse: "Which code should I inspect before editing this report section?"**
1. Look up section ID in `report-to-code.yaml`
2. Read: `implementation` paths and `concepts`
3. Inspect: the actual source files
4. Verify: report claims match current code before editing

---

## Common Tasks

### I changed `loco-core/src/semantic/check/typechecker.rs`. What report sections are affected?

```bash
python3 analyze-impact.py loco-core/src/semantic/check/typechecker.rs
```

### I need to update the report section about the parser. Which implementation files should I read first?

Open `report-to-code.yaml`, search for `report.ch04.parser`, read the `implementation` paths.

### The report says "19 error kinds" but I count 22. Where's the bug?

Open `unresolved-traceability.yaml`. Search "19 error kinds" or similar. The issue is likely documented with severity and recommendation.

### I added tests to a module. Do I need to record this?

Only if the test count is claimed in the report (e.g., Table 5.2).
Example: "loco-core/src/semantic/check/typechecker.rs has 42 inline tests."
If you add more tests, record the change so the report can be updated.

### A feature I implemented isn't described anywhere in the report. What do I do?

Document it in `change-log.yaml` with `confidence: "possible"` and note:
```yaml
- id: null
  reason: "Concept not yet in report"
  section_suggestion: "report.ch06.future-work"
  notes: "Feature X would fit here..."
```

Then update `unresolved-traceability.yaml` if it's significant.

---

## For Maintainers

### After editing `report-to-code.yaml`:

```bash
python3 generate-reverse.py
git add code-to-report.yaml
```

### To audit the mapping:

Check `unresolved-traceability.yaml` for known issues.
Periodically run a full verification:

```bash
python3 generate-reverse.py --verify
```

### To update the change log format:

Edit `change-log.yaml` (schema at top) and update documentation in `CHANGE_WORKFLOW.md` § A.

---

## Design Philosophy

The system is built on these principles:

1. **One canonical source** (`report-to-code.yaml`)
   - Humans edit this; tools regenerate the reverse index
   - Prevents drift between directions

2. **Semantic concepts, not line numbers**
   - "type checking" not "line 42 of typechecker.rs"
   - Stable over time as code moves

3. **Explicit confidence levels**
   - "definite", "likely", "possible"
   - No false precision; agents know when to be skeptical

4. **Lightweight and repository-friendly**
   - YAML format works well in git
   - Additive only (no deletion of sections)
   - No automatic report modifications

5. **No duplicate effort**
   - Impact analysis tool prevents manual lookup
   - Change records reference section IDs, not full text
   - Writing agents use records as checklist, not rewrite guide

---

## Integration with CI/CD

Currently, the traceability system is manual:
- Coding agents record changes voluntarily
- Writing agents review changes manually
- No CI checks on mapping completeness

Future enhancements:
- Pre-commit hook to remind agents to record changes
- CI job to verify all changed files are in mappings
- Linting tool to check change-log YAML schema
- Report section timestamps to detect stale mappings

---

## Questions?

- **How do I record a change?** → `QUICK_START.md`
- **What's the full workflow?** → `CHANGE_WORKFLOW.md`
- **How does the mapping work?** → `TRACEABILITY.md`
- **What gaps exist?** → `unresolved-traceability.yaml`
