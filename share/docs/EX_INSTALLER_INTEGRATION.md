# EX-Installer Integration (`loco-cli install`)

`loco-cli install` compiles the current project and launches EX-Installer
(DCC-EX's own GUI tool for compiling and flashing CommandStation-EX) with the
generated EXRAIL **already selected** — no manual copy-paste, no manual
"Use Existing Config Files" browse dialog.

## Why source, and why a patch at all

EX-Installer's own GUI (`select_version_config.py`) deletes `config.h`/`my*.h`
from its product directory (`~/ex-installer/CommandStation-EX/`)
**unconditionally, every time its "Select Version/Config" screen loads** — not
just on first run (`set_product()` → `setup_local_repo("setup_local_repo")` →
`delete_config_files()`). There is no CLI flag or environment variable in the
stock tool to pre-select a config source; the only way a custom file reaches
the compile step is its own "Use Existing Config Files" browse dialog.

So `loco-cli install` patches an EX-Installer checkout with a small, additive
patch (`share/ex-installer-patch/auto-select-config.patch`) that adds exactly
one new opt-in flag, `--auto-config-dir <path>`, which does automatically
what `browse_configdir()` already does manually:
```python
self.config_path.set(path)
self.config_option.set(1)
self.set_next_config()
```
This flag is **only ever passed by `loco-cli install`**. Running the official
EX-Installer any other way — its own prebuilt binary, or its source
unpatched — behaves exactly as it does today. The patch only works against a
*source* checkout (Python bytecode inside a prebuilt binary can't be patched
this way), which is why `loco-cli install` needs one to exist.

## Getting a checkout: bring your own, or let it set one up

Two ways to give `loco-cli install` a source checkout to work with:

- **Already have one?** Pass `--ex-installer-dir /path/to/EX-Installer` once —
  it's remembered afterward (in the OS config directory, e.g.
  `~/.config/rail/ex-installer-dir` on Linux, via the `dirs` crate). Nothing
  is cloned or installed in this path; the checkout is used as-is (its own
  Python environment — `venv/` per EX-Installer's own README convention, or
  `.venv/` — is preferred for launching; falls back to `python3`/`python` on
  PATH).
- **Don't have one?** Just run `loco-cli install` — if no checkout is known
  (no flag, nothing remembered), it **prompts** before doing anything:
  ```
  No EX-Installer source checkout is set up yet. Rail's auto-select patch
  only works against source (not a pre-built binary), so `loco-cli install`
  needs one.
  Clone EX-Installer to ~/.cache/rail/ex-installer-patched and set it up
  now? (clones https://github.com/DCC-EX/EX-Installer.git, creates a venv,
  installs its Python dependencies) [Y/n]
  ```
  Saying yes clones EX-Installer, creates a venv, and installs only the
  packages actually imported at runtime (`customtkinter`, `CTkMessagebox`,
  `pygit2`, `pyserial`, `requests` — **not** the full `requirements.txt`,
  which also pulls in ~40 Sphinx/PyInstaller/spellchecker packages needed
  only to build EX-Installer's own docs/binaries, and pins an old Pillow
  that fails to build from source on newer Python). Saying no prints the
  same manual instructions (`--ex-installer-dir`, or get one from
  <https://github.com/DCC-EX/EX-Installer>) and exits without doing anything.

Either way, the resulting path is remembered — subsequent runs skip straight
to compiling and launching, no prompt, no re-clone, no re-install.

## What `loco-cli install` does, in order

1. Resolves the checkout to use (flag → remembered → prompt, as above).
2. **Applies the patch idempotently**: uses `git apply --check` / `--check -R`
   to distinguish "not yet applied" from "already applied" before touching
   anything — re-running against an already-patched checkout is a silent
   no-op here, not an error, and probing failures don't leak raw `git` error
   output to the terminal.
3. Compiles the current project to a staging directory
   (`<project>/ex-installer-staging/` by default, override with
   `--staging-dir`), and writes a placeholder `config.h` alongside the real
   generated `myAutomation.h` — EX-Installer's own validation
   (`minimum_config_files`) requires a `config.h` to exist alongside
   `myAutomation.h`, even though Rail doesn't generate hardware-level
   settings like motor shield type. Review/edit it in EX-Installer's own
   Advanced Config screen if needed.
4. Launches the checkout with `--auto-config-dir <staging_dir>`.

**Verified end-to-end** (this session, against a real EX-Installer checkout):
the confirm prompt appears and gates all cloning/setup; accepting it clones
cleanly, creates a venv, installs the curated dependency set, and applies the
patch with no leaked `git` noise; a second run correctly skips the prompt,
clone, and install entirely (remembered path only); compiling a real project
produced the expected `myAutomation.h` + `config.h`; and launching reached
full `EXInstaller()`/Tk construction both times, only failing on "couldn't
connect to display" — expected in the sandbox this was tested in (no X
server), not a defect.

## Maintenance risk

The patch is intentionally minimal (~15 lines across 3 files:
`__main__.py`, `ex_installer.py`, `select_version_config.py`), hooked into
existing, stable-looking extension points (mirrors `enable_fake_device()`'s
pattern for state, and `browse_configdir()`'s exact side effects for the
auto-select behavior) rather than rewriting control flow. Still, if upstream
EX-Installer restructures `select_version_config.py`'s `set_product()` or the
`config_option`/`config_path`/`set_next_config()` mechanism, the patch will
need updating — `git apply --check share/ex-installer-patch/auto-select-config.patch`
against a fresh EX-Installer clone is the way to notice this (a manual,
maintainer-run check, not part of `cargo test`, matching how
`share/scripts/verify-exrail-compiles.sh` is also local-only).
