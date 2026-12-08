use std::fs;
use std::path::PathBuf;

use anyhow::Result;
use brain_core::{ItemStatus, KnowledgeType, Priority, ReviewStatus, Scope};
use brain_storage::{NewItem, Storage, UpdateItem};
use clap::Subcommand;

use super::{parse_value, print_item};

#[derive(Subcommand)]
pub enum WikiCommand {
    Create {
        title: String,
        #[arg(long, conflicts_with = "content_file")]
        content: Option<String>,
        #[arg(long)]
        content_file: Option<PathBuf>,
        #[arg(long)]
        summary: Option<String>,
        #[arg(long)]
        tag: Vec<String>,
        #[arg(long)]
        status: Option<String>,
    },
    List {
        #[arg(long)]
        status: Option<String>,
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
}

#[derive(Subcommand)]
pub enum CardCommand {
    Create {
        title: String,
        #[arg(long, default_value = "general")]
        card_type: String,
        #[arg(long, conflicts_with = "content_file")]
        content: Option<String>,
        #[arg(long)]
        content_file: Option<PathBuf>,
        #[arg(long)]
        summary: Option<String>,
        #[arg(long)]
        tag: Vec<String>,
        #[arg(long, default_value = "normal")]
        priority: String,
        #[arg(long, default_value = "project")]
        scope: String,
        #[arg(long)]
        status: Option<String>,
    },
    List {
        #[arg(long)]
        status: Option<String>,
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
    Review {
        item: String,
        #[arg(long)]
        by: Option<String>,
    },
    Approve {
        item: String,
        #[arg(long)]
        by: Option<String>,
        #[arg(long, default_value = "")]
        notes: String,
    },
    Reject {
        item: String,
        #[arg(long)]
        by: Option<String>,
        #[arg(long, default_value = "")]
        notes: String,
    },
    Deprecate {
        item: String,
    },
}

#[derive(Subcommand)]
pub enum ReviewCommand {
    List {
        #[arg(long)]
        status: Option<String>,
        #[arg(long, default_value_t = 20)]
        limit: usize,
        #[arg(long)]
        json: bool,
    },
}

#[derive(Subcommand)]
pub enum GraphCommand {
    Sync,
    Neighbors {
        item: String,
        #[arg(long, default_value_t = 1)]
        depth: u32,
        #[arg(long)]
        json: bool,
    },
    Stats {
        #[arg(long)]
        json: bool,
    },
    CodeBuild {
        #[arg(long)]
        json: bool,
    },
    CodeStats {
        #[arg(long)]
        json: bool,
    },
    Dependencies {
        target: String,
        #[arg(long, default_value_t = 3)]
        depth: u32,
        #[arg(long)]
        json: bool,
    },
    Impact {
        target: String,
        #[arg(long, default_value_t = 3)]
        depth: u32,
        #[arg(long)]
        json: bool,
    },
}

pub fn run_wiki(storage: &Storage, brain: &str, command: WikiCommand) -> Result<()> {
    match command {
        WikiCommand::Create {
            title,
            content,
            content_file,
            summary,
            tag,
            status,
        } => {
            let content = read_content(content, content_file)?;
            let summary = summary.unwrap_or_default();
            let mut input = NewItem::new(KnowledgeType::Wiki, &title, &content);
            input.summary = &summary;
            input.tags = tag;
            input.status = status
                .as_deref()
                .map(parse_value::<ItemStatus>)
                .transpose()?;
            let item = storage.create_item(brain, input)?;
            println!("Wiki creada: {} ({})", item.slug, item.id);
        }
        WikiCommand::List {
            status,
            limit,
            json,
        } => {
            let status = status
                .as_deref()
                .map(parse_value::<ItemStatus>)
                .transpose()?;
            let items =
                storage.list_items(brain, Some(KnowledgeType::Wiki), status, true, limit)?;
            print_items(&items, json)?;
        }
        WikiCommand::Show { item, json } => {
            let item = storage.get_item(brain, &item)?;
            if json {
                println!("{}", serde_json::to_string_pretty(&item)?);
            } else {
                print_item(&item);
            }
        }
        WikiCommand::Edit {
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
            let updated = storage.update_item(
                brain,
                &item,
                UpdateItem {
                    title: title.as_deref(),
                    summary: summary.as_deref(),
                    content: content.as_deref(),
                    status: status
                        .as_deref()
                        .map(parse_value::<ItemStatus>)
                        .transpose()?,
                    priority: priority
                        .as_deref()
                        .map(parse_value::<Priority>)
                        .transpose()?,
                    ..UpdateItem::default()
                },
            )?;
            println!(
                "Wiki actualizada: {} (revisión {})",
                updated.slug, updated.revision
            );
        }
        WikiCommand::Archive { item } => {
            let item = storage.archive_item(brain, &item)?;
            println!("Wiki archivada: {} ({})", item.slug, item.status);
        }
    }
    Ok(())
}

pub fn run_card(storage: &Storage, brain: &str, command: CardCommand) -> Result<()> {
    match command {
        CardCommand::Create {
            title,
            card_type,
            content,
            content_file,
            summary,
            tag,
            priority,
            scope,
            status,
        } => {
            let content = read_content(content, content_file)?;
            let summary = summary.unwrap_or_default();
            let mut input = NewItem::new(KnowledgeType::Card, &title, &content);
            input.card_type = Some(&card_type);
            input.summary = &summary;
            input.tags = tag;
            input.priority = Some(parse_value::<Priority>(&priority)?);
            input.scope = Some(parse_value::<Scope>(&scope)?);
            input.status = status
                .as_deref()
                .map(parse_value::<ItemStatus>)
                .transpose()?;
            let item = storage.create_item(brain, input)?;
            println!(
                "Card creada: {} ({}, {})",
                item.slug,
                item.card_type.as_deref().unwrap_or(""),
                item.id
            );
        }
        CardCommand::List {
            status,
            limit,
            json,
        } => {
            let status = status
                .as_deref()
                .map(parse_value::<ItemStatus>)
                .transpose()?;
            let items =
                storage.list_items(brain, Some(KnowledgeType::Card), status, true, limit)?;
            print_items(&items, json)?;
        }
        CardCommand::Show { item, json } => {
            let item = storage.get_item(brain, &item)?;
            if json {
                println!("{}", serde_json::to_string_pretty(&item)?);
            } else {
                print_item(&item);
                if let Some(card_type) = &item.card_type {
                    println!("card_type: {card_type}");
                }
            }
        }
        CardCommand::Review { item, by } => {
            let review = storage.submit_review(brain, &item, by.as_deref())?;
            println!("Revisión solicitada: {} ({})", review.id, review.status);
        }
        CardCommand::Approve { item, by, notes } => {
            let item = storage.resolve_review(brain, &item, true, by.as_deref(), &notes)?;
            println!("Item aprobado: {} ({})", item.slug, item.status);
        }
        CardCommand::Reject { item, by, notes } => {
            let item = storage.resolve_review(brain, &item, false, by.as_deref(), &notes)?;
            println!("Item rechazado: {} ({})", item.slug, item.status);
        }
        CardCommand::Deprecate { item } => {
            let updated = storage.update_item(
                brain,
                &item,
                UpdateItem {
                    status: Some(ItemStatus::Deprecated),
                    ..UpdateItem::default()
                },
            )?;
            println!("Item deprecado: {} ({})", updated.slug, updated.status);
        }
    }
    Ok(())
}

pub fn run_review(storage: &Storage, brain: &str, command: ReviewCommand) -> Result<()> {
    match command {
        ReviewCommand::List {
            status,
            limit,
            json,
        } => {
            let status = status
                .as_deref()
                .map(parse_value::<ReviewStatus>)
                .transpose()?;
            let reviews = storage.reviews(brain, status, limit)?;
            if json {
                println!("{}", serde_json::to_string_pretty(&reviews)?);
            } else if reviews.is_empty() {
                println!("No hay revisiones.");
            } else {
                for review in reviews {
                    let title = review
                        .item_id
                        .as_deref()
                        .and_then(|id| storage.get_item(brain, id).ok())
                        .map(|item| item.title)
                        .unwrap_or_default();
                    println!(
                        "{}  {:<9} {:<24} {}",
                        review.id, review.status, review.created_at, title
                    );
                }
            }
        }
    }
    Ok(())
}

pub fn run_graph(storage: &Storage, brain: &str, command: GraphCommand) -> Result<()> {
    match command {
        GraphCommand::Sync => {
            let stats = storage.sync_knowledge_graph(brain)?;
            println!(
                "Grafo sincronizado: {} nodos, {} aristas",
                stats.nodes, stats.edges
            );
        }
        GraphCommand::Neighbors { item, depth, json } => {
            storage.sync_knowledge_graph(brain)?;
            let neighbors = storage.graph_neighbors(brain, &item, depth)?;
            if json {
                println!("{}", serde_json::to_string_pretty(&neighbors)?);
            } else if neighbors.is_empty() {
                println!("Sin vecinos.");
            } else {
                for neighbor in neighbors {
                    println!(
                        "d{}  {:<13} {:<24} {} ({})",
                        neighbor.depth,
                        neighbor.kind.as_str(),
                        neighbor.id,
                        neighbor.title,
                        neighbor.relation
                    );
                }
            }
        }
        GraphCommand::Stats { json } => {
            let stats = storage.graph_stats(brain)?;
            if json {
                println!("{}", serde_json::to_string_pretty(&stats)?);
            } else {
                println!("Nodos: {}  Aristas: {}", stats.nodes, stats.edges);
            }
        }
        GraphCommand::CodeBuild { json } => super::code::build_code_graph(storage, brain, json)?,
        GraphCommand::CodeStats { json } => super::code::code_graph_stats(storage, brain, json)?,
        GraphCommand::Dependencies {
            target,
            depth,
            json,
        } => super::code::run_impact(storage, brain, &target, depth, false, json)?,
        GraphCommand::Impact {
            target,
            depth,
            json,
        } => super::code::run_impact(storage, brain, &target, depth, true, json)?,
    }
    Ok(())
}

fn read_content(content: Option<String>, file: Option<PathBuf>) -> Result<String> {
    match (content, file) {
        (Some(text), _) => Ok(text),
        (None, Some(path)) => Ok(fs::read_to_string(path)?),
        (None, None) => Ok(String::new()),
    }
}

fn print_items(items: &[brain_core::KnowledgeItem], json: bool) -> Result<()> {
    if json {
        println!("{}", serde_json::to_string_pretty(items)?);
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
    Ok(())
}
