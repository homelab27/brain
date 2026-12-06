use std::collections::HashSet;
use std::path::{Path, PathBuf};
use std::time::Duration;

use anyhow::{Context, Result, bail};
use brain_core::SyncReport;
use brain_storage::{ScanContext, Storage};
use clap::Subcommand;

#[derive(Subcommand)]
pub enum JobsCommand {
    List {
        #[arg(long)]
        status: Option<String>,
        #[arg(long, default_value_t = 20)]
        limit: usize,
        #[arg(long)]
        json: bool,
    },
}

pub fn run_sync(
    storage: &Storage,
    brain: &str,
    path: Option<PathBuf>,
    commit_limit: usize,
    json: bool,
) -> Result<()> {
    let report = sync_once(storage, brain, path, commit_limit)?;
    if json {
        println!("{}", serde_json::to_string_pretty(&report)?);
    } else {
        print_report(&report);
    }
    Ok(())
}

pub fn run_watch(
    storage: &Storage,
    brain: &str,
    path: Option<PathBuf>,
    interval_sec: u64,
    once: bool,
) -> Result<()> {
    loop {
        match sync_once(storage, brain, path.clone(), 200) {
            Ok(report) => print_report(&report),
            Err(error) => {
                if once {
                    return Err(error);
                }
                eprintln!("watch: {error}");
            }
        }
        if once {
            break;
        }
        std::thread::sleep(Duration::from_secs(interval_sec.max(1)));
    }
    Ok(())
}

pub fn run_daemon(storage: &Storage, brain: &str, interval_sec: u64, once: bool) -> Result<()> {
    let repositories = storage.list_repositories(brain)?;
    if repositories.is_empty() {
        bail!("no hay repositorios; usa brain repo add");
    }
    loop {
        for repository in &repositories {
            let root = Path::new(&repository.root_path);
            if !brain_git::is_git_repository(root) {
                println!("{}: omitido (no es git)", repository.name);
                continue;
            }
            match sync_once(
                storage,
                brain,
                Some(PathBuf::from(&repository.root_path)),
                200,
            ) {
                Ok(report) => print_report(&report),
                Err(error) => {
                    if once {
                        return Err(error);
                    }
                    eprintln!("daemon {}: {error}", repository.name);
                }
            }
        }
        if once {
            break;
        }
        std::thread::sleep(Duration::from_secs(interval_sec.max(1)));
    }
    Ok(())
}

pub fn run_jobs(storage: &Storage, brain: &str, command: JobsCommand) -> Result<()> {
    match command {
        JobsCommand::List {
            status,
            limit,
            json,
        } => {
            let jobs = storage.list_jobs(brain, status.as_deref(), limit)?;
            if json {
                println!("{}", serde_json::to_string_pretty(&jobs)?);
            } else if jobs.is_empty() {
                println!("No hay trabajos.");
            } else {
                for job in jobs {
                    println!(
                        "{}  {:<12} {:<10} {}{}",
                        job.id,
                        job.kind,
                        job.status,
                        job.created_at,
                        job.error
                            .map(|error| format!("  error: {error}"))
                            .unwrap_or_default()
                    );
                }
            }
        }
    }
    Ok(())
}

fn sync_once(
    storage: &Storage,
    brain: &str,
    path: Option<PathBuf>,
    commit_limit: usize,
) -> Result<SyncReport> {
    let root = path.unwrap_or_else(|| std::env::current_dir().expect("directorio actual"));
    let root = root
        .canonicalize()
        .with_context(|| format!("ruta inválida: {}", root.display()))?;
    if !brain_git::is_git_repository(&root) {
        bail!("no es un repositorio git: {}", root.display());
    }
    let repository = storage.ensure_repository(brain, &root, None)?;
    let branch = brain_git::current_branch(&root)?;
    let commit = brain_git::head_commit(&root).ok();
    let job_id = storage.start_job(
        brain,
        "git_sync",
        serde_json::json!({"repository": repository.name, "root": root}),
    )?;

    let result = (|| -> Result<SyncReport> {
        let last = storage.last_snapshot(&repository.id)?;
        let known = storage.file_hashes(&repository.id)?;
        let output = brain_scanner::scan(&root, &known)?;
        let seen: HashSet<&str> = output.files.iter().map(|file| file.path.as_str()).collect();
        let removed = known
            .keys()
            .filter(|path| !seen.contains(path.as_str()))
            .count() as i64;
        let changed = output.files.iter().filter(|file| !file.unchanged).count() as i64;
        let unchanged = output.files.iter().filter(|file| file.unchanged).count() as i64;
        let commit_changed = last
            .as_ref()
            .and_then(|snapshot| snapshot.commit_hash.as_deref())
            != commit.as_deref();
        let branch_changed =
            last.as_ref().map(|snapshot| snapshot.branch.as_str()) != Some(branch.as_str());
        let should_store =
            last.is_none() || changed > 0 || removed > 0 || commit_changed || branch_changed;
        let mut snapshot_id = last
            .as_ref()
            .map(|snapshot| snapshot.id.clone())
            .unwrap_or_default();
        let mut commits = 0i64;
        if should_store {
            let scan = storage.store_scan_with_context(
                brain,
                &root,
                &output.files,
                output.skipped,
                ScanContext {
                    branch: Some(&branch),
                    commit: commit.as_deref(),
                },
            )?;
            snapshot_id = scan.snapshot_id;
            if changed > 0 || removed > 0 {
                storage.build_code_graph(brain)?;
            }
            let history = brain_git::read_commits(&root, commit_limit)?;
            storage.ingest_commits(brain, &repository.id, &history)?;
            storage.update_repository_branch(&repository.id, &branch, commit.as_deref())?;
            commits = history.len() as i64;
        }
        Ok(SyncReport {
            repository: repository.name.clone(),
            branch,
            commit,
            changed_files: changed,
            removed_files: removed,
            unchanged_files: unchanged,
            skipped_files: output.skipped,
            commits,
            snapshot_id,
        })
    })();

    match result {
        Ok(report) => {
            let value = serde_json::to_value(&report)?;
            storage.finish_job(&job_id, true, Some(&value), None)?;
            Ok(report)
        }
        Err(error) => {
            storage.finish_job(&job_id, false, None, Some(&error.to_string()))?;
            Err(error)
        }
    }
}

fn print_report(report: &SyncReport) {
    println!(
        "Sync {}: {} cambios, {} eliminados, {} sin cambios · rama {} · commit {} · {} commits",
        report.repository,
        report.changed_files,
        report.removed_files,
        report.unchanged_files,
        report.branch,
        report
            .commit
            .as_deref()
            .map(|commit| &commit[..commit.len().min(12)])
            .unwrap_or("-"),
        report.commits
    );
}
