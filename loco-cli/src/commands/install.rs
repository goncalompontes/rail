//! `loco-cli install` — compile the current project and launch a patched
//! copy of EX-Installer with the generated EXRAIL pre-selected.
//!
//! Rail's auto-select patch only works against a *source* checkout of
//! EX-Installer (Python bytecode inside a prebuilt binary can't be patched
//! this way). If the user already has one, `--ex-installer-dir` points at it
//! directly (remembered afterward). Otherwise this prompts before doing
//! anything — clone/venv/dependency setup is never done silently. See
//! `share/ex-installer-patch/auto-select-config.patch` and
//! `share/docs/EX_INSTALLER_INTEGRATION.md` for the full rationale.

use std::fs;
use std::path::{Path, PathBuf};
use std::process::{self, Command};

use colored::Colorize;
use dialoguer::Confirm;

use super::build::compile_to_dir;

/// The patch that adds `--auto-config-dir` to EX-Installer, embedded at
/// compile time so this binary doesn't depend on being run from within a
/// Rail source checkout.
const AUTO_SELECT_PATCH: &str =
    include_str!("../../../share/ex-installer-patch/auto-select-config.patch");

/// A minimal placeholder `config.h` — Rail doesn't generate hardware-level
/// CommandStation-EX settings (motor shield type, etc.), but EX-Installer's
/// own validation requires *some* config.h to exist alongside myAutomation.h.
const DEFAULT_CONFIG_H: &str = include_str!("../../../share/ex-installer-patch/default-config.h");

const EX_INSTALLER_HOMEPAGE: &str = "https://github.com/DCC-EX/EX-Installer";
const EX_INSTALLER_REPO_URL: &str = "https://github.com/DCC-EX/EX-Installer.git";

/// Default staging directory when `--staging-dir` isn't given.
fn default_staging_dir(project_dir: &Path) -> PathBuf {
    project_dir.join("ex-installer-staging")
}

pub fn run(project_dir: &str, staging_dir: Option<&str>, ex_installer_dir: Option<&str>) {
    let project_dir = Path::new(project_dir);
    let staging_dir = staging_dir
        .map(PathBuf::from)
        .unwrap_or_else(|| default_staging_dir(project_dir));

    let ex_installer_dir = resolve_ex_installer_dir(ex_installer_dir.map(PathBuf::from));

    ensure_patch_applied(&ex_installer_dir);

    println!("{} Compiling project...", "==>".cyan().bold());
    let result = compile_to_dir(project_dir, &staging_dir);
    println!("   Procedures: {}", result.proc_count);
    println!("   Device allocations: {}", result.device_allocations);
    println!("   Output: {}", result.header_path.display());

    write_config_h(&staging_dir);

    let python = find_python_for(&ex_installer_dir);

    println!("{} Launching EX-Installer...", "==>".cyan().bold());
    Command::new(&python)
        .arg("-m")
        .arg("ex_installer")
        .arg("--auto-config-dir")
        .arg(&staging_dir)
        .current_dir(&ex_installer_dir)
        .spawn()
        .unwrap_or_else(|e| {
            eprintln!(
                "{} failed to launch EX-Installer with {}: {e}\n\
                 Make sure its own Python dependencies are installed \
                 (see its README's \"Running EX-Installer\" section).",
                "error:".red().bold(),
                python.display()
            );
            process::exit(1);
        });

    println!();
    println!(
        "{} EX-Installer is starting with your compiled EXRAIL pre-selected.",
        "✓".green().bold()
    );
    println!("   Select EX-CommandStation, then your board and version as normal —");
    println!("   the configuration file step will already point at:");
    println!("     {}", staging_dir.display());
}

