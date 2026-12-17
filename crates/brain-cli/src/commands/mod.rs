mod agents;
mod api;
mod backup;
mod capture;
mod code;
mod context;
mod embeddings;
mod export;
mod frontmatter;
mod generation;
mod governance;
mod import;
mod items;
mod migrate;
mod session;
mod sync;
mod wiki_card;

pub use agents::{AgentsCommand, run_agents};
pub use api::serve;
pub use backup::{backup, restore};
pub use capture::{
    AutoRelateCommand, RememberInput, SearchInput, correction, decision, discovery, relate,
    relations, remember, run_auto_relate, search,
};
pub use code::{
    CommitsCommand, RepoCommand, run_commits, run_files, run_repo, run_scan, run_symbols,
};
pub use context::{ContextCommand, run_context};
pub use embeddings::{EmbeddingsCommand, run_embeddings};
pub use export::export;
pub use generation::{GenerateCommand, LlmCommand, run_generate, run_llm};
pub use governance::{
    AuditCommand, CuratorCommand, DoctorCommand, run_audit, run_curator, run_doctor,
};
pub use import::import;
pub use items::{ItemCommand, SourceCommand, TagCommand, run_item, run_source, run_tag};
pub use migrate::{MigrateCommand, run_migrate};
pub use session::{SessionCommand, run_session};
pub use sync::{JobsCommand, run_daemon, run_jobs, run_sync, run_watch};
pub use wiki_card::{
    CardCommand, GraphCommand, ReviewCommand, WikiCommand, run_card, run_graph, run_review,
    run_wiki,
};

use brain_core::KnowledgeItem;

pub(crate) fn parse_value<T>(value: &str) -> anyhow::Result<T>
where
    T: std::str::FromStr<Err = String>,
{
    value
        .parse()
        .map_err(|error: String| anyhow::anyhow!(error))
}

pub(crate) fn print_item(item: &KnowledgeItem) {
    println!("id: {}", item.id);
    println!("slug: {}", item.slug);
    println!("tipo: {}", item.kind);
    println!("estado: {}", item.status);
    println!("prioridad: {}", item.priority);
    println!("revisión: {}", item.revision);
    println!("título: {}", item.title);
    println!("resumen: {}", item.summary);
    println!("tags: {}", item.tags.join(", "));
    println!("creado: {}", item.created_at);
    println!("actualizado: {}", item.updated_at);
    if !item.content.is_empty() {
        println!("\n{}", item.content);
    }
}
