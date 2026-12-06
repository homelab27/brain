use std::env;
use std::fs;
use std::path::PathBuf;

use anyhow::{Context, Result, bail};
use brain_core::{GeneratedItem, GenerationJob};
use brain_storage::Storage;
use clap::Subcommand;
use serde_json::json;

use crate::config::LlmConfig;

#[derive(Subcommand)]
pub enum GenerateCommand {
    Wiki {
        task: String,
        #[arg(long, default_value = "6k")]
        budget: String,
        #[arg(long)]
        no_code: bool,
        #[arg(long)]
        json: bool,
    },
    Card {
        task: String,
        #[arg(long, default_value = "6k")]
        budget: String,
        #[arg(long)]
        no_code: bool,
        #[arg(long)]
        json: bool,
    },
    Submit {
        job: String,
        #[arg(long)]
        file: PathBuf,
        #[arg(long)]
        json: bool,
    },
    Status {
        job: String,
        #[arg(long)]
        json: bool,
    },
    List {
        #[arg(long, default_value_t = 20)]
        limit: usize,
        #[arg(long)]
        json: bool,
    },
    Cancel {
        job: String,
    },
}

#[derive(Subcommand)]
pub enum LlmCommand {
    Status {
        #[arg(long)]
        json: bool,
    },
}

pub fn run_generate(
    storage: &Storage,
    brain: &str,
    command: GenerateCommand,
    llm: &LlmConfig,
) -> Result<()> {
    match command {
        GenerateCommand::Wiki {
            task,
            budget,
            no_code,
            json,
        } => generate(storage, brain, "wiki", &task, &budget, no_code, json, llm),
        GenerateCommand::Card {
            task,
            budget,
            no_code,
            json,
        } => generate(storage, brain, "card", &task, &budget, no_code, json, llm),
        GenerateCommand::Submit { job, file, json } => {
            let text = fs::read_to_string(&file)
                .with_context(|| format!("no se pudo leer {}", file.display()))?;
            let items: Vec<GeneratedItem> = serde_json::from_str(&text)
                .context("el archivo no contiene un array de items válido")?;
            let job = storage.submit_generation(brain, &job, &items)?;
            output_job(&job, json)
        }
        GenerateCommand::Status { job, json } => {
            let job = storage.get_generation_job(brain, &job)?;
            output_job(&job, json)
        }
        GenerateCommand::List { limit, json } => {
            let jobs = storage.list_generation_jobs(brain, limit)?;
            if json {
                println!("{}", serde_json::to_string_pretty(&jobs)?);
            } else if jobs.is_empty() {
                println!("No hay jobs de generación.");
            } else {
                for job in jobs {
                    println!("{}  {:<16} {}", job.id, job.status, job.created_at);
                }
            }
            Ok(())
        }
        GenerateCommand::Cancel { job } => {
            let job = storage.cancel_generation(brain, &job)?;
            println!("Job cancelado: {} ({})", job.id, job.status);
            Ok(())
        }
    }
}

pub fn run_llm(llm: &LlmConfig, command: LlmCommand) -> Result<()> {
    match command {
        LlmCommand::Status { json } => {
            let api_key_set =
                !llm.api_key_env.trim().is_empty() && env::var(llm.api_key_env.trim()).is_ok();
            if json {
                println!(
                    "{}",
                    serde_json::to_string_pretty(&json!({
                        "mode": llm.mode,
                        "provider": llm.provider,
                        "model": llm.model,
                        "base_url": llm.base_url,
                        "api_key_env": llm.api_key_env,
                        "api_key_set": api_key_set
                    }))?
                );
            } else {
                println!(
                    "Modo: {}\nProveedor: {}\nModelo: {}\nBase URL: {}\nVariable de API key: {} ({})",
                    llm.mode,
                    if llm.provider.is_empty() {
                        "-"
                    } else {
                        &llm.provider
                    },
                    if llm.model.is_empty() {
                        "-"
                    } else {
                        &llm.model
                    },
                    if llm.base_url.is_empty() {
                        "-"
                    } else {
                        &llm.base_url
                    },
                    llm.api_key_env,
                    if api_key_set {
                        "definida"
                    } else {
                        "no definida"
                    }
                );
            }
            Ok(())
        }
    }
}

#[allow(clippy::too_many_arguments)]
fn generate(
    storage: &Storage,
    brain: &str,
    kind: &str,
    task: &str,
    budget: &str,
    no_code: bool,
    json: bool,
    llm: &LlmConfig,
) -> Result<()> {
    let budget_tokens = super::context::parse_budget(budget)?;
    match llm.mode.as_str() {
        "disabled" => bail!(
            "LLM deshabilitado; configura [llm] mode = \"agent\", \"local\" o \"remote\" en config.toml"
        ),
        "agent" => {
            let (job, context) =
                storage.prepare_generation(brain, kind, task, budget_tokens, !no_code)?;
            if json {
                println!(
                    "{}",
                    serde_json::to_string_pretty(&json!({"job": job, "context": context}))?
                );
            } else {
                println!("Job {} en {}", job.id, job.status);
                println!(
                    "Context pack: {} · {}/{} tokens",
                    context.id, context.estimated_tokens, context.budget_tokens
                );
                println!(
                    "Schema: array JSON de objetos {{\"kind\":\"{kind}\",\"title\",\"slug?\",\"summary\",\"content\",\"tags?\",\"card_type?\",\"priority?\"}}"
                );
                println!(
                    "Entrega con: brain generate submit {} --file items.json (o generation_submit por MCP)",
                    job.id
                );
            }
            Ok(())
        }
        "local" | "remote" => {
            if llm.model.trim().is_empty() || llm.base_url.trim().is_empty() {
                bail!("configura [llm] model y base_url en config.toml");
            }
            let api_key = if llm.api_key_env.trim().is_empty() {
                None
            } else {
                env::var(llm.api_key_env.trim()).ok()
            };
            if llm.mode == "remote" && api_key.is_none() {
                bail!(
                    "falta la variable de entorno {} con la API key",
                    llm.api_key_env
                );
            }
            let (job, context) =
                storage.prepare_generation(brain, kind, task, budget_tokens, !no_code)?;
            let remote = brain_llm::RemoteConfig {
                base_url: llm.base_url.clone(),
                model: llm.model.clone(),
                api_key,
                provider: if llm.provider.is_empty() {
                    None
                } else {
                    Some(llm.provider.clone())
                },
            };
            match brain_llm::generate_items(&remote, task, kind, &context) {
                Ok(items) => {
                    let job = storage.submit_generation(brain, &job.id, &items)?;
                    output_job(&job, json)
                }
                Err(error) => {
                    storage.fail_generation(brain, &job.id, &error.to_string())?;
                    Err(error)
                }
            }
        }
        other => bail!("modo LLM desconocido: {other}"),
    }
}

fn output_job(job: &GenerationJob, json: bool) -> Result<()> {
    if json {
        println!("{}", serde_json::to_string_pretty(job)?);
    } else {
        println!("Job {} · estado {}", job.id, job.status);
        if let Some(result) = &job.result {
            println!("Resultado: {result}");
        }
        if let Some(error) = &job.error {
            println!("Error: {error}");
        }
    }
    Ok(())
}
