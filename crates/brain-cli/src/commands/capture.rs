use anyhow::{Result, bail};
use brain_core::{ItemSource, KnowledgeType, RelationOrigin, RelationType};
use brain_storage::{AutoRelateOptions, ItemDetails, NewItem, SearchOptions, Storage};
use clap::Subcommand;

use super::embeddings::client_config;
use super::parse_value;
use crate::config::{Config, EmbeddingsConfig};

#[derive(Subcommand)]
pub enum AutoRelateCommand {
    /// Crea relaciones y propuestas para items ya guardados usando sus embeddings
    Backfill,
}

pub fn run_auto_relate(
    storage: &Storage,
    brain: &str,
    command: AutoRelateCommand,
    config: &Config,
) -> Result<()> {
    match command {
        AutoRelateCommand::Backfill => {
            let options = config.auto_relate_backfill_options()?;
            let result = storage.backfill_auto_relations(brain, &options)?;
            println!(
                "Backfill completado: {} items, {} relaciones, {} propuestas",
                result.items, result.relations, result.proposals
            );
        }
    }
    Ok(())
}

pub struct RememberInput {
    pub text: String,
    pub title: Option<String>,
    pub summary: Option<String>,
    pub tags: Vec<String>,
    pub source: String,
    pub allow_duplicate: bool,
}

pub fn remember(
    storage: &Storage,
    brain: &str,
    input: RememberInput,
    auto_relate: Option<&AutoRelateOptions>,
) -> Result<()> {
    let RememberInput {
        text,
        title,
        summary,
        tags,
        source,
        allow_duplicate,
    } = input;
    let source: ItemSource = parse_value(&source)?;
    let title = title.unwrap_or_else(|| first_line(&text, 60));
    let summary = summary.unwrap_or_else(|| summarize(&text, 200));
    let mut item_input = NewItem::new(KnowledgeType::Memory, &title, &text);
    item_input.summary = &summary;
    item_input.tags = tags;
    item_input.source = source;
    item_input.allow_duplicate = allow_duplicate;
    let item = storage.create_item(brain, item_input)?;
    auto_relate_after_save(storage, brain, &item.id, auto_relate);
    println!("Memoria guardada: {} ({})", item.slug, item.id);
    Ok(())
}

#[allow(clippy::too_many_arguments)]
pub fn decision(
    storage: &Storage,
    brain: &str,
    title: &str,
    rationale: &str,
    alternatives: Vec<String>,
    consequences: &str,
    tags: Vec<String>,
    auto_relate: Option<&AutoRelateOptions>,
) -> Result<()> {
    let summary = summarize(rationale, 200);
    let mut input = NewItem::new(KnowledgeType::Decision, title, rationale);
    input.summary = &summary;
    input.tags = tags;
    input.details = ItemDetails::Decision {
        rationale,
        alternatives: &alternatives,
        consequences,
    };
    let item = storage.create_item(brain, input)?;
    auto_relate_after_save(storage, brain, &item.id, auto_relate);
    println!("Decisión guardada: {} ({})", item.slug, item.id);
    Ok(())
}

#[allow(clippy::too_many_arguments)]
pub fn discovery(
    storage: &Storage,
    brain: &str,
    title: &str,
    evidence: &str,
    confidence: f64,
    tags: Vec<String>,
    auto_relate: Option<&AutoRelateOptions>,
) -> Result<()> {
    let summary = summarize(evidence, 200);
    let mut input = NewItem::new(KnowledgeType::Discovery, title, evidence);
    input.summary = &summary;
    input.tags = tags;
    input.details = ItemDetails::Discovery {
        evidence,
        confidence,
    };
    let item = storage.create_item(brain, input)?;
    auto_relate_after_save(storage, brain, &item.id, auto_relate);
    println!("Descubrimiento guardado: {} ({})", item.slug, item.id);
    Ok(())
}

