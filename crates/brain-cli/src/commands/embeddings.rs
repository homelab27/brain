use anyhow::{Result, bail};
use brain_storage::Storage;
use clap::Subcommand;
use serde_json::json;

use crate::config::EmbeddingsConfig;

#[derive(Subcommand)]
pub enum EmbeddingsCommand {
    Status {
        #[arg(long)]
        json: bool,
    },
    Build {
        #[arg(long, default_value_t = 32)]
        batch: usize,
        #[arg(long, default_value_t = 2000)]
        limit: usize,
        #[arg(long)]
        json: bool,
    },
    Clear {
        #[arg(long)]
        yes: bool,
    },
}

pub fn run_embeddings(
    storage: &Storage,
    brain: &str,
    command: EmbeddingsCommand,
    config: &EmbeddingsConfig,
) -> Result<()> {
    match command {
        EmbeddingsCommand::Status { json } => {
            let profile = storage.latest_embedding_profile(brain)?;
            let stats = match &profile {
                Some(profile) => Some(storage.embedding_stats(brain, &profile.id)?),
                None => None,
            };
            if json {
                println!(
                    "{}",
                    serde_json::to_string_pretty(&json!({
                        "mode": config.mode,
                        "provider": config.provider,
                        "model": config.model,
                        "base_url": config.base_url,
                        "dimensions": config.dimensions,
                        "profile": profile,
                        "stats": stats
                    }))?
                );
            } else {
                let dimensions = if config.dimensions == 0 {
                    "auto".to_string()
                } else {
                    config.dimensions.to_string()
                };
                println!(
                    "Modo: {}\nProveedor: {}\nModelo: {}\nBase URL: {}\nDimensiones: {}",
                    config.mode,
                    if config.provider.is_empty() {
                        "-"
                    } else {
                        &config.provider
                    },
                    if config.model.is_empty() {
                        "-"
                    } else {
                        &config.model
                    },
                    if config.base_url.is_empty() {
                        "-"
                    } else {
                        &config.base_url
                    },
                    dimensions
                );
                if let Some(stats) = stats {
                    println!(
                        "Perfil: {} · {}/{} indexados · obsoletos: {}",
                        stats.profile.id, stats.indexed_items, stats.total_items, stats.stale_items
                    );
                    println!(
                        "Índice ANN: {} · entradas: {}",
                        if stats.ann_available {
                            "disponible"
                        } else {
                            "no disponible (se usa escaneo completo)"
                        },
                        stats.ann_entries
                    );
                } else {
                    println!("Sin perfil de embeddings; ejecuta brain embeddings build.");
                }
            }
            Ok(())
        }
        EmbeddingsCommand::Build { batch, limit, json } => {
            let client = client_config(config)?;
            let sources = storage.embedding_sources(brain, limit)?;
            if sources.is_empty() {
                println!("No hay items para indexar.");
                return Ok(());
            }
            let batch = batch.clamp(1, 128);
            let mut vectors = Vec::new();
            for chunk in sources.chunks(batch) {
                let texts: Vec<String> = chunk.iter().map(|source| source.text.clone()).collect();
                let embedded = brain_embeddings::embed_texts(&client, &texts)?;
                for (source, vector) in chunk.iter().zip(embedded) {
                    vectors.push((source.id.clone(), source.content_hash.clone(), vector));
                }
            }
            let dimensions = vectors
                .first()
                .map(|(_, _, vector)| vector.len())
                .unwrap_or_default();
            let provider = if config.provider.trim().is_empty() {
                config.mode.clone()
            } else {
                config.provider.clone()
            };
            let profile = storage.ensure_embedding_profile(
                brain,
                &provider,
                &config.model,
                dimensions as u32,
                json!({"base_url": config.base_url, "mode": config.mode}),
            )?;
            let indexed =
                storage.store_embeddings(brain, &profile.id, &vectors, sources.len() as i64)?;
            let stats = storage.embedding_stats(brain, &profile.id)?;
            if json {
                println!("{}", serde_json::to_string_pretty(&stats)?);
            } else {
                println!(
                    "Embeddings indexados: {indexed} · perfil {} ({} dims)",
                    profile.id, profile.dimensions
                );
                println!(
                    "Índice ANN: {} · entradas: {}",
                    if stats.ann_available {
                        "disponible"
                    } else {
                        "no disponible (se usa escaneo completo)"
                    },
                    stats.ann_entries
                );
            }
            Ok(())
        }
        EmbeddingsCommand::Clear { yes } => {
            if !yes {
                bail!("confirmación requerida: repite con --yes para borrar los índices");
            }
            let Some(profile) = storage.latest_embedding_profile(brain)? else {
                println!("No hay perfil de embeddings.");
                return Ok(());
            };
            storage.delete_embedding_profile(brain, &profile.id)?;
            println!("Perfil de embeddings eliminado: {}", profile.id);
            Ok(())
        }
    }
}

pub(crate) fn client_config(
    config: &EmbeddingsConfig,
) -> Result<brain_embeddings::EmbeddingConfig> {
    brain_embeddings::EmbeddingConfig::from_settings(
        &config.mode,
        &config.model,
        &config.base_url,
        &config.api_key_env,
        config.dimensions,
    )
}
