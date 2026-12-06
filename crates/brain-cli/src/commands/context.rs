use anyhow::{Result, bail};
use brain_core::{ContextPack, ContextRequest};
use brain_storage::Storage;
use clap::Subcommand;

#[derive(Subcommand)]
pub enum ContextCommand {
    Build {
        task: String,
        #[arg(long, default_value = "6k")]
        budget: String,
        #[arg(long)]
        branch: Option<String>,
        #[arg(long)]
        commit: Option<String>,
        #[arg(long)]
        no_code: bool,
        #[arg(long, default_value_t = 40)]
        candidates: usize,
        #[arg(long)]
        json: bool,
    },
    List {
        #[arg(long, default_value_t = 20)]
        limit: usize,
        #[arg(long)]
        json: bool,
    },
    Show {
        id: String,
        #[arg(long)]
        json: bool,
    },
    Delete {
        id: String,
        #[arg(long)]
        yes: bool,
    },
}

pub fn run_context(storage: &Storage, brain: &str, command: ContextCommand) -> Result<()> {
    match command {
        ContextCommand::Build {
            task,
            budget,
            branch,
            commit,
            no_code,
            candidates,
            json,
        } => {
            let request = ContextRequest {
                task,
                budget_tokens: parse_budget(&budget)?,
                branch,
                commit,
                include_code: !no_code,
                max_candidates: candidates,
            };
            let pack = storage.build_context_pack(brain, request)?;
            if json {
                println!("{}", serde_json::to_string_pretty(&pack)?);
            } else {
                print_pack(&pack);
            }
        }
        ContextCommand::List { limit, json } => {
            let packs = storage.list_context_packs(brain, limit)?;
            if json {
                println!("{}", serde_json::to_string_pretty(&packs)?);
            } else if packs.is_empty() {
                println!("No hay context packs.");
            } else {
                for pack in packs {
                    println!(
                        "{}  {:>6}/{:<6}  {}  {}",
                        pack.id,
                        pack.estimated_tokens,
                        pack.budget_tokens,
                        pack.created_at,
                        pack.task
                    );
                }
            }
        }
        ContextCommand::Show { id, json } => {
            let pack = storage.get_context_pack(brain, &id)?;
            if json {
                println!("{}", serde_json::to_string_pretty(&pack)?);
            } else {
                print_pack(&pack);
            }
        }
        ContextCommand::Delete { id, yes } => {
            if !yes {
                bail!("confirmación requerida: repite con --yes para eliminar '{id}'");
            }
            storage.delete_context_pack(brain, &id)?;
            println!("Context pack eliminado: {id}");
        }
    }
    Ok(())
}

pub(crate) fn parse_budget(value: &str) -> Result<u32> {
    let value = value.trim().to_lowercase();
    let parsed = if let Some(number) = value.strip_suffix('k') {
        number.parse::<u32>()? * 1000
    } else {
        value.parse::<u32>()?
    };
    Ok(parsed.clamp(200, 100_000))
}

fn print_pack(pack: &ContextPack) {
    println!(
        "Context Pack {} · {} tokens / presupuesto {}{}",
        pack.id,
        pack.estimated_tokens,
        pack.budget_tokens,
        if pack.over_budget { " (EXCEDIDO)" } else { "" }
    );
    println!("Tarea: {}", pack.task);
    println!("Restricciones: {}", pack.constraints.len());
    for item in &pack.constraints {
        println!("  [{}] {} ({})", item.kind, item.title, item.status);
    }
    println!("Conocimiento: {}", pack.knowledge.len());
    for item in &pack.knowledge {
        println!(
            "  {:.4}  {:<20} {} ({})",
            item.score, item.kind, item.title, item.status
        );
        if !item.summary.is_empty() {
            println!("      {}", item.summary);
        }
    }
    println!("Código: {}", pack.code.len());
    for item in &pack.code {
        println!(
            "  {}  {} ({})",
            item.kind,
            item.title,
            item.path.as_deref().unwrap_or("")
        );
    }
    for warning in &pack.warnings {
        println!("AVISO: {warning}");
    }
    for excluded in &pack.excluded {
        println!("OMITIDO: {} ({})", excluded.title, excluded.reason);
    }
}