/// Resolves which EX-Installer source checkout to use, in priority order:
/// an explicit `--ex-installer-dir`, then a remembered path from a previous
/// run, then (only if neither is available/valid) an explicit prompt asking
/// permission to clone and set one up. Never clones/installs anything
/// without asking first.
fn resolve_ex_installer_dir(cli_flag: Option<PathBuf>) -> PathBuf {
    if let Some(dir) = cli_flag {
        if !looks_like_ex_installer_checkout(&dir) {
            eprintln!(
                "{} {} doesn't look like an EX-Installer source checkout \
                 (missing ex_installer/__main__.py). Get EX-Installer from {EX_INSTALLER_HOMEPAGE} \
                 and point --ex-installer-dir at where you cloned it.",
                "error:".red().bold(),
                dir.display()
            );
            process::exit(1);
        }
        remember_ex_installer_dir(&dir);
        return dir;
    }

    if let Some(dir) = load_remembered_ex_installer_dir() {
        if looks_like_ex_installer_checkout(&dir) {
            return dir;
        }
        // Remembered path no longer looks valid (moved/deleted) — fall
        // through to the prompt rather than hard-erroring.
    }

    prompt_and_set_up_ex_installer()
}

/// Asks the user whether to clone and set up a managed EX-Installer
/// checkout, since none was found. Only clones/creates a venv/installs
/// dependencies if the user says yes.
fn prompt_and_set_up_ex_installer() -> PathBuf {
    let managed_dir = managed_ex_installer_dir().unwrap_or_else(|| {
        eprintln!(
            "{} could not determine a cache directory to set up EX-Installer in",
            "error:".red().bold()
        );
        process::exit(1);
    });

    println!(
        "{} No EX-Installer source checkout is set up yet. Rail's auto-select \
         patch only works against source (not a pre-built binary), so `loco-cli \
         install` needs one.",
        "==>".cyan().bold()
    );
    if !Confirm::new()
        .with_prompt(format!(
            "Clone EX-Installer to {} and set it up now? (clones {EX_INSTALLER_REPO_URL}, \
             creates a venv, installs its Python dependencies)",
            managed_dir.display()
        ))
        .default(true)
        .interact()
        .unwrap_or(false)
    {
        println!();
        print_not_found_instructions();
        process::exit(1);
    }

    if !managed_dir.join(".git").exists() {
        fs::create_dir_all(managed_dir.parent().expect("managed_dir has a parent")).unwrap_or_else(
            |e| {
                eprintln!(
                    "{} could not create cache directory: {e}",
                    "error:".red().bold()
                );
                process::exit(1);
            },
        );
        println!("{} Cloning EX-Installer...", "==>".cyan().bold());
        run_checked(
            Command::new("git")
                .args(["clone", EX_INSTALLER_REPO_URL])
                .arg(&managed_dir),
            "clone EX-Installer",
        );
    }

    let venv_dir = managed_dir.join(".venv");
    if !venv_python_path(&venv_dir).exists() {
        let python = find_python().unwrap_or_else(|| {
            eprintln!(
                "{} Python 3 was not found on PATH — install Python 3 and retry.",
                "error:".red().bold()
            );
            process::exit(1);
        });
        println!(
            "{} Installing EX-Installer's Python dependencies (this may take a while)...",
            "==>".cyan().bold()
        );
        run_checked(
            Command::new(&python).args(["-m", "venv"]).arg(&venv_dir),
            "create Python virtual environment",
        );
        let venv_pip = if cfg!(windows) {
            venv_dir.join("Scripts").join("pip.exe")
        } else {
            venv_dir.join("bin").join("pip")
        };
        // Install only the packages actually imported at runtime (confirmed
        // by grepping ex_installer/*.py's top-level imports), unpinned
        // rather than `-r requirements.txt`'s exact 2024-era pins —
        // requirements.txt also drags in ~40 Sphinx/PyInstaller/spellchecker
        // packages only needed to build EX-Installer's own docs/binaries,
        // and its pinned Pillow version fails to build from source on newer
        // Python. Letting pip pick current compatible versions is more
        // robust across the range of Python versions Rail users will have.
        run_checked(
            Command::new(&venv_pip)
                .args([
                    "install",
                    "customtkinter",
                    "CTkMessagebox",
                    "pygit2",
                    "pyserial",
                    "requests",
                ])
                .current_dir(&managed_dir),
            "install EX-Installer's Python dependencies",
        );
    }

    remember_ex_installer_dir(&managed_dir);
    managed_dir
}

/// Where `loco-cli install` clones EX-Installer to if the user agrees to a
/// managed setup, rather than pointing at one they already have.
fn managed_ex_installer_dir() -> Option<PathBuf> {
    Some(dirs::cache_dir()?.join("rail").join("ex-installer-patched"))
}

