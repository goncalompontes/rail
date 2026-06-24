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
Create a detailed implementation plan for Phase 9 of the rail compiler at /home/pontes/rail.

## Phase 9: GitHub Repository Setup

This is a docs-only / configuration phase — no Rust code changes. All files go in the repository root or `.github/` directory.

### Decisions to trace
D-01 through D-10 from the DISCUSS.md

### Files to create

**Root level:**
- `.gitignore` — Rust + IDE + OS patterns
- `LICENSE` — Dual MIT OR Apache 2.0
- `README.md` — Both audiences: model railroaders (top) + compiler enthusiasts (bottom)
- `CONTRIBUTING.md` — How to contribute
- `SECURITY.md` — Security policy
- `Cargo.toml` — already exists, add metadata

**.github/ directory:**
- `.github/workflows/ci.yml` — GitHub Actions CI (ubuntu, windows, macos, nightly + stable)
- `.github/ISSUE_TEMPLATE/bug_report.md` — Custom bug report template
- `.github/ISSUE_TEMPLATE/feature_request.md` — Custom feature request template
- `.github/ISSUE_TEMPLATE/config.yml` — Issue template config
- `.github/dependabot.yml` — Dependabot config (monthly grouped cargo updates)
- `.github/CODEOWNERS` — Code owners
- `.github/FUNDING.yml` — Empty/no funding (CS bachelor thesis)
- `.github/PULL_REQUEST_TEMPLATE.md` — PR template

### Implementation steps

**Step 1 — .gitignore** (root)
Standard Rust .gitignore: target/, *.rs.bk, Cargo.lock (for libraries but not binaries — railc is a binary, so keep Cargo.lock), IDE files, OS files.

**Step 2 — LICENSE** (root)
MIT OR Apache 2.0 dual-license. Create LICENSE-MIT and LICENSE-APACHE with standard boilerplate, plus a LICENSE symlink or top-level notice.

**Step 3 — CI workflow** (.github/workflows/ci.yml)
Matrix: os [ubuntu-latest, windows-latest, macos-latest], toolchain [stable, nightly]
Steps: checkout, install toolchain, cargo build, cargo test, cargo clippy, cargo fmt --check
Triggers: push to main, pull_request to main, weekly schedule

**Step 4 — Issue templates** (.github/ISSUE_TEMPLATE/)
bug_report.md, feature_request.md, config.yml

**Step 5 — Dependabot** (.github/dependabot.yml)
Monthly grouped updates for cargo

**Step 6 — Community files** (.github/)
CODEOWNERS, FUNDING.yml, PULL_REQUEST_TEMPLATE.md

**Step 7 — Security + Contributing docs**
SECURITY.md, CONTRIBUTING.md

**Step 8 — README.md**
Dual-audience: model railroaders (quick start, Rail example, DCC-EX setup), compiler enthusiasts (architecture overview, build from source, contributing)

All steps have no dependencies and can run in parallel.

Return the full PLAN.md content as text.

---

ASSISTANT:
I'll start by loading context — checking existing planning state, the repo structure, and any existing files mentioned in the plan.

---

ASSISTANT:
Let me check the existing crate metadata for the Cargo.toml update.

---

ASSISTANT:
Now I have a clear picture. Let me create the comprehensive PLAN.md for Phase 9.

---

ASSISTANT:
Plan saved to `.planning/phases/phase-9/PLAN.md`. Here is the full content:

---

# Plan: Phase 9 — GitHub Repository Setup

## Overview

Set up a fully-featured GitHub repository for the Rail compiler project. This is a docs-only / configuration phase — no Rust code changes. All files go in the repository root or `.github/` directory. The workspace root `Cargo.toml` also gets metadata added.

## Requirements

