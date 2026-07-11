use std::fs;
use std::path::Path;
use std::process;
use std::process::Command;

use colored::Colorize;
use dialoguer::{Confirm, Input};
use toml_edit::{value, DocumentMut};

use crate::InitArgs;

pub fn run(args: &InitArgs) {
    let project_dir = Path::new(&args.project_dir);

    // Check for existing project
    let rail_toml_path = project_dir.join("rail.toml");
    if rail_toml_path.exists() && !args.force {
        eprintln!("{} A Rail project already exists at {}", "warn:".yellow().bold(), project_dir.display());
        if !Confirm::new()
            .with_prompt("Overwrite existing project?")
            .default(false)
            .interact()
            .unwrap_or(false)
        {
            println!("{}", "Aborted.".red());
            process::exit(0);
        }
    }

    // Create project directory
    fs::create_dir_all(project_dir.join("src"))
        .unwrap_or_else(|e| { eprintln!("{} Error creating project directory: {e}", "error:".red().bold()); process::exit(1); });

    // Interactive prompts
    let name: String = Input::new()
        .with_prompt("Project name")
        .default(project_dir.file_name().and_then(|n| n.to_str()).unwrap_or("rail-project").to_string())
        .interact_text()
        .unwrap_or_else(|e| { eprintln!("{} Input error: {e}", "error:".red().bold()); process::exit(1); });

    let description: String = Input::new()
        .with_prompt("Description (optional)")
        .allow_empty(true)
        .interact_text()
        .unwrap_or_else(|e| { eprintln!("{} Input error: {e}", "error:".red().bold()); process::exit(1); });

    let author: String = Input::new()
        .with_prompt("Author (optional)")
        .allow_empty(true)
        .interact_text()
        .unwrap_or_else(|e| { eprintln!("{} Input error: {e}", "error:".red().bold()); process::exit(1); });

    // Write src/main.rail
    fs::write(project_dir.join("src").join("main.rail"), "startup {\n    // Your automation code here\n}\n")
        .unwrap_or_else(|e| { eprintln!("{} Error writing main.rail: {e}", "error:".red().bold()); process::exit(1); });

    // Write hardware.toml
    fs::write(project_dir.join("hardware.toml"), "# Rail Hardware Configuration\n#\n# Define your hardware layout here.\n#\n# Example board type:\n# [[board]]\n# name = \"MCP23017_16io\"\n# description = \"16-channel GPIO expander\"\n# address_range = { start = 0x20, end = 0x27 }\n# pins = { kind = [\"DigitalIn\", \"DigitalOut\"], count = 16 }\n#\n# Example board instance:\n# [[instance]]\n# type = \"MCP23017_16io\"\n# count = 2\n")
        .unwrap_or_else(|e| { eprintln!("{} Error writing hardware.toml: {e}", "error:".red().bold()); process::exit(1); });

    // Write rail.toml using toml_edit
    let mut doc = DocumentMut::new();
    doc["project"]["name"] = value(&name);
    doc["project"]["version"] = value("0.1.0");
    if !description.is_empty() {
        doc["project"]["description"] = value(&description);
    }
    if !author.is_empty() {
        let mut arr = toml_edit::Array::new();
        arr.push(author.as_str());
        doc["project"]["authors"] = value(arr);
    }
    fs::write(&rail_toml_path, doc.to_string())
        .unwrap_or_else(|e| { eprintln!("{} Error writing rail.toml: {e}", "error:".red().bold()); process::exit(1); });

    // Write .gitignore
    fs::write(project_dir.join(".gitignore"), "target/\n*.swp\n*.swo\n.DS_Store\n")
        .unwrap_or_else(|e| { eprintln!("{} Error writing .gitignore: {e}", "error:".red().bold()); process::exit(1); });

    // Git init
    if Confirm::new()
        .with_prompt("Initialize a git repository?")
        .default(true)
        .interact()
        .unwrap_or(false)
    {
        match Command::new("git").args(["init"]).current_dir(project_dir).output() {
            Ok(output) if output.status.success() => {
                println!("{} Initialized git repository in {}", "✓".green(), project_dir.display());
            }
            Ok(output) => {
                eprintln!("{} git init failed: {}", "warn:".yellow(), String::from_utf8_lossy(&output.stderr).trim());
            }
            Err(e) => {
                eprintln!("{} could not run git init: {e}", "warn:".yellow());
            }
        }
    }

    println!();
    println!("{} Created Rail project at {}", "✓".green().bold(), project_dir.display());
    println!("     src/main.rail     — entry point");
    println!("     hardware.toml     — hardware configuration");
    println!("     rail.toml         — project metadata");
    println!("     .gitignore");
    if project_dir.join(".git").exists() {
        println!("     .git/             — git repository");
    }
}