fn print_not_found_instructions() {
    eprintln!(
        "{} No EX-Installer checkout available.",
        "error:".red().bold()
    );
    eprintln!();
    eprintln!("Either let this command set one up next time, or point it at a checkout");
    eprintln!("you already have:");
    eprintln!();
    eprintln!("  loco-cli install --ex-installer-dir /path/to/EX-Installer");
    eprintln!();
    eprintln!("(see {EX_INSTALLER_HOMEPAGE} if you don't have one; either path is");
    eprintln!("remembered after the first successful run)");
}

/// Where the user's EX-Installer checkout path is remembered between runs.
fn remembered_ex_installer_dir_path() -> Option<PathBuf> {
    Some(dirs::config_dir()?.join("rail").join("ex-installer-dir"))
}

fn load_remembered_ex_installer_dir() -> Option<PathBuf> {
    let path = remembered_ex_installer_dir_path()?;
    let content = fs::read_to_string(path).ok()?;
    let trimmed = content.trim();
    (!trimmed.is_empty()).then(|| PathBuf::from(trimmed))
}

fn remember_ex_installer_dir(dir: &Path) {
    let Some(path) = remembered_ex_installer_dir_path() else {
        return;
    };
    if let Some(parent) = path.parent() {
        let _ = fs::create_dir_all(parent);
    }
    let _ = fs::write(path, dir.to_string_lossy().as_bytes());
}

fn looks_like_ex_installer_checkout(dir: &Path) -> bool {
    dir.join("ex_installer").join("__main__.py").exists()
}

/// Finds a Python interpreter to run the checkout with — prefers a venv
/// inside the checkout itself (`.venv/` for a managed setup, or `venv/` per
/// EX-Installer's own README convention for a user-provided one), falling
/// back to whatever `python3`/`python` is on PATH.
fn find_python_for(ex_installer_dir: &Path) -> PathBuf {
    for venv_name in [".venv", "venv"] {
        let candidate = venv_python_path(&ex_installer_dir.join(venv_name));
        if candidate.exists() {
            return candidate;
        }
    }
    PathBuf::from(find_python().unwrap_or_else(|| {
        eprintln!(
            "{} Python 3 was not found on PATH, and no venv/.venv was found inside {} — \
             set up EX-Installer's own Python environment first (see its README).",
            "error:".red().bold(),
            ex_installer_dir.display()
        );
        process::exit(1);
    }))
}

/// Finds a usable Python 3 interpreter on PATH — tries `python3` first (the
/// conventional name on Linux/macOS), then `python` (common on Windows).
fn find_python() -> Option<String> {
    for candidate in ["python3", "python"] {
        if Command::new(candidate)
            .arg("--version")
            .output()
            .is_ok_and(|out| out.status.success())
        {
            return Some(candidate.to_string());
        }
    }
    None
}

/// Path to the interpreter inside a venv, accounting for Windows' different
/// venv layout (`Scripts\python.exe` vs. `bin/python`).
fn venv_python_path(venv_dir: &Path) -> PathBuf {
    if cfg!(windows) {
        venv_dir.join("Scripts").join("python.exe")
    } else {
        venv_dir.join("bin").join("python")
    }
}

/// Applies Rail's auto-select patch to an existing EX-Installer checkout, if
/// not already applied. Idempotent: uses `git apply --check`/`--check -R` to
/// distinguish "not yet applied" from "already applied" rather than
/// guessing from file contents, so re-running `loco-cli install` against an
/// already-patched checkout is a no-op here, not an error.
fn ensure_patch_applied(ex_installer_dir: &Path) {
    let patch_path = write_patch_file();

    // Probing `--check` runs are expected to fail on the not-applied-yet /
    // already-applied paths — capture their output instead of inheriting
    // stdio so git's own "patch does not apply" noise doesn't print before
    // we've even decided what to do.
    let already_applied = Command::new("git")
        .args(["apply", "--check", "-R"])
        .arg(&patch_path)
        .current_dir(ex_installer_dir)
        .output()
        .map(|out| out.status.success())
        .unwrap_or(false);
    if already_applied {
        return;
    }

    let can_apply = Command::new("git")
        .args(["apply", "--check"])
        .arg(&patch_path)
        .current_dir(ex_installer_dir)
        .output()
        .map(|out| out.status.success())
        .unwrap_or(false);
    if !can_apply {
        eprintln!(
            "{} could not apply Rail's auto-select patch to {} — it may be an \
             incompatible EX-Installer version. See share/docs/EX_INSTALLER_INTEGRATION.md \
             for the patch's maintenance notes.",
            "error:".red().bold(),
            ex_installer_dir.display()
        );
        process::exit(1);
    }

    println!(
        "{} Applying Rail's auto-select patch to {}...",
        "==>".cyan().bold(),
        ex_installer_dir.display()
    );
    run_checked(
        Command::new("git")
            .args(["apply"])
            .arg(&patch_path)
            .current_dir(ex_installer_dir),
        "apply Rail's auto-select patch",
    );
}

