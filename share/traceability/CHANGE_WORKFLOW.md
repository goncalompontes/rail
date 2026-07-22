# Change-Impact Tracking Workflow

This document explains how to record implementation changes and track their impact on the thesis report, enabling synchronized updates during major revisions.

## Overview

The workflow operates in two phases:

1. **Change Recording** (during development): Coding agents record changes and analyze their potential report impact.
2. **Report Revision** (during writing): Writing agents review accumulated changes and update affected sections.

The system is built on top of the existing bidirectional traceability mapping:
- `report-to-code.yaml` (canonical) — report sections → implementation
- `code-to-report.yaml` (generated) — implementation → report sections
- `change-log.yaml` (growing) — accumulated changes → report impacts

## A. Recording a Change

After implementing a feature or fixing a bug, record its impact in the change log.

### Step 1: Analyze the Changed Files

Identify which files you changed. Typically these are in:
- `loco-core/src/` — compiler implementation
- `loco-cli/src/` — CLI tooling
- Test files (`loco-core/tests/`, `loco-cli/tests/`)
- Documentation under `share/docs/`

### Step 2: Determine Implementation Concepts

List the high-level semantic concepts your changes affect. Examples:
- "type checking"
- "hardware allocation"
- "optimization passes"
- "name resolution"
- "error reporting"

These concepts should match terms in the report or in `report-to-code.yaml`.

### Step 3: Run Impact Analysis

Use the provided impact analysis tool to identify potentially affected report sections:

```bash
cd share/traceability/
python3 analyze-impact.py ../../loco-core/src/optimizer/driver.rs ../../loco-core/src/optimizer/passes/const_fold.rs
```

Output will show:
- **[DEFINITE]** — sections that directly describe the code you changed
- **[LIKELY]** — sections that reference it peripherally
- **[POSSIBLE]** — sections where the impact is uncertain

### Step 4: Create or Update the Change Record

Add an entry to `change-log.yaml` following this structure:

```yaml
- id: "change-YYYY-MMDD-NNN"          # Unique ID: date + counter (001, 002, ...)
  date: "YYYY-MM-DD"                   # ISO date
  summary: "One-line description"      # What was changed
  author: "Your name or agent ID"      # Who made the change

  # Files changed (from your `git diff` or `git status`)
  affected_files:
    - path: "loco-core/src/optimizer/driver.rs"
      relationship: "direct"           # direct, supporting, conceptual, verification

  # High-level semantic concepts (domain terms, not implementation details)
  concepts_affected:
    - "optimizer fixed-point loop"
    - "constant folding"
    - "dead code elimination"

  # Which implementation modules/subsystems were touched
  # (helps future developers understand scope)
  implementation_areas:
    - "optimizer/passes"
    - "semantic/ir"

  # Tests added or modified
  tests:
    - path: "loco-core/src/optimizer/passes/const_fold.rs"
      kind: "inline"  # inline, e2e, unit, cli
      count: 5        # number of test functions/cases added
    - path: "loco-core/tests/e2e/working.rs"
      kind: "e2e"
      added: true     # true if new test added, omit if modified

  # What changed in behavior (breaking, non-breaking, performance, etc.)
  behavior_changes:
    - "integer constants in conditionals now folded at compile time"
    - "generated EXRAIL may be 2-5% smaller"

  # Report sections potentially affected (from analyze-impact.py output)
  # Reference existing report.*.* IDs from report-to-code.yaml
  potentially_affected_sections:
    - id: "report.ch04.optimization"
      reason: "Optimization chapter describes this pass directly"
      confidence: "definite"    # definite, likely, possible
      notes: "Update code example in §4.8 if folding output differs"

    - id: "report.ch05.unit-tests"
      reason: "New inline tests added to const_fold.rs"
      confidence: "likely"
      notes: "Test count in Table 5.2 may need updating"

  # Report review status (tracks which sections have been inspected)
  report_review_status:
    - section_id: "report.ch04.optimization"
      reviewed: false
      reviewed_date: null
      reviewer: null

  # Additional guidance for report writing agents
  notes: |
    The constant folding pass implements the algorithm described in §4.8.
    Verify that the example code listing still produces correct output.
    Consider adding a note about performance impact (2-5% binary reduction).

  # Git references (optional, filled in by post-hooks if available)
  git_branch: "feature/const-fold"
  git_commit: null  # commit hash, if available
```

### Important Fields

| Field | Purpose |
|-------|---------|
| `id` | Stable unique identifier — use `change-YYYYMMDD-NNN` format |
| `summary` | One-line description for quick scanning |
| `concepts_affected` | **Semantic**, not implementation — what the user/report would call it |
| `potentially_affected_sections` | Report IDs from `report-to-code.yaml` — use the tool output |
| `confidence` | How certain you are the section needs review (definite/likely/possible) |
| `behavior_changes` | What the user / reader of the report should know about |

### Minimal Example

For a small change, the minimal record is:

```yaml
- id: "change-2026-0722-001"
  date: "2026-07-22"
  summary: "Fix stack overflow error in type checker specialization"
  author: "coding-agent"
  affected_files:
    - path: "loco-core/src/semantic/check/typechecker.rs"
      relationship: "direct"
  concepts_affected:
    - "type specialization"
  potentially_affected_sections:
    - id: "report.ch04.type-checking"
      confidence: "definite"
  notes: "Bug fix with no behavior change; report text remains accurate."
```

### When NOT to Record

Skip recording if:
- The change is internal refactoring with no observable behavior change
- The change is test-only and does not affect implementation
- The change is documentation-only and not code

In these cases, the traceability system doesn't need updating.

---

## B. Performing Impact Analysis

Impact analysis identifies which report sections a code change may affect.

### Automated Analysis

Use the provided Python script:

```bash
cd share/traceability/
python3 analyze-impact.py \
  ../../loco-core/src/semantic/check/typechecker.rs \
  ../../loco-core/src/error.rs
```

The script:
1. Looks up each file in `code-to-report.yaml`
2. Extracts the report section IDs it maps to
3. Shows confidence levels based on relationship types:
   - **direct** → **definite** (report describes this code)
   - **supporting** → **likely** (report references it)
   - **conceptual** → **possible** (only if framing changes)
   - **verification** → **likely** (tests may need description updates)

### Manual Analysis

If the script is not available:

1. Open `code-to-report.yaml`
2. Search for your changed file path (e.g., `loco-core/src/parser/lexer.rs`)
3. Read the `concept` list to understand what the file does
4. Collect all `report.*.*.id` values listed in the entry
5. Open `report-to-code.yaml` and look up each report ID to understand the section's scope

### Interpreting Results

**Definite impact** (e.g., "direct" relationship):
- The report explicitly describes this code
- The section almost certainly needs review
- Check if code examples, algorithm descriptions, or claims match the current implementation

**Likely impact** (e.g., "supporting" relationship):
- The report references or uses this code peripherally
- The section may need review depending on the nature of the change
- If your change is internal refactoring, likely not affected
- If your change is behavioral, likely affected

**Possible impact** (e.g., "conceptual" relationship):
- The report discusses a design concept this code embodies
- Impact depends on whether the conceptual framing changed
- Only affects the section if the explanation or design rationale changed

---

## C. Consuming Change Records During Report Revision

When preparing a major report revision, use accumulated change records to prioritize which sections to review.

### Step 1: Gather Change Records

All recorded changes are in `change-log.yaml`. Filter by date or category:

```bash
# View all changes since last revision
grep -A 20 "date: \"2026-07" share/traceability/change-log.yaml

# View changes by concept (requires manual parsing of YAML)
# Example: find all entries mentioning "optimization"
grep -B 5 "optimization" share/traceability/change-log.yaml | grep "^  - id:"
```

### Step 2: Build Report Section Review Map

For each potentially affected report section ID, collect:
- All change records that reference it
- The confidence level of each reference
- Any notes or behavior changes listed

Example workflow:

```bash
# Query all changes affecting report.ch04.optimization
grep -B 10 'id: "report.ch04.optimization"' change-log.yaml
```

### Step 3: Review and Update Sections

For each affected section:

1. **Read the change record's notes** — the coding agent may have provided specific guidance
2. **Read the report section** — understand what claims it makes
3. **Inspect the implementation** — use `git show` or direct file inspection to verify:
   - Code examples still match current implementation
   - Algorithm descriptions are accurate
   - Numerical claims (counts, complexity) are correct
4. **Update the report** if claims, examples, or descriptions are outdated
5. **Mark the section as reviewed** (see Section D below)

### Step 4: Detect Unaddressed Concepts

Some implementation changes may affect concepts that appear nowhere in the report. These are candidates for:
- Expanding existing sections
- Adding new subsections
- Adding to future work
- Documenting as intentional gaps

See Section E below for handling unmapped concepts.

---

## D. Marking a Report Section as Reviewed

After reviewing a report section against changes, update the change log to record this.

In `change-log.yaml`, for each reviewed section, update:

```yaml
  report_review_status:
    - section_id: "report.ch04.optimization"
      reviewed: true
      reviewed_date: "2026-07-22"
      reviewer: "human-name-or-agent-id"
```

Set:
- `reviewed: true` — section has been inspected
- `reviewed_date: "YYYY-MM-DD"` — ISO date of review
- `reviewer: "name"` — who reviewed it

This creates an audit trail and prevents redundant reviews.

---

## E. Handling Unmapped Concepts

Sometimes an implementation change affects a concept that is either:
1. Not currently described in the report
2. Described under a different semantic name

### Detecting Unmapped Concepts

After recording a change, ask:
> "Does any part of my `concepts_affected` list lack a corresponding report section ID in `potentially_affected_sections`?"

If yes, the concept may be unmapped.

### Options for Unmapped Concepts

1. **Extend an existing section** — If the concept is related to an existing report section, add a note in `potentially_affected_sections` suggesting which section to expand.

   ```yaml
   - id: "report.ch04.optimization"
     reason: "Consider expanding this section to cover specialization limits"
     confidence: "possible"
     notes: "Our specialized procedure depth limit (32) is now enforced but not discussed in report."
   ```

