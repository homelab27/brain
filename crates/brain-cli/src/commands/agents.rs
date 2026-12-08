use std::path::{Path, PathBuf};

use anyhow::Result;
use brain_agent::{
    EnvPaths, HARNESSES, InstallOptions, ScopeChoice, detect, install, installed, uninstall,
};
use brain_core::{ContextPack, ContextRequest};
use brain_storage::Storage;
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
        hooks: bool,
        #[arg(long)]
        skills: bool,
        /// Alcance de hooks y skills: workspace o global (interactivo si se omite)
        #[arg(long, value_name = "workspace|global")]
        scope: Option<String>,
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
    /// Hook de sesión invocado por el harness (lee el evento por stdin).
    Hook {
        /// start (SessionStart) o end (Stop)
        event: String,
        /// Formato de salida: claude (Settings) o copilot (.github/hooks)
        #[arg(long, default_value = "claude")]
        format: String,
    },
}

pub fn run_agents(
    command: AgentsCommand,
    brain: Option<&str>,
    data_dir: &Path,
    storage: &Storage,
) -> Result<()> {
    match command {
        AgentsCommand::List { json } => {
            let states = installed(data_dir)?;
            let state_of = |id: &str| states.iter().find(|state| state.harness == id);
            let harnesses: Vec<serde_json::Value> = HARNESSES
                .iter()
                .map(|harness| {
                    let state = state_of(harness.id);
                    json!({
                        "id": harness.id,
                        "label": harness.label,
                        "target": harness.target,
                        "format": harness.format.label(),
                        "hooks_supported": harness.hooks.is_some(),
                        "skills_supported": harness.skills.is_some(),
                        "hooks_installed": state.is_some_and(|state| state.hooks),
                        "skills_installed": state.is_some_and(|state| state.skills),
                        "notes": harness.notes
                    })
                })
                .collect();
            if json {
                println!("{}", serde_json::to_string_pretty(&harnesses)?);
            } else {
                println!(
                    "{:<14} {:<24} {:<26} {:<18} {:<14} {:<14} {:<10} SKILLS_INST",
                    "ID",
                    "HARNESS",
                    "TARGET",
                    "FORMATO",
                    "HOOKS_SOPORTE",
                    "SKILLS_SOPORTE",
                    "HOOKS_INST"
                );
                for harness in HARNESSES {
                    let state = state_of(harness.id);
                    println!(
                        "{:<14} {:<24} {:<26} {:<18} {:<14} {:<14} {:<10} {}",
                        harness.id,
                        harness.label,
                        harness.target.unwrap_or("-"),
                        harness.format.label(),
                        flag(harness.hooks.is_some()),
                        flag(harness.skills.is_some()),
                        flag(state.is_some_and(|state| state.hooks)),
                        flag(state.is_some_and(|state| state.skills))
                    );
                }
            }
            Ok(())
        }
        AgentsCommand::Detect { root, json } => {
            let root = root.unwrap_or_else(current_dir);
            let detections = detect(&root, &EnvPaths::from_process(), data_dir)?;
            if json {
                println!("{}", serde_json::to_string_pretty(&detections)?);
            } else {
                for detection in detections {
                    println!(
                        "{:<14} {:<9} {:<6} {:<8} {:<8} {}",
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
                        if detection.hooks_installed {
                            "hooks"
                        } else {
                            "-"
                        },
                        if detection.skills_installed {
                            "skills"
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
            hooks,
            skills,
            scope,
            dry_run,
            json,
        } => {
            let scope = choose_scope(scope)?;
            let brain = brain
                .ok_or_else(|| anyhow::anyhow!("indica --brain para configurar el servidor MCP"))?;
            let root = root.unwrap_or_else(current_dir);
            let binary = std::env::current_exe()?;
            let report = install(
                &harness,
                &InstallOptions {
                    root,
                    env: EnvPaths::from_process(),
                    brain: brain.to_string(),
                    binary,
                    instructions,
                    dry_run,
                    hooks,
                    skills,
                    scope,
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
                if let Some(hooks_target) = &report.hooks_target {
                    println!("Hooks: {}", hooks_target.display());
                }
                for action in &report.actions {
                    println!("- {action}");
                }
                if let Some(preview) = &report.hooks_preview {
                    println!("{preview}");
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
        AgentsCommand::Hook { event, format } => run_hook(&event, &format, storage, brain),
    }
}

fn run_hook(event: &str, format: &str, storage: &Storage, brain: Option<&str>) -> Result<()> {
    let copilot = match format {
        "claude" => false,
        "copilot" => true,
        other => anyhow::bail!("formato de hook desconocido: {other} (usa claude o copilot)"),
    };
    match event {
        "start" => start_hook(storage, brain, copilot),
        "end" if copilot => {
            println!("{{}}");
            Ok(())
        }
        "end" => {
            println!(
                "{}",
                serde_json::to_string(&json!({
                    "systemMessage": "Brain: antes de cerrar, resume el trabajo con brain_session_summary (hecho y pendiente)."
                }))?
            );
            Ok(())
        }
        other => anyhow::bail!("evento de hook desconocido: {other} (usa start o end)"),
    }
}

fn start_hook(storage: &Storage, brain: Option<&str>, copilot: bool) -> Result<()> {
    let Some(slug) = brain else {
        eprintln!("brain agents hook: falta --brain; no se inyecta contexto");
        return Ok(());
    };
    let request = ContextRequest {
        task: hook_task(),
        budget_tokens: 2000,
        branch: None,
        commit: None,
        include_code: true,
        max_candidates: 20,
    };
    let pack = match storage.preview_context_pack(slug, request) {
        Ok(pack) => pack,
        Err(error) => {
            eprintln!("brain agents hook: {error}");
            return Ok(());
        }
    };
    let context = context_text(&pack);
    let payload = if copilot {
        json!({ "additionalContext": context })
    } else {
        json!({
            "hookSpecificOutput": {
                "hookEventName": "SessionStart",
                "additionalContext": context
            }
        })
    };
    println!("{}", serde_json::to_string(&payload)?);
    Ok(())
}

fn hook_task() -> String {
    use std::io::IsTerminal;
    if std::io::stdin().is_terminal() {
        return "Inicio de sesión del agente".into();
    }
    let mut raw = String::new();
    let _ = std::io::Read::read_to_string(&mut std::io::stdin(), &mut raw);
    let name = serde_json::from_str::<serde_json::Value>(&raw)
        .ok()
        .and_then(|value| value.get("cwd")?.as_str().map(str::to_string))
        .and_then(|cwd| {
            PathBuf::from(cwd)
                .file_name()
                .map(|name| name.to_string_lossy().to_string())
        });
    match name {
        Some(name) => format!("Inicio de sesión en {name}"),
        None => "Inicio de sesión del agente".into(),
    }
}

fn context_text(pack: &ContextPack) -> String {
    let mut out = String::from("## Brain: contexto de sesión\n");
    if !pack.constraints.is_empty() {
        out.push_str("\nRestricciones:\n");
        for item in &pack.constraints {
            out.push_str(&format!("- {}: {}\n", item.title, clip(&item.content, 240)));
        }
    }
    if !pack.knowledge.is_empty() {
        out.push_str("\nConocimiento:\n");
        for item in &pack.knowledge {
            out.push_str(&format!(
                "- [{}] {} ({})\n",
                item.kind, item.title, item.status
            ));
            let summary = if item.summary.is_empty() {
                clip(&item.content, 240)
            } else {
                clip(&item.summary, 240)
            };
            if !summary.is_empty() {
                out.push_str(&format!("  {summary}\n"));
            }
        }
    }
    if !pack.code.is_empty() {
        out.push_str("\nCódigo:\n");
        for item in &pack.code {
            out.push_str(&format!(
                "- {} {} ({})\n",
                item.kind,
                item.title,
                item.path.as_deref().unwrap_or("")
            ));
        }
    }
    for warning in &pack.warnings {
        out.push_str(&format!("\nAVISO: {warning}"));
    }
    out.push_str("\nAmplía con las herramientas brain_* y cierra con brain_session_summary.");
    clip(&out, 6000)
}

fn clip(text: &str, limit: usize) -> String {
    if text.chars().count() <= limit {
        return text.to_string();
    }
    let mut clipped: String = text.chars().take(limit).collect();
    clipped.push('…');
    clipped
}

fn flag(value: bool) -> &'static str {
    if value { "si" } else { "no" }
}

fn choose_scope(flag: Option<String>) -> Result<ScopeChoice> {
    if let Some(value) = flag {
        return match value.as_str() {
            "workspace" => Ok(ScopeChoice::Workspace),
            "global" => Ok(ScopeChoice::Global),
            other => anyhow::bail!("alcance desconocido: {other} (usa workspace o global)"),
        };
    }
    use std::io::{IsTerminal, Write};
    if !std::io::stdin().is_terminal() {
        anyhow::bail!("indica --scope workspace o --scope global");
    }
    loop {
        print!("¿Alcance de hooks/skills? [w]orkspace o [g]lobal: ");
        std::io::stdout().flush()?;
        let mut line = String::new();
        if std::io::stdin().read_line(&mut line)? == 0 {
            anyhow::bail!("sin respuesta; indica --scope workspace o --scope global");
        }
        match line.trim().to_lowercase().as_str() {
            "w" | "workspace" => return Ok(ScopeChoice::Workspace),
            "g" | "global" => return Ok(ScopeChoice::Global),
            _ => println!("Elige workspace o global."),
        }
    }
}

fn current_dir() -> PathBuf {
    std::env::current_dir().unwrap_or_else(|_| PathBuf::from("."))
}
