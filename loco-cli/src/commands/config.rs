use std::fs;
use std::path::{Path, PathBuf};
use std::process;

use colored::Colorize;
use dialoguer::{Input, Select};
use toml_edit::{DocumentMut, Item, Value, value};

use crate::ConfigArgs;

pub fn run(args: &ConfigArgs) {
    // Determine project dir
    let base = if let Some(path) = &args.manifest_path {
        PathBuf::from(path)
    } else {
        find_project_dir()
    };
    let hw_path = base.join("hardware.toml");

    match &args.action {
        crate::ConfigAction::List => cmd_list(&hw_path),
        crate::ConfigAction::Board { action: _ } => cmd_board_add(&hw_path),
        crate::ConfigAction::Instance { action: _ } => cmd_instance_add(&hw_path),
    }
}

/// Parse a user-entered count (pin count / instance count) as `i64`.
/// Pure and testable — no I/O, no process exit.
fn parse_count(field_label: &str, input: &str) -> Result<i64, String> {
    input
        .parse::<i64>()
        .map_err(|e| format!("invalid {field_label} '{input}': {e}"))
}

/// Push `entry` into `doc[array_key]`, creating the array-of-tables if
/// absent. Errors (rather than panicking) if `array_key` already exists
/// as some other TOML item shape, e.g. a hand-written `[board]` table
/// instead of the expected `[[board]]` array-of-tables.
fn push_into_array_of_tables(
    doc: &mut DocumentMut,
    array_key: &str,
    entry: toml_edit::Table,
) -> Result<(), String> {
    let item = doc[array_key].or_insert(Item::ArrayOfTables(toml_edit::ArrayOfTables::new()));
    let Some(array) = item.as_array_of_tables_mut() else {
        return Err(format!(
            "hardware.toml has a malformed [{array_key}] section (expected [[{array_key}]] array-of-tables, \
             found a different TOML item); fix or remove it manually and retry."
        ));
    };
    array.push(entry);
    Ok(())
}

fn find_project_dir() -> PathBuf {
    let mut current = std::env::current_dir().unwrap_or_else(|_| PathBuf::from("."));
    loop {
        if current.join("rail.toml").exists() {
            return current;
        }
        if !current.pop() {
            return std::env::current_dir().unwrap_or_else(|_| PathBuf::from("."));
        }
    }
}

fn cmd_list(hw_path: &Path) {
    if !hw_path.exists() {
        println!("No hardware.toml at {}", hw_path.display());
        return;
    }

    let content = fs::read_to_string(hw_path).unwrap_or_else(|e| {
        eprintln!("{} Error reading: {e}", "error:".red().bold());
        process::exit(1);
    });
    let doc = content.parse::<DocumentMut>().unwrap_or_else(|e| {
        eprintln!("{} Error parsing: {e}", "error:".red().bold());
        process::exit(1);
    });

    // Boards
    if let Some(boards) = doc.get("board").and_then(|b| b.as_array_of_tables()) {
        println!("{}", "Board Types".green().bold());
        for (i, board) in boards.iter().enumerate() {
            let name = board.get("name").and_then(|n| n.as_str()).unwrap_or("?");
            let desc = board
                .get("description")
                .and_then(|d| d.as_str())
                .unwrap_or("");
            let addr_start = board
                .get("address_range")
                .and_then(|r| r.get("start"))
                .and_then(|s| s.as_str())
                .unwrap_or("?");
            let addr_end = board
                .get("address_range")
                .and_then(|r| r.get("end"))
                .and_then(|s| s.as_str())
                .unwrap_or("?");
            let pin_count = board
                .get("pins")
                .and_then(|p| p.get("count"))
                .and_then(|c| c.as_integer())
                .unwrap_or(0);
            println!(
                "  {}. {} — {} pins (ox{}..0x{})",
                i + 1,
                name.cyan(),
                pin_count,
                addr_start,
                addr_end
            );
            if !desc.is_empty() {
                println!("     {}", desc);
            }
        }
    } else {
        println!("{} No board types defined.", "(none)".dimmed());
    }

    // Instances
    println!();
    if let Some(instances) = doc.get("instance").and_then(|b| b.as_array_of_tables()) {
        println!("{}", "Board Instances".green().bold());
        for (i, inst) in instances.iter().enumerate() {
            let type_name = inst.get("type").and_then(|t| t.as_str()).unwrap_or("?");
            let count = inst.get("count").and_then(|c| c.as_integer()).unwrap_or(1);
            let addr = inst
                .get("address")
                .and_then(|a| a.as_str())
                .map(|a| format!(" @ 0x{a}"))
                .unwrap_or_default();
            println!("  {}. {}{} x {}", i + 1, type_name.cyan(), addr, count);
        }
    } else {
        println!("{} No board instances defined.", "(none)".dimmed());
    }
}