/// Writes the embedded patch out to a stable cache location so `git apply`
/// has a real file to work with — this is just persisting Rail's own
/// bundled data file, not installing any third-party software.
fn write_patch_file() -> PathBuf {
    let dir = dirs::cache_dir()
        .unwrap_or_else(std::env::temp_dir)
        .join("rail");
    fs::create_dir_all(&dir).unwrap_or_else(|e| {
        eprintln!(
            "{} could not create cache directory: {e}",
            "error:".red().bold()
        );
        process::exit(1);
    });
    let path = dir.join("auto-select-config.patch");
    fs::write(&path, AUTO_SELECT_PATCH).unwrap_or_else(|e| {
        eprintln!("{} could not write patch file: {e}", "error:".red().bold());
        process::exit(1);
    });
    path
}

/// Writes the placeholder `config.h` into the staging directory — see
/// `DEFAULT_CONFIG_H`'s doc comment for why this is needed at all.
fn write_config_h(staging_dir: &Path) {
    let dest = staging_dir.join("config.h");
    fs::write(&dest, DEFAULT_CONFIG_H).unwrap_or_else(|e| {
        eprintln!(
            "{} could not write {}: {e}",
            "error:".red().bold(),
            dest.display()
        );
        process::exit(1);
    });
}

/// Runs `cmd`, exiting with a clear error if it fails to start or exits
/// non-zero.
fn run_checked(cmd: &mut Command, action: &str) {
    let status = cmd.status().unwrap_or_else(|e| {
        eprintln!("{} failed to {action}: {e}", "error:".red().bold());
        process::exit(1);
    });
    if !status.success() {
        eprintln!(
            "{} failed to {action} (exit code {:?})",
            "error:".red().bold(),
            status.code()
        );
        process::exit(1);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn default_staging_dir_is_under_project_dir() {
        let dir = default_staging_dir(Path::new("/some/project"));
        assert_eq!(dir, Path::new("/some/project/ex-installer-staging"));
    }

    #[test]
    fn venv_python_path_matches_current_platform_layout() {
        let path = venv_python_path(Path::new("/venv"));
        if cfg!(windows) {
            assert_eq!(path, Path::new("/venv/Scripts/python.exe"));
        } else {
            assert_eq!(path, Path::new("/venv/bin/python"));
        }
    }

    #[test]
    fn auto_select_patch_is_embedded_and_nonempty() {
        // Confirms the include_str! path resolves at compile time and the
        // patch content is really there (a build-time smoke check — the
        // patch's actual applicability against a live EX-Installer clone is
        // a manual/maintainer verification step, not run in `cargo test`).
        assert!(AUTO_SELECT_PATCH.contains("--auto-config-dir"));
        assert!(AUTO_SELECT_PATCH.contains("select_version_config.py"));
    }

    #[test]
    fn default_config_h_is_embedded_and_nonempty() {
        assert!(DEFAULT_CONFIG_H.contains("config.h"));
    }

    #[test]
    fn looks_like_ex_installer_checkout_requires_main_module() {
        let tmp = tempfile::tempdir().unwrap();
        assert!(!looks_like_ex_installer_checkout(tmp.path()));

        fs::create_dir_all(tmp.path().join("ex_installer")).unwrap();
        fs::write(tmp.path().join("ex_installer").join("__main__.py"), "").unwrap();
        assert!(looks_like_ex_installer_checkout(tmp.path()));
    }
}
