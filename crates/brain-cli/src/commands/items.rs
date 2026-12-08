use std::fs;
use std::path::PathBuf;

use anyhow::{Result, bail};
use brain_core::{ItemStatus, KnowledgeType, Priority, SourceKind};
use brain_storage::{NewSource, Storage, UpdateItem};
use clap::Subcommand;

use super::{parse_value, print_item};

#[derive(Subcommand)]
pub enum ItemCommand {
    List {
        #[arg(long)]
        kind: Option<String>,
        #[arg(long)]
        status: Option<String>,
        #[arg(long)]
        all: bool,
        #[arg(long, default_value_t = 20)]
        limit: usize,
        #[arg(long)]
        json: bool,
    },
    Show {
        item: String,
        #[arg(long)]
        json: bool,
    },
    Edit {
        item: String,
        #[arg(long)]
        title: Option<String>,
        #[arg(long)]
        summary: Option<String>,
        #[arg(long, conflicts_with = "content_file")]
        content: Option<String>,
        #[arg(long)]
        content_file: Option<PathBuf>,
        #[arg(long)]
        status: Option<String>,
        #[arg(long)]
        priority: Option<String>,
    },
    Archive {
        item: String,
    },
    Delete {
        item: String,
        #[arg(long)]
        yes: bool,
    },
    Revisions {
        item: String,
        #[arg(long)]
        json: bool,
    },
}

#[derive(Subcommand)]
pub enum TagCommand {
    Add {
        item: String,
        tag: String,
    },
    Remove {
        item: String,
        tag: String,
    },
    List {
        item: String,
        #[arg(long)]
        json: bool,
    },
}

#[derive(Subcommand)]
pub enum SourceCommand {
    Add {
        item: String,
        #[arg(long, default_value = "file")]
        kind: String,
        #[arg(long)]
        path: Option<String>,
        #[arg(long)]
        symbol: Option<String>,
        #[arg(long)]
        start_line: Option<i64>,
        #[arg(long)]
        end_line: Option<i64>,
        #[arg(long)]
        commit: Option<String>,
        #[arg(long)]
        content_hash: Option<String>,
        #[arg(long)]
        url: Option<String>,
    },
    List {
        item: String,
        #[arg(long)]
        json: bool,
    },
}