- D-01: Dual-license MIT OR Apache 2.0 (Rust ecosystem standard)
- D-02: Public repository
- D-03: Default branch `main`
- D-04: Branch protection — require PR reviews (1 reviewer), CI passing, branches up-to-date, conversation resolution, block force pushes + deletions
- D-05: CI on all 3 OS (ubuntu, windows, macos) × 2 toolchains (nightly + stable), triggered by push/PR to main + weekly schedule
- D-06: Custom issue templates with domain-specific fields (Rail source, expected EXRAIL output, DCC-EX version)
- D-07: Dependabot monthly grouped cargo updates
- D-08: No funding (CS bachelor's thesis)
- D-09: Repository topics — rust, compiler, dcc-ex, model-railroad, dsl, exrail
- D-10: Dual-audience README — model railroaders (top) + compiler enthusiasts (bottom)

## Architecture Changes

All files are new — no existing files modified except `Cargo.toml` (add workspace metadata).

| File | Purpose |
|------|---------|
| `.gitignore` | Rust + IDE + OS patterns |
| `LICENSE-MIT` | MIT license text |
| `LICENSE-APACHE` | Apache 2.0 license text |
| `README.md` | Dual-audience project introduction |
| `CONTRIBUTING.md` | Contribution guidelines |
| `SECURITY.md` | Security vulnerability reporting policy |
| `rust-toolchain.toml` | Pin nightly toolchain for local dev |
| `.github/workflows/ci.yml` | GitHub Actions CI matrix |
| `.github/ISSUE_TEMPLATE/bug_report.md` | Bug report template |
| `.github/ISSUE_TEMPLATE/feature_request.md` | Feature request template |
| `.github/ISSUE_TEMPLATE/config.yml` | Issue template routing config |
| `.github/dependabot.yml` | Dependabot monthly grouped updates |
| `.github/CODEOWNERS` | Code ownership rules |
| `.github/FUNDING.yml` | Empty funding config |
| `.github/PULL_REQUEST_TEMPLATE.md` | PR template |
| `Cargo.toml` (modified) | Add workspace-level metadata |

## Implementation Steps

All steps have no dependencies and can run in parallel.

---

### Step 1 — Root .gitignore

**File**: `.gitignore`
**Task**: Create a comprehensive Rust project .gitignore covering:
- Rust build artifacts: `target/`, `**/*.rs.bk`
- `Cargo.lock` — **committed** (railc is a binary crate, so Cargo.lock should be in version control per Rust convention)
- IDE files: `.vscode/`, `.idea/`, `*.swp`, `*.swo`, `*~`
- OS files: `.DS_Store`, `Thumbs.db`
- Editor artifacts: `.directory`, `*.code-workspace`
- Tooling: `.clangd/`, `compile_commands.json`

**Verify**: `git check-ignore target/` returns the gitignore path.

---

### Step 2 — LICENSE Files

**Files**: `LICENSE-MIT`, `LICENSE-APACHE`
**Task**: Create standard license text files:
- `LICENSE-MIT` — MIT license boilerplate, copyright "Rail contributors"
- `LICENSE-APACHE` — Apache 2.0 license boilerplate (standard text from apache.org)

No `LICENSE` symlink needed — GitHub detects `LICENSE-MIT` and `LICENSE-APACHE` automatically and shows "MIT OR Apache-2.0" in the repo header.

**Verify**: GitHub displays "MIT OR Apache-2.0" license badge in repo header after push.

---

### Step 3 — Cargo.toml Workspace Metadata

**File**: `Cargo.toml` (modified)
**Task**: Add `[workspace.package]` section with shared metadata:
```toml
[workspace.package]
version = "0.0.0"
edition = "2024"
license = "MIT OR Apache-2.0"
authors = ["Rail contributors"]
description = "Rail DSL compiler — a domain-specific language for model railroad automation targeting DCC-EX CommandStation"
homepage = "https://github.com/pontes/rail"
repository = "https://github.com/pontes/rail"
rust-version = "1.85"
```

Update `rail-core/Cargo.toml` and `railc/Cargo.toml` to use `version.workspace = true`, `edition.workspace = true`, `license.workspace = true`.

**Verify**: `cargo metadata --format-version 1` shows the new fields correctly.

---

### Step 4 — CI Workflow

**File**: `.github/workflows/ci.yml`
**Task**: GitHub Actions CI with matrix build:
- **Strategy matrix**: `os: [ubuntu-latest, windows-latest, macos-latest]`, `toolchain: [stable, nightly]`
- **Steps**: checkout → install Rust toolchain → `cargo build` → `cargo test` → `cargo clippy -- -D warnings` → `cargo fmt --check`
- **Triggers**: `push: branches: [main]`, `pull_request: branches: [main]`, `schedule: cron: '0 6 * * 1'` (weekly Monday 06:00 UTC)
- Use `actions-rust-lang/setup-rust-toolchain@v1` for toolchain installation
- **Timeout**: 30 minutes per job

**Verify**: CI can be validated only after pushing to GitHub (no local verification). Dry-run check: `act -j ci` if act is available.

---

### Step 5 — Issue Templates

**Files**:
- `.github/ISSUE_TEMPLATE/bug_report.md`
- `.github/ISSUE_TEMPLATE/feature_request.md`
- `.github/ISSUE_TEMPLATE/config.yml`

**Task**: Create issue templates with domain-specific fields:

**Bug report template fields**:
- Title: `[Bug]: `
- Rail source code (if applicable)
- Expected EXRAIL output
- Actual output / error message
- DCC-EX version / hardware (if applicable)
- Rust version (`rustc --version`)
- OS/environment
- Steps to reproduce

**Feature request template fields**:
- Title: `[Feature]: `
- Is this related to the Rail language, the compiler, or EXRAIL codegen?
- Proposed behavior
- Motivation / use case
- Alternative approaches considered

**Config**: Route blank issues to a docs page or discussion.

**Verify**: Template files parse as valid YAML frontmatter (`python3 -c "import yaml; yaml.safe_load(open('FILE'))"`).

---

### Step 6 — Dependabot

**File**: `.github/dependabot.yml`
**Task**: Configure Dependabot for monthly grouped cargo dependency updates:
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

**Verify**: `python3 -c "import yaml; yaml.safe_load(open('.github/dependabot.yml'))"` passes.

---

### Step 7 — Community Files

**Files**:
- `.github/CODEOWNERS`
- `.github/FUNDING.yml`
- `.github/PULL_REQUEST_TEMPLATE.md`

**Task**:

**CODEOWNERS**: Default owner `@pontes` for all files:
```
* @pontes
```

**FUNDING.yml**: Empty (no funding platforms). Add a comment explaining this is a CS bachelor's thesis project.

**PR template**: Include sections:
- Summary of changes
- Related issue (if applicable)
- Type of change (bug fix, new feature, docs, refactor, etc.)
- Test evidence (how was this tested?)