#[allow(clippy::too_many_arguments)]
pub fn correction(
    storage: &Storage,
    brain: &str,
    title: &str,
    context: &str,
    solution: &str,
    prevents: &str,
    tags: Vec<String>,
    auto_relate: Option<&AutoRelateOptions>,
) -> Result<()> {
    let summary = summarize(solution, 200);
    let mut input = NewItem::new(KnowledgeType::Correction, title, solution);
    input.summary = &summary;
    input.tags = tags;
    input.details = ItemDetails::Correction {
        context,
        solution,
        prevents,
    };
    let item = storage.create_item(brain, input)?;
    auto_relate_after_save(storage, brain, &item.id, auto_relate);
    println!("Corrección guardada: {} ({})", item.slug, item.id);
    Ok(())
}

fn auto_relate_after_save(
    storage: &Storage,
    brain: &str,
    item_id: &str,
    auto_relate: Option<&AutoRelateOptions>,
) {
    if let Some(options) = auto_relate
        && let Err(error) = storage.auto_relate_new_item(brain, item_id, options)
    {
        eprintln!("auto-relate: {error}");
    }
}

pub struct SearchInput {
    pub query: String,
    pub kind: Option<String>,
    pub status: Option<String>,
    pub tags: Vec<String>,
    pub limit: usize,
    pub json: bool,
    pub mode: String,
}

pub fn search(
    storage: &Storage,
    brain: &str,
    input: SearchInput,
    embeddings: &EmbeddingsConfig,
) -> Result<()> {
    let SearchInput {
        query,
        kind,
        status,
        tags,
        limit,
        json,
        mode,
    } = input;
    let options = SearchOptions {
        kind: kind.map(|value| parse_value(&value)).transpose()?,
        status: status.map(|value| parse_value(&value)).transpose()?,
        tags,
        limit,
    };
    match mode.to_lowercase().as_str() {
        "lexical" => {
            let hits = storage.search_items(brain, &query, options.clone())?;
            if json {
                let values: Vec<serde_json::Value> = hits
                    .iter()
                    .map(|hit| {
                        serde_json::json!({
                            "id": hit.id,
                            "kind": hit.kind.as_str(),
                            "slug": hit.slug,
                            "title": hit.title,
                            "summary": hit.summary,
                            "status": hit.status.as_str(),
                            "score": hit.score,
                            "snippet": hit.snippet,
                            "tags": hit.tags,
                        })
                    })
                    .collect();
                println!("{}", serde_json::to_string_pretty(&values)?);
            } else if hits.is_empty() {
                println!("Sin resultados.");
            } else {
                for hit in hits {
                    println!(
                        "{:.4}  {:<13} {:<24} {}",
                        hit.score,
                        hit.kind.as_str(),
                        hit.slug,
                        hit.title
                    );
                    if !hit.snippet.is_empty() {
                        println!("    {}", hit.snippet);
                    }
                }
            }
            Ok(())
        }
        "vector" => {
            let client = client_config(embeddings)?;
            let Some(profile) = storage.latest_embedding_profile(brain)? else {
                bail!("no hay índice de embeddings; ejecuta brain embeddings build");
            };
            let vector = query_embedding(&client, &query)?;
            let hits = storage.vector_search_filtered(brain, &profile.id, &vector, &options)?;
            print_vector_hits(storage, brain, &hits, json)
        }
        "hybrid" => {
            let profile = storage.latest_embedding_profile(brain)?;
            let (vector, effective_mode, warning) = match embeddings.mode.as_str() {
                "local" | "remote" => match client_config(embeddings) {
                    Ok(client) => match &profile {
                        Some(_) => (Some(query_embedding(&client, &query)?), "hybrid", None),
                        None => (
                            None,
                            "hybrid_lexical_graph",
                            Some("sin índice de embeddings; se usa BM25 + grafo".to_string()),
                        ),
                    },
                    Err(error) => (None, "hybrid_lexical_graph", Some(error.to_string())),
                },
                "agent" => (
                    None,
                    "hybrid_lexical_graph_agent",
                    Some("el modo agent no aporta embeddings; se usa BM25 + grafo".to_string()),
                ),
                _ => (
                    None,
                    "hybrid_lexical_graph",
                    Some("embeddings deshabilitados; se usa BM25 + grafo".to_string()),
                ),
            };
            let hits = storage.hybrid_search(
                brain,
                &query,
                vector.as_deref(),
                profile.as_ref().map(|profile| profile.id.as_str()),
                options.clone(),
                true,
            )?;
            if json {
                println!(
                    "{}",
                    serde_json::to_string_pretty(&serde_json::json!({
                        "mode": effective_mode,
                        "warning": warning,
                        "hits": hits
                    }))?
                );
            } else {
                if let Some(warning) = warning {
                    println!("AVISO: {warning}");
                }
                println!("Modo: {effective_mode}");
                for hit in hits {
                    println!(
                        "{:.4}  {:<13} {:<24} {} ({})",
                        hit.score, hit.kind, hit.slug, hit.title, hit.reason
                    );
                }
            }
            Ok(())
        }
        other => bail!("modo de búsqueda inválido: {other} (lexical, vector, hybrid)"),
    }
}

