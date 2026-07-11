//! Rail DSL CLI — command-line interface for compiling, checking, and configuring Rail projects.
use std::path::PathBuf;

use clap::{Parser, Subcommand};

#[derive(Parser)]
#[command(name = "railc-recode", about = "Rail DSL compiler (recode pipeline)")]
struct Cli {
    #[command(subcommand)]
    command: Command,
}

#[derive(Subcommand)]
enum Command {
    /// Initialize a new Rail project
    Init(InitArgs),
    /// Check a Rail project for errors without generating output
    Check(CheckArgs),
    /// Build a Rail project, generating EXRAIL output
    Build(BuildArgs),
    /// Manage hardware configuration
    Config(ConfigArgs),
}

#[derive(clap::Args)]
struct InitArgs {
    /// Project directory
    #[arg(default_value = ".")]
    project_dir: String,
    /// Overwrite existing project files without prompting
    #[arg(long, short)]
    force: bool,
}

#[derive(clap::Args)]
struct CheckArgs {
    /// Path to project directory
    #[arg(long, default_value = ".")]
    manifest_path: String,
}

#[derive(clap::Args)]
struct BuildArgs {
    /// Path to project directory
    #[arg(long)]
    manifest_path: Option<String>,
    /// Output directory for generated files
    #[arg(long, default_value = "build")]
    output_dir: String,
}

#[derive(clap::Args)]
struct ConfigArgs {
    /// Path to project directory
    #[arg(long)]
    manifest_path: Option<String>,
    #[command(subcommand)]
    action: ConfigAction,
}

#[derive(Debug, Subcommand)]
enum ConfigAction {
    /// Manage board type definitions
    Board {
        #[command(subcommand)]
        action: BoardAction,
    },
    /// Manage board instances
    Instance {
        #[command(subcommand)]
        action: InstanceAction,
    },
    /// List current hardware configuration
    List,
}

#[derive(Debug, Subcommand)]
enum BoardAction {
    /// Add a new board type
    Add,
}

#[derive(Debug, Subcommand)]
enum InstanceAction {
    /// Add a new board instance
    Add,
}

/// Find the project directory by looking for rail.toml in current dir
/// and parent directories (cargo-style discovery).
fn find_project_dir() -> PathBuf {
    let mut current = std::env::current_dir().unwrap_or_else(|_| PathBuf::from("."));
    loop {
        if current.join("rail.toml").exists() {
            return current;
        }
        if !current.pop() {
            // Reached filesystem root without finding rail.toml
            return std::env::current_dir().unwrap_or_else(|_| PathBuf::from("."));
        }
    }
}

fn main() {
    let cli = Cli::parse();
    match cli.command {
        Command::Init(args) => commands::init::run(&args),
        Command::Check(args) => {
            let project_dir = args.manifest_path;
            commands::check::run(&project_dir);
        }
        Command::Build(args) => {
            let project_dir = args.manifest_path.unwrap_or_else(|| {
                let found = find_project_dir();
                let found_str = found.to_string_lossy().to_string();
                // If auto-discovered and different from CWD, print where
                if found != std::env::current_dir().unwrap_or_default() {
                    eprintln!("Discovered project at {}", found.display());
                }
                found_str
            });
            commands::build::run(&project_dir, &args.output_dir);
        }
        Command::Config(args) => commands::config::run(&args),
    }
}

mod commands;
