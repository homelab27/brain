use std::env;
use std::path::PathBuf;

use anyhow::{Context, Result};
use brain_storage::Storage;
use clap::Subcommand;

#[derive(Subcommand)]
pub enum RepoCommand {
    Add {
        path: PathBuf,
        #[arg(long)]
        name: Option<String>,
    },
    List {
        #[arg(long)]
        json: bool,
    },
    Remove {
        id: String,
    },
}

pub fn run_repo(storage: &Storage, brain: &str, command: RepoCommand) -> Result<()> {
    match command {
        RepoCommand::Add { path, name } => {
            let repository = storage.ensure_repository(brain, &path, name.as_deref())?;
            println!(
                "Repositorio: {} ({})\nRuta: {}",
                repository.name, repository.id, repository.root_path
            );
        }
        RepoCommand::List { json } => {
            let repositories = storage.list_repositories(brain)?;
            if json {
                println!("{}", serde_json::to_string_pretty(&repositories)?);
            } else if repositories.is_empty() {
                println!("No hay repositorios.");
            } else {
                println!("{:<38} {:<24} RUTA", "ID", "NOMBRE");
                for repository in repositories {
                    println!(
                        "{:<38} {:<24} {}",
                        repository.id, repository.name, repository.root_path
                    );
                }
            }
        }
        RepoCommand::Remove { id } => {
            storage.delete_repository(brain, &id)?;
            println!("Repositorio eliminado: {id}");
        }
    }
    Ok(())
}

pub fn run_scan(storage: &Storage, brain: &str, path: Option<PathBuf>, json: bool) -> Result<()> {
    let root = path.unwrap_or_else(|| env::current_dir().expect("directorio actual"));
    let root = root
        .canonicalize()
        .with_context(|| format!("ruta inválida: {}", root.display()))?;
    let repository = storage.ensure_repository(brain, &root, None)?;
    let hashes = storage.file_hashes(&repository.id)?;
    let output = brain_scanner::scan(&root, &hashes)?;
    let report = storage.store_scan(brain, &root, &output.files, output.skipped)?;
    if json {
        println!("{}", serde_json::to_string_pretty(&report)?);
    } else {
        println!(
            "Repositorio: {} ({})\nSnapshot: {}\nArchivos: {} · símbolos: {} · chunks: {} · sin cambios: {} · omitidos: {}",
            repository.name,
            repository.id,
            report.snapshot_id,
            report.stats.files,
            report.stats.symbols,
            report.stats.chunks,
            report.stats.unchanged_files,
            report.stats.skipped_files
        );
        if !report.stats.languages.is_empty() {
            let languages: Vec<String> = report
                .stats
                .languages
                .iter()
                .map(|(language, count)| format!("{language}:{count}"))
                .collect();
            println!("Lenguajes: {}", languages.join(", "));
        }
    }
    Ok(())
}

pub fn run_symbols(
    storage: &Storage,
    brain: &str,
    query: &str,
    limit: usize,
    json: bool,
) -> Result<()> {
    let hits = storage.search_symbols(brain, query, limit)?;
    if json {
        println!("{}", serde_json::to_string_pretty(&hits)?);
    } else if hits.is_empty() {
        println!("Sin símbolos.");
    } else {
        for hit in hits {
            println!(
                "{:<10} {:<24} {}:{}  {}",
                hit.kind,
                hit.name,
                hit.path,
                hit.start_line,
                hit.signature.unwrap_or_default()
            );
        }
    }
    Ok(())
}

pub fn run_files(storage: &Storage, brain: &str, limit: usize, json: bool) -> Result<()> {
    let files = storage.list_code_files(brain, limit)?;
    if json {
        println!("{}", serde_json::to_string_pretty(&files)?);
    } else if files.is_empty() {
        println!("No hay archivos indexados.");
    } else {
        println!("{:<44} {:<14} {:>8}  HASH", "PATH", "LANG", "BYTES");
        for file in files {
            println!(
                "{:<44} {:<14} {:>8}  {}",
                file.path,
                file.language.unwrap_or_else(|| "text".into()),
                file.size_bytes,
                &file.content_hash[..file.content_hash.len().min(12)]
            );
        }
    }
    Ok(())
}
