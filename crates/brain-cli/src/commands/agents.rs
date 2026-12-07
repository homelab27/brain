use std::path::{Path, PathBuf};

use anyhow::Result;
use brain_agent::{HARNESSES, InstallOptions, detect, home_dir, install, uninstall};
use clap::Subcommand;
use serde_json::json;

#[derive(Subcommand)]
pub enum AgentsCommand {
    List {
        #[arg(long)]
        json: bool,
    },
    Detect {
        root: Option<PathBuf>,
        #[arg(long)]
        json: bool,
    },
    Install {
        harness: String,
        root: Option<PathBuf>,
        #[arg(long)]
        instructions: bool,
        #[arg(long)]
        dry_run: bool,
        #[arg(long)]
        json: bool,
    },
    Uninstall {
        harness: String,
        root: Option<PathBuf>,
        #[arg(long)]
        json: bool,
    },
}

pub fn run_agents(command: AgentsCommand, brain: Option<&str>, data_dir: &Path) -> Result<()> {
    match command {
        AgentsCommand::List { json } => {
            let harnesses: Vec<serde_json::Value> = HARNESSES
                .iter()
                .map(|harness| {
                    json!({
                        "id": harness.id,
                        "label": harness.label,
                        "target": harness.target,
                        "format": harness.format.label(),
                        "hooks": harness.hooks,
                        "skills": harness.skills,
                        "notes": harness.notes
                    })
                })
                .collect();
            if json {
                println!("{}", serde_json::to_string_pretty(&harnesses)?);
            } else {
                println!(
                    "{:<14} {:<24} {:<26} {:<18} HOOKS SKILLS",
                    "ID", "HARNESS", "TARGET", "FORMATO"
                );
                for harness in HARNESSES {
                    println!(
                        "{:<14} {:<24} {:<26} {:<18} {:<5} {}",
                        harness.id,
                        harness.label,
                        harness.target.unwrap_or("-"),
                        harness.format.label(),
                        harness.hooks,
                        harness.skills
                    );
                }
            }
            Ok(())
        }
        AgentsCommand::Detect { root, json } => {
            let root = root.unwrap_or_else(current_dir);
            let detections = detect(&root, &home_dir(), data_dir)?;
            if json {
                println!("{}", serde_json::to_string_pretty(&detections)?);
            } else {
                for detection in detections {
                    println!(
                        "{:<14} {:<8} {:<9} {}",
                        detection.harness,
                        if detection.installed {
                            "instalado"
                        } else {
                            "-"
                        },
                        if detection.target_exists {
                            "existe"
                        } else {
                            "-"
                        },
                        detection
                            .target
                            .as_deref()
                            .map(|target| target.display().to_string())
                            .unwrap_or_default()
                    );
                }
            }
            Ok(())
        }
        AgentsCommand::Install {
            harness,
            root,
            instructions,
            dry_run,
            json,
        } => {
            let brain = brain
                .ok_or_else(|| anyhow::anyhow!("indica --brain para configurar el servidor MCP"))?;
            let root = root.unwrap_or_else(current_dir);
            let binary = std::env::current_exe()?;
            let report = install(
                &harness,
                &InstallOptions {
                    root,
                    home: home_dir(),
                    brain: brain.to_string(),
                    binary,
                    instructions,
                    dry_run,
                },
                data_dir,
            )?;
            if json {
                println!("{}", serde_json::to_string_pretty(&report)?);
            } else {
                println!("Harness: {}", report.harness);
                if let Some(target) = &report.target {
                    println!("Destino: {}", target.display());
                }
                if let Some(backup) = &report.backup {
                    println!("Backup: {}", backup.display());
                }
                for action in &report.actions {
                    println!("- {action}");
                }
                if let Some(snippet) = &report.snippet {
                    println!("{snippet}");
                }
                if dry_run {
                    println!("Dry run: no se escribió nada.");
                }
            }
            Ok(())
        }
        AgentsCommand::Uninstall {
            harness,
            root,
            json,
        } => {
            let root = root.unwrap_or_else(current_dir);
            let actions = uninstall(&harness, &root, data_dir)?;
            if json {
                println!(
                    "{}",
                    serde_json::to_string_pretty(&json!({
                        "harness": harness,
                        "actions": actions
                    }))?
                );
            } else {
                for action in actions {
                    println!("- {action}");
                }
                println!("Desinstalado: {harness}");
            }
            Ok(())
        }
    }
}

fn current_dir() -> PathBuf {
    std::env::current_dir().unwrap_or_else(|_| PathBuf::from("."))
}
