#![forbid(unsafe_code)]

//! SigmaOS-data-governance — governance policy CLI.
//!
//! Commands:
//!   policy add <id> <name> [description...] | policy list | policy get <id>
//!   activate <id> | deactivate <id> | stats
//! Store: --store PATH | $SIGMAOS_DATA_GOVERNANCE_STORE | $XDG_STATE_HOME/sigmaos/data-governance.json

use sigmaos_data_governance::{DataGovernance, GovernancePolicy};
use std::io::Write;
use std::path::PathBuf;
use std::process::ExitCode;

fn out(s: &str) {
    let _ = writeln!(std::io::stdout().lock(), "{s}");
}

fn store_path(args: &[String]) -> PathBuf {
    if let Some(i) = args.iter().position(|a| a == "--store") {
        if let Some(p) = args.get(i + 1) {
            return PathBuf::from(p);
        }
    }
    if let Ok(p) = std::env::var("SIGMAOS_DATA_GOVERNANCE_STORE") {
        return PathBuf::from(p);
    }
    let base = std::env::var("XDG_STATE_HOME")
        .map(PathBuf::from)
        .unwrap_or_else(|_| {
            PathBuf::from(std::env::var("HOME").unwrap_or_default()).join(".local/state")
        });
    base.join("sigmaos").join("data-governance.json")
}

fn load(args: &[String]) -> Result<DataGovernance, String> {
    let p = store_path(args);
    if p.exists() {
        DataGovernance::load_from(&p)
    } else {
        Ok(DataGovernance::new("default"))
    }
}

fn save(g: &DataGovernance, args: &[String]) -> Result<(), String> {
    let p = store_path(args);
    if let Some(parent) = p.parent() {
        let _ = std::fs::create_dir_all(parent);
    }
    g.save_to(&p).map_err(|e| e.to_string())
}

fn positional(args: &[String]) -> Vec<String> {
    let mut pos = Vec::new();
    let mut it = args.iter();
    while let Some(a) = it.next() {
        if a == "--store" {
            it.next();
            continue;
        }
        if !a.starts_with('-') {
            pos.push(a.clone());
        }
    }
    pos
}

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let pos = positional(&args);
    if pos.is_empty() {
        eprintln!("usage: sigmaos-data-governance policy|activate|deactivate|stats ...");
        return ExitCode::from(2);
    }
    let mut g = match load(&args) {
        Ok(g) => g,
        Err(e) => {
            eprintln!("error: {e}");
            return ExitCode::FAILURE;
        }
    };
    match pos[0].as_str() {
        "policy" => {
            match pos.get(1).map(String::as_str) {
                Some("add") => {
                    if pos.len() < 4 {
                        eprintln!("usage: sigmaos-data-governance policy add <id> <name> [description...]");
                        return ExitCode::from(2);
                    }
                    let p = GovernancePolicy {
                        id: pos[2].clone(),
                        name: pos[3].clone(),
                        description: pos[4..].join(" "),
                        is_active: true,
                    };
                    match g.add_policy(p) {
                        Ok(()) => {
                            out("added");
                            match save(&g, &args) {
                                Ok(()) => ExitCode::SUCCESS,
                                Err(e) => {
                                    eprintln!("error: {e}");
                                    ExitCode::FAILURE
                                }
                            }
                        }
                        Err(e) => {
                            eprintln!("error: {e}");
                            ExitCode::FAILURE
                        }
                    }
                }
                Some("list") => {
                    for p in g.policies() {
                        out(&format!(
                            "{}\t{}\t{}\t{}",
                            p.id,
                            p.name,
                            if p.is_active { "active" } else { "inactive" },
                            p.description
                        ));
                    }
                    ExitCode::SUCCESS
                }
                Some("get") => {
                    if pos.len() < 3 {
                        eprintln!("usage: sigmaos-data-governance policy get <id>");
                        return ExitCode::from(2);
                    }
                    match g.get_policy(&pos[2]) {
                        Some(p) => {
                            out(&format!(
                                "{}\t{}\t{}\t{}",
                                p.id, p.name, p.is_active, p.description
                            ));
                            ExitCode::SUCCESS
                        }
                        None => {
                            eprintln!("no policy {}", pos[2]);
                            ExitCode::FAILURE
                        }
                    }
                }
                _ => {
                    eprintln!("usage: sigmaos-data-governance policy add|list|get ...");
                    ExitCode::from(2)
                }
            }
        }
        "activate" | "deactivate" => {
            if pos.len() < 2 {
                eprintln!("usage: sigmaos-data-governance {} <id>", pos[0]);
                return ExitCode::from(2);
            }
            let active = pos[0] == "activate";
            match g.set_active(&pos[1], active) {
                Ok(()) => match save(&g, &args) {
                    Ok(()) => {
                        out(&format!("{} {}", pos[0], pos[1]));
                        ExitCode::SUCCESS
                    }
                    Err(e) => {
                        eprintln!("error: {e}");
                        ExitCode::FAILURE
                    }
                },
                Err(e) => {
                    eprintln!("error: {e}");
                    ExitCode::FAILURE
                }
            }
        }
        "stats" => {
            out(&format!(
                "name={} policies={} store={}",
                g.name,
                g.policy_count(),
                store_path(&args).display()
            ));
            ExitCode::SUCCESS
        }
        _ => {
            eprintln!("unknown command: {}", pos[0]);
            ExitCode::from(2)
        }
    }
}