fn read_or_create_doc(hw_path: &Path) -> DocumentMut {
    if !hw_path.exists() {
        let header = "# Rail Hardware Configuration\n\n";
        fs::write(hw_path, header).unwrap_or_else(|e| {
            eprintln!("{} Error creating: {e}", "error:".red().bold());
            process::exit(1);
        });
        return header.parse::<DocumentMut>().unwrap_or_else(|e| {
            eprintln!("{} Parse error: {e}", "error:".red().bold());
            process::exit(1);
        });
    }
    let content = fs::read_to_string(hw_path).unwrap_or_else(|e| {
        eprintln!("{} Error reading: {e}", "error:".red().bold());
        process::exit(1);
    });
    content.parse::<DocumentMut>().unwrap_or_else(|e| {
        eprintln!("{} Parse error: {e}", "error:".red().bold());
        process::exit(1);
    })
}

fn cmd_board_add(hw_path: &Path) {
    let mut doc = read_or_create_doc(hw_path);

    let name: String = Input::new()
        .with_prompt("Board name")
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

    let driver_choices = ["Mcp23017", "Pcf8574", "Pca9685Servo"];
    let driver_selection = Select::new()
        .with_prompt("HAL driver (which real DCC-EX driver this board uses)")
        .items(&driver_choices)
        .default(0)
        .interact()
        .unwrap_or_else(|e| {
            eprintln!("{} Selection error: {e}", "error:".red().bold());
            process::exit(1);
        });
    let driver = driver_choices[driver_selection];

    let address_start: String = Input::new()
        .with_prompt("Address range start (hex, e.g. 0x20)")
        .default("0x20".into())
        .interact_text()
        .unwrap_or_else(|e| {
            eprintln!("{} Input error: {e}", "error:".red().bold());
            process::exit(1);
        });

    let address_end: String = Input::new()
        .with_prompt("Address range end (hex, e.g. 0x27)")
        .default("0x27".into())
        .interact_text()
        .unwrap_or_else(|e| {
            eprintln!("{} Input error: {e}", "error:".red().bold());
            process::exit(1);
        });

    let pin_kinds: String = Input::new()
        .with_prompt("Pin kinds (comma-separated, e.g. DigitalIn,DigitalOut)")
        .default("DigitalIn,DigitalOut".into())
        .interact_text()
        .unwrap_or_else(|e| {
            eprintln!("{} Input error: {e}", "error:".red().bold());
            process::exit(1);
        });

    let pin_count: String = Input::new()
        .with_prompt("Pin count")
        .default("16".into())
        .interact_text()
        .unwrap_or_else(|e| {
            eprintln!("{} Input error: {e}", "error:".red().bold());
            process::exit(1);
        });

    // Build the board entry using toml_edit
    let mut board = toml_edit::Table::new();
    board["name"] = value(&name);
    if !description.is_empty() {
        board["description"] = value(&description);
    }
    board["driver"] = value(driver);

    let mut addr = toml_edit::InlineTable::new();
    addr.insert("start", Value::from(address_start.as_str()));
    addr.insert("end", Value::from(address_end.as_str()));
    board["address_range"] = value(addr);

    let kind_list: Vec<String> = pin_kinds
        .split(',')
        .map(|k| k.trim().to_string())
        .filter(|k| !k.is_empty())
        .collect();
    let mut pin_table = toml_edit::InlineTable::new();
    pin_table.insert(
        "kind",
        Value::from(
            kind_list
                .iter()
                .map(|k| Value::from(k.as_str()))
                .collect::<toml_edit::Array>(),
        ),
    );
    let count_val = parse_count("pin count", &pin_count).unwrap_or_else(|e| {
        eprintln!("{} {e}", "error:".red().bold());
        process::exit(1);
    });
    pin_table.insert("count", Value::from(count_val));
    board["pins"] = value(pin_table);

    push_into_array_of_tables(&mut doc, "board", board).unwrap_or_else(|e| {
        eprintln!("{} {e}", "error:".red().bold());
        process::exit(1);
    });

    fs::write(hw_path, doc.to_string()).unwrap_or_else(|e| {
        eprintln!("{} Error writing: {e}", "error:".red().bold());
        process::exit(1);
    });

    println!("{} Added board type `{}`", "✓".green(), name);
}

