# Agent Workflow: How to Use the Change-Impact System

This document is specifically for a coding agent who has just completed an implementation change and needs to know exactly what to do next.

---

## Your Task Is Complete. Now What?

You've implemented a feature, fixed a bug, or made an optimization. The thesis report needs to stay synchronized with these changes. Follow these steps to record your change so that when the report is revised, nothing is missed.

**Time required:** 5–10 minutes per change

---

## Step 1: Gather Your Changes

List the files you modified. You can use:

```bash
# If you have commits:
git diff --name-only HEAD~N HEAD  # show N commits back

# If you have uncommitted changes:
git status --porcelain

# Or just list them manually if you remember
```

Example output:
```
loco-core/src/optimizer/passes/dce.rs
loco-core/src/optimizer/driver.rs
loco-core/tests/e2e/working.rs
```

---

## Step 2: Analyze Impact

Run the impact analysis tool to find which report sections may be affected:

```bash
cd /home/pontes/rail/share/traceability/
python3 analyze-impact.py \
  ../../loco-core/src/optimizer/passes/dce.rs \
  ../../loco-core/src/optimizer/driver.rs \
  ../../loco-core/tests/e2e/working.rs
```

The output will look like:

```
======================================================================
REPORT IMPACT ANALYSIS
======================================================================

[DEFINITE] These sections definitely/likely need review:
----------------------------------------------------------------------

  • report.ch04.optimization
    chapter4 → Optimization
    Concepts: constant folding, dead code elimination, specialization
    Confidence: definite
    Files: loco-core/src/optimizer/driver.rs, loco-core/src/optimizer/passes/dce.rs

  • report.ch05.unit-tests
    chapter5 → Unit Tests
    Concepts: unit test coverage by module
    Confidence: likely
    Files: loco-core/src/optimizer/passes/dce.rs

======================================================================
SUMMARY: 2 sections affected (1 definite, 1 likely, 0 possible)
======================================================================
```

**Copy the report section IDs** (e.g., `report.ch04.optimization`, `report.ch05.unit-tests`) — you'll need these next.

---

## Step 3: Determine Your Concepts

List the **high-level semantic concepts** your changes affect. These are NOT implementation details — they're the "business logic" or "domain concepts" that a reader of the thesis would understand.

Examples:
- ✓ "dead code elimination" (semantic concept)
- ✗ "loop in dce.rs line 42" (too low-level)
- ✓ "optimizer fixed-point loop" (concept)
- ✗ "match statement" (too implementation-specific)
- ✓ "type specialization" (concept)
- ✗ "HashMap entry insertion" (too concrete)

For your dead code elimination change, the concepts might be:
- `dead code elimination`
- `liveness analysis`
- `optimizer fixed-point loop`
- `expression elimination`

---

## Step 4: Identify Tests

Count the tests you added or modified:

```bash
# Count inline tests in a file
grep -c "#\[test\]" loco-core/src/optimizer/passes/dce.rs

# Count E2E tests added
git diff HEAD~1 loco-core/tests/e2e/working.rs | grep "^+.*fn test"
```

Example:
```
Inline tests: 12
E2E tests: 2
```

---

## Step 5: Describe Behavior Changes

From the user's or reader's perspective, what changed?

Examples:
- ✓ "integer constants in expressions now folded at compile time"
- ✓ "generated EXRAIL output is 3-8% smaller for most programs"
- ✗ "iterates over the HIR twice" (too internal)
- ✓ "error messages now include suggestions for fixing missing imports"
- ✗ "removed a branch in the parser" (too technical)

For DCE:
```
- Dead code expressions are eliminated before EXRAIL lowering
- Generated EXRAIL binaries are typically 3-8% smaller
```

---

## Step 6: Open the Change Log

Open this file:
```bash
vim /home/pontes/rail/share/traceability/change-log.yaml
```

At the end (before the `# Example entry` comment if present), add your record:

```yaml
- id: "change-YYYY-MMDD-NNN"
  date: "YYYY-MM-DD"
  summary: "One line description of your change"
  author: "your-name-or-agent-id"

  affected_files:
    - path: "loco-core/src/optimizer/passes/dce.rs"
      relationship: "direct"
    - path: "loco-core/src/optimizer/driver.rs"
      relationship: "direct"

  concepts_affected:
    - "dead code elimination"
    - "liveness analysis"
    - "optimizer fixed-point loop"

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
    - "dead code expressions eliminated before EXRAIL lowering"
    - "generated binaries typically 3-8% smaller"

  potentially_affected_sections:
    - id: "report.ch04.optimization"
      reason: "Optimizer section directly describes passes and loop"
      confidence: "definite"
      notes: "Update Table 4.1 list of optimizer passes. Verify code example in §4.8 if any."
    - id: "report.ch05.unit-tests"
      reason: "12 new inline tests added to dce.rs"
      confidence: "likely"
      notes: "Table 5.2 lists test counts by module; check if count needs updating."

  notes: |
    DCE eliminates expressions computed but never used. The algorithm traces
    expression liveness through the HIR and removes dead code before lowering
    to EXRAIL. This matches the algorithm description in §4.8. Performance
    impact (3-8% binary reduction) should be validated by writing agent
    against actual measurements.
```