pub fn run_item(storage: &Storage, brain: &str, command: ItemCommand) -> Result<()> {
    match command {
        ItemCommand::List {
            kind,
            status,
            all,
            limit,
            json,
        } => {
            let kind: Option<KnowledgeType> = kind.map(|value| parse_value(&value)).transpose()?;
            let status: Option<ItemStatus> = status.map(|value| parse_value(&value)).transpose()?;
            let items = storage.list_items(brain, kind, status, all, limit)?;
            if json {
                println!("{}", serde_json::to_string_pretty(&items)?);
            } else if items.is_empty() {
                println!("No hay items.");
            } else {
                println!(
                    "{:<13} {:<24} {:<32} {:<12} REV",
                    "TIPO", "SLUG", "TITULO", "ESTADO"
                );
                for item in items {
                    println!(
                        "{:<13} {:<24} {:<32} {:<12} {}",
                        item.kind.as_str(),
                        item.slug,
                        item.title,
                        item.status.as_str(),
                        item.revision
                    );
                }
            }
        }
        ItemCommand::Show { item, json } => {
            let item = storage.get_item(brain, &item)?;
            if json {
                println!("{}", serde_json::to_string_pretty(&item)?);
            } else {
                print_item(&item);
                match item.kind {
                    KnowledgeType::Decision => {
                        if let Ok(detail) = storage.decision_detail(&item.id) {
                            println!("rationale: {}", detail.rationale);
                            println!("alternativas: {}", detail.alternatives);
                            println!("consecuencias: {}", detail.consequences);
                            if let Some(superseded) = detail.superseded_by {
                                println!("reemplazada por: {superseded}");
                            }
                        }
                    }
                    KnowledgeType::Correction => {
                        if let Ok(detail) = storage.correction_detail(&item.id) {
                            println!("contexto: {}", detail.context);
                            println!("solución: {}", detail.solution);
                            println!("evita: {}", detail.prevents);
                        }
                    }
                    KnowledgeType::Discovery => {
                        if let Ok(detail) = storage.discovery_detail(&item.id) {
                            println!("evidencia: {}", detail.evidence);
                            println!("confianza: {:.2}", detail.confidence);
                        }
                    }
                    _ => {}
                }
                for source in storage.item_sources(brain, &item.id)? {
                    println!(
                        "fuente: {} {}",
                        source.kind,
                        source
                            .path
                            .as_deref()
                            .or(source.url.as_deref())
                            .unwrap_or("")
                    );
                }
            }
        }
        ItemCommand::Edit {
            item,
            title,
            summary,
            content,
            content_file,
            status,
            priority,
        } => {
            let content = match (content, content_file) {
                (Some(text), _) => Some(text),
                (None, Some(path)) => Some(fs::read_to_string(path)?),
                (None, None) => None,
            };
            if title.is_none()
                && summary.is_none()
                && content.is_none()
                && status.is_none()
                && priority.is_none()
            {
                bail!("nada que actualizar");
            }
            let status: Option<ItemStatus> = status.map(|value| parse_value(&value)).transpose()?;
            let priority: Option<Priority> =
                priority.map(|value| parse_value(&value)).transpose()?;
            let updated = storage.update_item(
                brain,
                &item,
                UpdateItem {
                    title: title.as_deref(),
                    summary: summary.as_deref(),
                    content: content.as_deref(),
                    status,
                    priority,
                    ..UpdateItem::default()
                },
            )?;
            println!(
                "Item actualizado: {} (revisión {})",
                updated.slug, updated.revision
            );
        }
        ItemCommand::Archive { item } => {
            let item = storage.archive_item(brain, &item)?;
            println!("Item archivado: {} ({})", item.slug, item.status);
        }
        ItemCommand::Delete { item, yes } => {
            if !yes {
                bail!("confirmación requerida: repite con --yes para eliminar '{item}'");
            }
            storage.delete_item(brain, &item)?;
            println!("Item eliminado: {item}");
        }
        ItemCommand::Revisions { item, json } => {
            let revisions = storage.item_revisions(brain, &item)?;
            if json {
                println!("{}", serde_json::to_string_pretty(&revisions)?);
            } else {
                for revision in revisions {
                    println!(
                        "r{:<4} {:<24} {}",
                        revision.revision, revision.created_at, revision.title
                    );
                }
            }
        }
    }
    Ok(())
}

pub fn run_tag(storage: &Storage, brain: &str, command: TagCommand) -> Result<()> {
    match command {
        TagCommand::Add { item, tag } => {
            let tags = storage.add_item_tag(brain, &item, &tag)?;
            println!("Tags: {}", tags.join(", "));
        }
        TagCommand::Remove { item, tag } => {
            let tags = storage.remove_item_tag(brain, &item, &tag)?;
            println!("Tags: {}", tags.join(", "));
        }
        TagCommand::List { item, json } => {
            let item = storage.get_item(brain, &item)?;
            if json {
                println!("{}", serde_json::to_string_pretty(&item.tags)?);
            } else {
                println!("{}", item.tags.join(", "));
            }
        }
    }
    Ok(())
}

pub fn run_source(storage: &Storage, brain: &str, command: SourceCommand) -> Result<()> {
    match command {
        SourceCommand::Add {
            item,
            kind,
            path,
            symbol,
            start_line,
            end_line,
            commit,
            content_hash,
            url,
        } => {
            let kind: SourceKind = parse_value(&kind)?;
            let mut input = NewSource::new(kind);
            input.path = path.as_deref();
            input.symbol = symbol.as_deref();
            input.start_line = start_line;
            input.end_line = end_line;
            input.commit_hash = commit.as_deref();
            input.content_hash = content_hash.as_deref();
            input.url = url.as_deref();
            let source = storage.add_item_source(brain, &item, input)?;
            println!("Fuente añadida: {} ({})", source.id, source.kind);
        }
        SourceCommand::List { item, json } => {
            let sources = storage.item_sources(brain, &item)?;
            if json {
                println!("{}", serde_json::to_string_pretty(&sources)?);
            } else {
                for source in sources {
                    println!(
                        "{}  {}  {}",
                        source.id,
                        source.kind,
                        source
                            .path
                            .as_deref()
                            .or(source.url.as_deref())
                            .unwrap_or("")
                    );
                }
            }
        }
    }
    Ok(())
}