fn cmd_instance_add(hw_path: &Path) {
    let doc = read_or_create_doc(hw_path);

    // Collect existing board types for the Select
    let board_names: Vec<String> = doc
        .get("board")
        .and_then(|b| b.as_array_of_tables())
        .map(|boards| {
            boards
                .iter()
                .filter_map(|b| b.get("name").and_then(|n| n.as_str()).map(String::from))
                .collect()
        })
        .unwrap_or_default();

    let type_name: String = if board_names.is_empty() {
        // No boards defined — free text input
        Input::new()
            .with_prompt("Board type name (no board types defined yet)")
            .interact_text()
            .unwrap_or_else(|e| {
                eprintln!("{} Input error: {e}", "error:".red().bold());
                process::exit(1);
            })
    } else {
        let mut items = board_names.clone();
        items.push("(type manually)".to_string());
        let selection = Select::new()
            .with_prompt("Select board type")
            .items(&items)
            .default(0)
            .interact()
            .unwrap_or_else(|e| {
                eprintln!("{} Selection error: {e}", "error:".red().bold());
                process::exit(1);
            });
        if selection < board_names.len() {
            board_names[selection].clone()
        } else {
            Input::new()
                .with_prompt("Board type name")
                .interact_text()
                .unwrap_or_else(|e| {
                    eprintln!("{} Input error: {e}", "error:".red().bold());
                    process::exit(1);
                })
        }
    };

    let count_input: String = Input::new()
        .with_prompt("Number of instances")
        .default("1".into())
        .interact_text()
        .unwrap_or_else(|e| {
            eprintln!("{} Input error: {e}", "error:".red().bold());
            process::exit(1);
        });

    let address: String = Input::new()
        .with_prompt("I2C address (hex, optional)")
        .allow_empty(true)
        .default("".into())
        .interact_text()
        .unwrap_or_else(|e| {
            eprintln!("{} Input error: {e}", "error:".red().bold());
            process::exit(1);
        });

    // Drop the immutable doc borrow, re-open for writing
    drop(doc);
    let mut doc = read_or_create_doc(hw_path);

    let mut instance = toml_edit::Table::new();
    instance["type"] = value(&type_name);
    let count_val = parse_count("instance count", &count_input).unwrap_or_else(|e| {
        eprintln!("{} {e}", "error:".red().bold());
        process::exit(1);
    });
    instance["count"] = value(count_val);
    if !address.is_empty() {
        instance["address"] = value(&address);
    }

    push_into_array_of_tables(&mut doc, "instance", instance).unwrap_or_else(|e| {
        eprintln!("{} {e}", "error:".red().bold());
        process::exit(1);
    });

    fs::write(hw_path, doc.to_string()).unwrap_or_else(|e| {
        eprintln!("{} Error writing: {e}", "error:".red().bold());
        process::exit(1);
    });

    println!(
        "{} Added board instance `{}` (count: {})",
        "✓".green(),
        type_name,
        count_input
    );
}

#[cfg(test)]
mod tests {
    use super::{parse_count, push_into_array_of_tables};
    use toml_edit::DocumentMut;

    #[test]
    fn parse_count_accepts_valid_number() {
        assert_eq!(parse_count("pin count", "16"), Ok(16));
    }

    #[test]
    fn parse_count_rejects_non_numeric_input() {
        let err = parse_count("pin count", "sixteen").unwrap_err();
        assert!(
            err.contains("invalid pin count 'sixteen'"),
            "error was: {err}"
        );
    }

    #[test]
    fn push_into_array_of_tables_creates_array_when_absent() {
        let mut doc: DocumentMut = "".parse().unwrap();
        let mut entry = toml_edit::Table::new();
        entry["name"] = toml_edit::value("boardA");
        push_into_array_of_tables(&mut doc, "board", entry).expect("should succeed on empty doc");
        assert!(doc["board"].as_array_of_tables().is_some());
        assert_eq!(doc["board"].as_array_of_tables().unwrap().len(), 1);
    }

    #[test]
    fn push_into_array_of_tables_appends_to_existing_array() {
        let mut doc: DocumentMut = "[[board]]\nname = \"boardA\"\n".parse().unwrap();
        let mut entry = toml_edit::Table::new();
        entry["name"] = toml_edit::value("boardB");
        push_into_array_of_tables(&mut doc, "board", entry).expect("should succeed");
        assert_eq!(doc["board"].as_array_of_tables().unwrap().len(), 2);
    }

    #[test]
    fn push_into_array_of_tables_errors_on_malformed_section() {
        // `[board]` (a single table), not `[[board]]` (array-of-tables).
        let mut doc: DocumentMut = "[board]\nname = \"boardA\"\n".parse().unwrap();
        let entry = toml_edit::Table::new();
        let err = push_into_array_of_tables(&mut doc, "board", entry).unwrap_err();
        assert!(
            err.contains("malformed [board] section"),
            "error was: {err}"
        );
    }
}
