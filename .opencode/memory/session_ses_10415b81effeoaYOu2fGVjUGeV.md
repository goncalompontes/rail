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
Create GitHub Actions CI and community configuration files for the rail compiler project at /home/pontes/rail.

Create the directory `.github/` and `.github/ISSUE_TEMPLATE/` first.

## 1. Create directories

```bash
mkdir -p .github/workflows .github/ISSUE_TEMPLATE
```

## 2. `.github/workflows/ci.yml`

```yaml
name: CI

on:
  push:
    branches: [main]
  pull_request:
    branches: [main]
  schedule:
    - cron: '0 6 * * 1'  # Weekly Monday 06:00 UTC

env:
  CARGO_TERM_COLOR: always

jobs:
  build-and-test:
    strategy:
      matrix:
        os: [ubuntu-latest, windows-latest, macos-latest]
        toolchain: [stable, nightly]
      fail-fast: false

    runs-on: ${{ matrix.os }}

    steps:
      - uses: actions/checkout@v4

      - name: Install Rust toolchain
        uses: actions-rust-lang/setup-rust-toolchain@v1
        with:
          toolchain: ${{ matrix.toolchain }}
          components: rustfmt, clippy

      - name: Build
        run: cargo build --workspace

      - name: Test
        run: cargo test --workspace

      - name: Clippy
        run: cargo clippy --workspace -- -D warnings

      - name: Format check
        run: cargo fmt --check
```

## 3. `.github/dependabot.yml`

```yaml
version: 2
updates:
  - package-ecosystem: cargo
    directory: "/"
    schedule:
      interval: monthly
    groups:
      cargo-dependencies:
        patterns:
          - "*"
    open-pull-requests-limit: 5
```

## 4. `.github/CODEOWNERS`

```
# Default owner for all files
* @pontes
```

## 5. `.github/FUNDING.yml`

```yaml
# No funding platforms — this is a CS bachelor's thesis project
```

## 6. `.github/PULL_REQUEST_TEMPLATE.md`

```markdown
## Summary

<!-- Briefly describe what this PR does -->

## Related Issue

<!-- Link to the issue this PR addresses, if applicable -->

## Type of Change

- [ ] Bug fix (non-breaking change that fixes an issue)
- [ ] New feature (non-breaking change that adds functionality)
- [ ] Breaking change (fix or feature that changes existing behavior)
- [ ] Documentation update
- [ ] Refactoring (no functional changes)
- [ ] Build/CI related

## Testing

<!-- Describe how you tested your changes -->

- [ ] `cargo build` succeeds
- [ ] `cargo test` passes
- [ ] `cargo clippy -- -D warnings` passes
- [ ] `cargo fmt --check` passes

## Additional Notes

<!-- Any additional information that reviewers should know -->
```

## 7. `.github/ISSUE_TEMPLATE/bug_report.md`

```markdown
---
name: Bug report
about: Report a bug to help us improve Rail
title: '[Bug]: '
labels: bug
assignees: ''
---

## Description

<!-- A clear and concise description of the bug -->

## Steps to Reproduce

1. Write this Rail source: `...`
2. Run command: `...`
3. See error: `...`

## Expected Behavior

<!-- What should happen instead? -->

## Actual Output

```
<!-- Paste the actual output or error message here -->
```

## Environment

- OS: [e.g. Ubuntu 24.04, macOS 15, Windows 11]
- Rust version: `rustc --version`
- Rail version: `railc --version` (if available)

## DCC-EX Hardware (if applicable)

- CommandStation version:
- Hardware:

## Additional Context

<!-- Add any other context about the problem here -->
```

## 8. `.github/ISSUE_TEMPLATE/feature_request.md`

```markdown
---
name: Feature request
about: Suggest an idea for Rail
title: '[Feature]: '
labels: enhancement
assignees: ''
---

## Problem Statement

<!-- Is your feature request related to a problem? Describe it here -->

## Proposed Solution

<!-- What should Rail do differently? What would the syntax look like? -->

## Expected EXRAIL Output

<!-- If applicable, what EXRAIL should be generated? -->
```
; Expected EXRAIL output
```

## Use Case

<!-- What model railroad scenario would this enable? -->

## Alternatives Considered

<!-- Any alternative approaches you've thought about? -->
```

## 9. `.github/ISSUE_TEMPLATE/config.yml`

```yaml
blank_issues_enabled: false
```

## Verify

```bash
echo "=== Files created ===" && ls -la .github/workflows/ .github/ISSUE_TEMPLATE/ .github/dependabot.yml .github/CODEOWNERS .github/FUNDING.yml .github/PULL_REQUEST_TEMPLATE.md
```

Return the file listing.

---

ASSISTANT:
All 8 files created successfully:

| File | Size |
|------|------|
| `.github/workflows/ci.yml` | 863 B |
| `.github/dependabot.yml` | 210 B |
| `.github/CODEOWNERS` | 40 B |
| `.github/FUNDING.yml` | 66 B |
| `.github/PULL_REQUEST_TEMPLATE.md` | 713 B |
| `.github/ISSUE_TEMPLATE/bug_report.md` | 723 B |
| `.github/ISSUE_TEMPLATE/feature_request.md` | 586 B |
| `.github/ISSUE_TEMPLATE/config.yml` | 28 B |

**Summary of what was set up:**

- **CI workflow** — Builds and tests on Ubuntu/Windows/macOS with both stable and nightly Rust, plus clippy and format checks. Runs on push/PR to `main` and weekly Monday.
- **Dependabot** — Monthly Cargo dependency updates, grouped, max 5 PRs.
- **CODEOWNERS** — `@pontes` as default owner for all files.
- **FUNDING** — Empty placeholder (thesis project, no funding platforms).
- **PR template** — Checklist with type of change and required CI verification steps.
- **Bug report template** — Structured form with environment, DCC-EX hardware, and reproduction steps.
- **Feature request template** — Structured form with EXRAIL output expectations and use case.
- **Issue config** — Blank issues disabled (forces template use).
</conversation_update>
