use std::fs;
use std::path::Path;
use std::process;
use std::process::Command;

use colored::Colorize;
use dialoguer::{Confirm, Input};
use toml_edit::{DocumentMut, value};

use crate::InitArgs;

/// Default `hardware.toml` content for a new project — the common I2C
/// expander set (MCP23017, PCF8574, PCA9685 servo), each already carrying
/// the `driver` field a real `HAL(...)` declaration needs. Address ranges
/// are chosen to not collide with each other at their real hardware
/// defaults: MCP23017 0x20-0x27, PCF8574A 0x38-0x3F, PCA9685 0x40-0x7F.
const HARDWARE_TOML_TEMPLATE: &str = r#"# Rail Hardware Configuration
#
# The board types below are pre-defined for the common DCC-EX I2C expander
# set. Add an [[instance]] block to actually use one — see the commented
# example at the bottom. Add your own [[board]] entries for other drivers.

[[board]]
name = "MCP23017_16io"
description = "16-channel digital I/O expander (MCP23017)"
driver = "Mcp23017"
address_range = { start = 0x20, end = 0x27 }
pins = { kind = ["DigitalIn", "DigitalOut"], count = 16 }

[[board]]
name = "PCF8574_8io"
description = "8-channel digital I/O expander (PCF8574)"
driver = "Pcf8574"
address_range = { start = 0x38, end = 0x3F }
pins = { kind = ["DigitalIn", "DigitalOut"], count = 8 }

[[board]]
name = "PCA9685_16servo"
description = "16-channel PWM/servo driver (PCA9685)"
driver = "Pca9685Servo"
address_range = { start = 0x40, end = 0x7F }
pins = { kind = ["PWM"], count = 16 }

# Example instance (uncomment and adjust to match your actual wiring):
# [[instance]]
# type = "MCP23017_16io"
# count = 2
"#;

pub fn run(args: &InitArgs) {
    let project_dir = Path::new(&args.project_dir);

    // Check for existing project
    let rail_toml_path = project_dir.join("rail.toml");
    if rail_toml_path.exists() && !args.force {
        eprintln!(
            "{} A Rail project already exists at {}",
            "warn:".yellow().bold(),
            project_dir.display()
        );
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
    fs::create_dir_all(project_dir.join("src")).unwrap_or_else(|e| {
        eprintln!(
            "{} Error creating project directory: {e}",
            "error:".red().bold()
        );
        process::exit(1);
    });

    // Interactive prompts
    let name: String = Input::new()
        .with_prompt("Project name")
        .default(
            project_dir
                .file_name()
                .and_then(|n| n.to_str())
                .unwrap_or("rail-project")
                .to_string(),
        )
        .interact_text()
        .unwrap_or_else(|e| {
            eprintln!("{} Input error: {e}", "error:".red().bold());
            process::exit(1);
        });

    let description: String = Input::new()
        .with_prompt("Description (optional)")
        .allow_empty(true)
        .interact_text()
        .unwrap_or_else(|e| {
            eprintln!("{} Input error: {e}", "error:".red().bold());
            process::exit(1);
        });

    let author: String = Input::new()
        .with_prompt("Author (optional)")
        .allow_empty(true)
        .interact_text()
        .unwrap_or_else(|e| {
            eprintln!("{} Input error: {e}", "error:".red().bold());
            process::exit(1);
        });

    // Write src/main.rail
    fs::write(
        project_dir.join("src").join("main.rail"),
        "startup {\n    // Your automation code here\n}\n",
    )
    .unwrap_or_else(|e| {
        eprintln!("{} Error writing main.rail: {e}", "error:".red().bold());
        process::exit(1);
    });

    // Write hardware.toml — pre-populated with the common I2C expander
    // board types (real DCC-EX HAL drivers), so a new project only needs
    // to add an [[instance]] block to start using one.
    fs::write(project_dir.join("hardware.toml"), HARDWARE_TOML_TEMPLATE).unwrap_or_else(|e| {
        eprintln!("{} Error writing hardware.toml: {e}", "error:".red().bold());
        process::exit(1);
    });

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
    fs::write(&rail_toml_path, doc.to_string()).unwrap_or_else(|e| {
        eprintln!("{} Error writing rail.toml: {e}", "error:".red().bold());
        process::exit(1);
    });

    // Write .gitignore
    fs::write(
        project_dir.join(".gitignore"),
        "target/\n*.swp\n*.swo\n.DS_Store\n",
    )
    .unwrap_or_else(|e| {
        eprintln!("{} Error writing .gitignore: {e}", "error:".red().bold());
        process::exit(1);
    });

    // Git init
    if Confirm::new()
        .with_prompt("Initialize a git repository?")
        .default(true)
        .interact()
        .unwrap_or(false)
    {
        match Command::new("git")
            .args(["init"])
            .current_dir(project_dir)
            .output()
        {
            Ok(output) if output.status.success() => {
                println!(
                    "{} Initialized git repository in {}",
                    "✓".green(),
                    project_dir.display()
                );
            }
            Ok(output) => {
                eprintln!(
                    "{} git init failed: {}",
                    "warn:".yellow(),
                    String::from_utf8_lossy(&output.stderr).trim()
                );
            }
            Err(e) => {
                eprintln!("{} could not run git init: {e}", "warn:".yellow());
            }
        }
    }

    println!();
    println!(
        "{} Created Rail project at {}",
        "✓".green().bold(),
        project_dir.display()
    );
    println!("     src/main.rail     — entry point");
    println!("     hardware.toml     — hardware configuration");
    println!("     rail.toml         — project metadata");
    println!("     .gitignore");
    if project_dir.join(".git").exists() {
        println!("     .git/             — git repository");
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use loco_core::codegen::hw::allocator::allocate;
    use loco_core::codegen::hw::config::HardwareConfig;

    /// The seeded `hardware.toml` must parse cleanly and its three default
    /// board types must not collide with each other when each gets a
    /// single auto-allocated instance — a new project should be able to
    /// use all three out of the box without an address conflict.
    #[test]
    fn hardware_toml_template_parses_and_allocates_without_conflict() {
        let config = HardwareConfig::parse(HARDWARE_TOML_TEMPLATE).expect("template must parse");
        assert_eq!(config.board.len(), 3);

        let mut config = config;
        config.instance = config
            .board
            .iter()
            .map(|b| loco_core::codegen::hw::config::BoardInstance {
                type_name: b.name.clone(),
                count: 1,
                address: None,
            })
            .collect();

        let result = allocate(&config);
        assert!(
            result.errors.is_empty(),
            "unexpected errors: {:?}",
            result.errors
        );
        assert_eq!(result.boards.len(), 3);
    }
}