fn query_embedding(client: &brain_embeddings::EmbeddingConfig, query: &str) -> Result<Vec<f32>> {
    let mut vectors = brain_embeddings::embed_texts(client, &[query.to_string()])?;
    vectors
        .pop()
        .ok_or_else(|| anyhow::anyhow!("el proveedor no devolvió embedding para la consulta"))
}

fn print_vector_hits(
    storage: &Storage,
    brain: &str,
    hits: &[(String, f64)],
    json: bool,
) -> Result<()> {
    if json {
        let values: Vec<serde_json::Value> = hits
            .iter()
            .filter_map(|(id, score)| {
                storage.get_item(brain, id).ok().map(|item| {
                    serde_json::json!({
                        "id": item.id,
                        "kind": item.kind.as_str(),
                        "slug": item.slug,
                        "title": item.title,
                        "summary": item.summary,
                        "status": item.status.as_str(),
                        "score": score
                    })
                })
            })
            .collect();
        println!("{}", serde_json::to_string_pretty(&values)?);
    } else if hits.is_empty() {
        println!("Sin resultados.");
    } else {
        for (id, score) in hits {
            if let Ok(item) = storage.get_item(brain, id) {
                println!(
                    "{score:.4}  {:<13} {:<24} {}",
                    item.kind.as_str(),
                    item.slug,
                    item.title
                );
            }
        }
    }
    Ok(())
}

pub fn relate(
    storage: &Storage,
    brain: &str,
    source: &str,
    target: &str,
    relation: &str,
    confidence: f64,
    origin: &str,
) -> Result<()> {
    let relation: RelationType = parse_value(relation)?;
    let origin: RelationOrigin = parse_value(origin)?;
    let created = storage.add_relation(brain, source, target, relation, confidence, origin)?;
    println!(
        "Relación creada: {} -> {} ({})",
        created.source_id, created.target_id, created.relation_type
    );
    Ok(())
}

pub fn relations(storage: &Storage, brain: &str, item: &str, json: bool) -> Result<()> {
    let relations = storage.item_relations(brain, item)?;
    if json {
        println!("{}", serde_json::to_string_pretty(&relations)?);
    } else if relations.is_empty() {
        println!("Sin relaciones.");
    } else {
        for relation in relations {
            println!(
                "{}  {} -> {}  {}  conf={:.2}",
                relation.id,
                relation.source_id,
                relation.target_id,
                relation.relation_type,
                relation.confidence
            );
        }
    }
    Ok(())
}

fn first_line(text: &str, max: usize) -> String {
    let line = text
        .lines()
        .map(str::trim)
        .find(|line| !line.is_empty())
        .unwrap_or("Memoria");
    truncate(line, max)
}

fn summarize(text: &str, max: usize) -> String {
    let collapsed = text.split_whitespace().collect::<Vec<_>>().join(" ");
    truncate(&collapsed, max)
}

fn truncate(value: &str, max: usize) -> String {
    if value.chars().count() <= max {
        value.to_string()
    } else {
        let mut text: String = value.chars().take(max).collect();
        text.push('…');
        text
    }
}
