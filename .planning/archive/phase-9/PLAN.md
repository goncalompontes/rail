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
- Add a top-level note in README referencing the dual license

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
rust-version = "1.85"  # minimum supported Rust version for nightly-2025-02-01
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
- Add a `rust-toolchain.toml` at root to pin the project's Rust version for local development (nightly-2025-02-01 compatible)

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

**Verify**: Template files parse as valid YAML frontmatter (can be validated with `python3 -c "import yaml; yaml.safe_load(open('FILE'))"`).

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

**CODEOWNERS**: Default owner `@pontes` for all files. Optionally route specific areas:
```
* @pontes
/rail-core/src/ @pontes   # compiler core
/railc/src/ @pontes        # CLI
```

**FUNDING.yml**: Empty (no funding platforms). Add a comment explaining this is a CS bachelor's thesis project.

**PR template**: Include sections:
- Summary of changes
- Related issue (if applicable)
- Type of change (bug fix, new feature, docs, refactor, etc.)
- Test evidence (how was this tested?)
- Checklist (code compiles, tests pass, clippy clean, fmt applied)

**Verify**: YAML files parse correctly. Template renders as expected in GitHub preview.

---

### Step 8 — Security + Contributing Docs

**Files**: `SECURITY.md`, `CONTRIBUTING.md`
**Task**:

**SECURITY.md**:
- Reporting process: email or GitHub private vulnerability reporting
- Supported versions (only latest — pre-1.0)
- Response timeline (acknowledgment within 48h, fix within 14 days for critical)
- No bug bounty (student project)

**CONTRIBUTING.md**:
- Welcome message and project scope
- How to report bugs (link to issue templates)
- How to suggest features (link to feature request template)
- Development setup: `cargo build`, `cargo test`, `cargo clippy`, `cargo fmt`
- Coding conventions (match existing style, add tests for new code, keep clippy clean)
- PR workflow (fork → branch → commit → PR → review → merge)
- Code of conduct (link to Rust Code of Conduct or Contributor Covenant v2.1)
- Questions / discussions link

**Verify**: Markdown renders correctly. `cargo build && cargo test && cargo clippy && cargo fmt --check` are documented as the pre-PR checklist.

---

### Step 9 — README.md

**File**: `README.md`
**Task**: Dual-audience README with clear section separation:

**Top section — For model railroaders**:
- What is Rail? (one-paragraph elevator pitch: a DSL for model railroad automation)
- Hello World example (syntax highlighting: Rail → EXRAIL output)
- Quick start: install via `cargo install railc`, write a `.rail` file, compile
- DCC-EX / CommandStation integration note
- Link to language documentation

**Bottom section — For compiler enthusiasts**:
- Architecture overview (lexer → parser → HIR → MIR → EXRAIL codegen)
- Repository structure (workspace layout)
- Build from source (`cargo build --release`)
- Run tests (`cargo test`)
- Contributing (link to CONTRIBUTING.md)
- License (MIT OR Apache 2.0)
- Project status (active development, CS bachelor's thesis)

**Badges**: Add GitHub Actions CI badge, license badge, Rust version badge.

**Verify**: README renders correctly on GitHub. All links point to valid files.

---

### Step 10 — `rust-toolchain.toml` (Companion to CI)

**File**: `rust-toolchain.toml`
**Task**: Pin the Rust toolchain for local development to match CI:
```toml
[toolchain]
channel = "nightly-2025-02-01"
components = ["rustfmt", "clippy"]
```

This ensures `cargo build` and `cargo test` use the same nightly version locally and in CI.

**Verify**: `rustup show` displays the pinned toolchain from this file.

## Success Criteria

- [ ] All files listed above created with correct content
- [ ] `.gitignore` properly excludes `target/`, IDE files, OS files; does NOT exclude `Cargo.lock`
- [ ] `LICENSE-MIT` and `LICENSE-APACHE` contain standard boilerplate text
- [ ] `Cargo.toml` workspace metadata populates correctly (`cargo metadata` succeeds)
- [ ] CI workflow YAML is syntactically valid (all matrix combinations parse correctly)
- [ ] Issue templates have valid YAML frontmatter
- [ ] Dependabot config is valid YAML
- [ ] `FUNDING.yml` is valid YAML
- [ ] All markdown files render without errors
- [ ] `rust-toolchain.toml` pins the same channel used in CI

## Verification Checklist (pre-commit)

Run before committing:
- [ ] `cargo build` succeeds
- [ ] `cargo test` succeeds
- [ ] `cargo clippy -- -D warnings` passes
- [ ] `cargo fmt --check` passes
- [ ] All YAML files pass `python3 -c "import yaml; [yaml.safe_load(open(f)) for f in ['.github/dependabot.yml', '.github/FUNDING.yml', '.github/ISSUE_TEMPLATE/config.yml']]"`
- [ ] No unintended files tracked (`git status` shows only intended new files)

## Rollback Plan

All files are additive (no deletions, no behavior changes to existing Rust code). Rollback is straightforward:

```bash
git rm --cached \
  .gitignore LICENSE-MIT LICENSE-APACHE README.md \
  CONTRIBUTING.md SECURITY.md rust-toolchain.toml \
  .github/workflows/ci.yml .github/ISSUE_TEMPLATE/bug_report.md \
  .github/ISSUE_TEMPLATE/feature_request.md .github/ISSUE_TEMPLATE/config.yml \
  .github/dependabot.yml .github/CODEOWNERS .github/FUNDING.yml \
  .github/PULL_REQUEST_TEMPLATE.md
git checkout -- Cargo.toml  # revert workspace metadata
```

The only non-additive change is the `Cargo.toml` metadata which is trivially reverted.