**Key fields to fill:**

| Field | Where it comes from |
|-------|-------------------|
| `id` | Generate: `change-YYYY-MMDD-NNN` (your date + counter) |
| `date` | Today's ISO date |
| `summary` | One line describing what you did |
| `affected_files` | From Step 1 (`git diff --name-only`) |
| `concepts_affected` | From Step 3 (domain concepts) |
| `tests` | From Step 4 (count or names) |
| `behavior_changes` | From Step 5 (user-facing changes) |
| `potentially_affected_sections` | From Step 2 (impact analysis output) |
| `confidence` | From Step 2 (DEFINITE → definite, LIKELY → likely, etc.) |
| `notes` | Guidance for the writing agent (optional but helpful) |

---

## Step 7: Relationship Type

Choose a relationship type for each changed file. Match it to your impact analysis output:

- If impact analysis says **[DEFINITE]**: use `"direct"`
- If impact analysis says **[LIKELY]**: use `"supporting"` (usually for helpers) or `"verification"` (for tests)
- If impact analysis says **[POSSIBLE]**: use `"conceptual"`

Most primary implementation changes should be `"direct"`.

---

## Step 8: Save and Optional Commit

Save the file (`:wq` in vim).

Optionally commit this change:

```bash
cd /home/pontes/rail
git add share/traceability/change-log.yaml
git commit -m "Record change: implement dead code elimination pass"
```

Or just leave it for the writing agent to batch-commit during report revision.

---

## Step 9: Verify (Optional)

Double-check your entry by running the impact analysis again:

```bash
python3 share/traceability/analyze-impact.py loco-core/src/optimizer/passes/dce.rs
```

Verify the output matches the report sections you listed.

---

## Done!

Your change is now recorded and will be picked up by the writing agent during the next report revision. The writing agent will:

1. Review your change record
2. Inspect the implementation
3. Update the report if needed
4. Mark your sections as reviewed

---

## Minimal Example (5-Minute Version)

If you're in a hurry, here's the bare minimum:

```yaml
- id: "change-2026-0722-001"
  date: "2026-07-22"
  summary: "Fix stack overflow in type checker specialization"
  author: "agent"
  affected_files:
    - path: "loco-core/src/semantic/check/typechecker.rs"
      relationship: "direct"
  concepts_affected:
    - "type specialization"
  behavior_changes:
    - "nested generics now error at depth 32 instead of crashing"
  potentially_affected_sections:
    - id: "report.ch04.type-checking"
      confidence: "definite"
  notes: "Bug fix; verify error message matches report."
```

---

## Relationship Types Quick Guide

| Relationship | Meaning | Example |
|---|---|---|
| `direct` | You changed code the report describes directly | Changed `parser/lexer.rs`, report has a Lexer section |
| `supporting` | You changed helper/utility code | Changed shared error type, multiple sections affected |
| `conceptual` | This embodies a design concept | Changed `Id<T>` pool, illustrates memory model concept |
| `verification` | Tests or CI that validates claims | Added tests to verify error message format |

Most of the time, use `direct` for primary implementation changes.

---

## Field Reference

### `id` Format

Use: `change-YYYYMMDD-NNN`

Count incrementally per day:
- 2026-07-22 first change: `change-2026-0722-001`
- 2026-07-22 second change: `change-2026-0722-002`
- 2026-07-23 first change: `change-2026-0723-001`

### Relationship Types

- `direct` — you changed this code directly
- `supporting` — changed helper/utility code
- `conceptual` — changed code that embodies a concept
- `verification` — changed tests or CI

### Confidence Levels

- `definite` — report section definitely needs review
- `likely` — section probably needs review
- `possible` — section might need review

### Test Kinds

- `inline` — inline unit tests (in the source module)
- `unit` — test module (separate file)
- `e2e` — end-to-end or integration test
- `cli` — CLI/integration test

---

## Common Issues

### "The impact analysis didn't find any affected sections."

This usually means:
1. Your file isn't in `code-to-report.yaml` yet (it's new)
2. It's a supporting file not directly mapped

In this case:
- Set `confidence: "possible"`
- Manually look up which report sections logically discuss this area
- Add them to `potentially_affected_sections`
- Note in your change record that the mapping is incomplete

### "I changed multiple unrelated things in one commit."

Split them:
- Create separate change records for each logical concept
- Use different IDs (`001`, `002`, etc.)
- Each can reference different report sections

### "My change doesn't affect anything in the report."

That's okay. Examples:
- Internal refactoring (no observable change)
- Purely internal bug fix (no user-visible effect)
- Adding a helper function that's not described in report

In these cases, you don't need to record a change.

---

## Next Steps

1. Save your change record
2. Optionally commit it
3. Continue with your next task
4. During report revision, the writing agent will review this record

---

## Where to Get Help

- **Quick reference:** `QUICK_START.md`
- **Detailed guide:** `CHANGE_WORKFLOW.md`
- **Full system overview:** `TRACEABILITY.md`
- **All files:** `README.md`