2. **Add to future work** — If the concept is interesting but beyond the current report scope, note it:

   ```yaml
   - id: null
     reason: "Concept not yet in report"
     section_suggestion: "report.ch06.future-work"
     notes: "Consider mentioning procedure inlining heuristics as future optimization opportunity."
   ```

3. **Update unresolved traceability** — Add an entry to `unresolved-traceability.yaml` documenting the gap:

   ```yaml
   - issue: "Hardware allocator optimization pass not fully described"
     detail: "Changes to the allocator at optimizer/passes/allocate.rs affect VPIN assignment,
       but the report only briefly mentions allocation in §4.7."
     severity: "low"
     recommendation: "Consider expanding §3.7 (Hardware Configuration) to include allocator algorithm."
   ```

---

## F. Example Workflow: Complete Scenario

### Scenario: A coding agent implements a new optimization pass

**Agent's work:**
1. Implements dead code elimination in `loco-core/src/optimizer/passes/dce.rs`
2. Adds 12 inline tests
3. Updates `optimizer/driver.rs` to call the new pass
4. Adds 2 E2E tests to verify output

**Step 1: Analyze Impact**
```bash
python3 analyze-impact.py \
  loco-core/src/optimizer/passes/dce.rs \
  loco-core/src/optimizer/driver.rs
```

Output:
```
[DEFINITE]
  • report.ch04.optimization
    Confidence: definite
    Files: loco-core/src/optimizer/driver.rs

[LIKELY]
  • report.ch05.unit-tests
    Confidence: likely
    Files: loco-core/src/optimizer/passes/dce.rs
```

**Step 2: Record the Change**
```yaml
- id: "change-2026-0722-005"
  date: "2026-07-22"
  summary: "Implement dead code elimination optimizer pass"
  author: "coding-agent"
  affected_files:
    - path: "loco-core/src/optimizer/passes/dce.rs"
      relationship: "direct"
    - path: "loco-core/src/optimizer/driver.rs"
      relationship: "direct"
  concepts_affected:
    - "dead code elimination"
    - "optimizer fixed-point loop"
    - "liveness analysis"
  implementation_areas:
    - "optimizer/passes"
    - "optimizer/driver"
  tests:
    - path: "loco-core/src/optimizer/passes/dce.rs"
      kind: "inline"
      count: 12
    - path: "loco-core/tests/e2e/working.rs"
      kind: "e2e"
      added: true
  behavior_changes:
    - "dead HIR expressions are now eliminated before lowering"
    - "generated EXRAIL may be 3-8% smaller for code with conditional branches"
  potentially_affected_sections:
    - id: "report.ch04.optimization"
      reason: "Section describes optimizer driver and passes; DCE is a new pass"
      confidence: "definite"
      notes: "Update Table 4.1 to list DCE. Consider updating §4.8 code example."
    - id: "report.ch05.unit-tests"
      reason: "12 new inline tests added to dce.rs"
      confidence: "likely"
      notes: "Table 5.2 lists test counts by module; may need updating."
  notes: |
    DCE uses liveness analysis to eliminate expressions that are computed
    but never used. The algorithm is simple but effective. Report §4.8
    lists all passes; verify that DCE is mentioned. Performance claims
    about binary reduction (3-8%) should be validated by the writing agent
    against actual measurements.
```

---

## G. Quick Reference: When to Record What

| Situation | Record? | What to Include |
|-----------|---------|-----------------|
| New feature implementation | ✓ Yes | Affected files, concepts, report sections, tests, behavior changes |
| Bug fix with behavior change | ✓ Yes | Brief description, affected sections, confidence level |
| Bug fix, internal only | ✗ No | Not necessary — no observable change to document |
| Refactoring, no behavior change | ✗ No | Not necessary — report remains accurate |
| Test addition only | ✗ No | Tests alone don't require change recording |
| Documentation update | ✗ No | Update report directly, not change log |
| Optimization with measurable improvement | ✓ Yes | Affected sections, performance claims, tests |
| New error message type | ✓ Yes | If report discusses error handling; update error count |

---

## Summary

The change-impact workflow is designed to be **lightweight** and **non-intrusive**:

1. **Coding agents** record changes in a structured YAML log
2. **Impact analysis** is automated via a Python script
3. **Report sections** are referenced by ID, not duplicated
4. **Writing agents** use the log as a review checklist during major revisions
5. **Unmapped concepts** are tracked in unresolved traceability for future work

The system is **repository-friendly**:
- Simple YAML format suitable for version control
- Additive only (never deletes report sections)
- No automatic report modifications
- Minimal overhead per change
- Human-readable for audit trails

---

## Related Documentation

- `TRACEABILITY.md` — bidirectional report↔code mapping
- `report-to-code.yaml` — canonical report → implementation mapping
- `code-to-report.yaml` — reverse index (implementation → report)
- `unresolved-traceability.yaml` — known gaps and uncertain mappings
- `analyze-impact.py` — automated impact analysis tool
