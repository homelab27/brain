//! Exportación del almacén SQLite legado (v1.x) a cerebros markdown.

use std::collections::{HashMap, HashSet};
use std::fs;
use std::path::Path;

use brain_core::{BrainError, slugify, validate_slug};
use rusqlite::{Connection, OpenFlags, OptionalExtension, params};
use serde::Serialize;
use serde_yaml_ng::Value;

use crate::page::{Page, Relation, first_line, now_iso};
use crate::repo::{BrainRepo, init_brain_dir, run_git};

#[derive(Debug, Default, Serialize)]
pub struct ExportReport {
    pub brains: usize,
    pub pages: usize,
    pub sessions: usize,
    pub relations: usize,
    pub attachments: usize,
    pub skipped_deleted: usize,
}

fn db(error: rusqlite::Error) -> BrainError {
    BrainError::Storage(error.to_string())
}

struct LegacyBrain {
    id: String,
    slug: String,
    name: String,
    kind: String,
    description: String,
    status: String,
    created_at: String,
    updated_at: String,
}

struct LegacySession {
    id: String,
    goal: String,
    agent: Option<String>,
    client: Option<String>,
    status: String,
    summary: Option<String>,
    started_at: String,
    closed_at: Option<String>,
}

struct LegacyItem {
    id: String,
    old_type: String,
    slug: String,
    title: String,
    summary: String,
    content: String,
    status: String,
    priority: String,
    scope: String,
    author: Option<String>,
    source: String,
    metadata: String,
    card_type: Option<String>,
    created_at: String,
    updated_at: String,
    deleted_at: Option<String>,
}

/// Exporta todos los cerebros (o solo `only_brain`) de una base SQLite v1.x.
pub fn export_legacy(
    db_path: &Path,
    out_root: &Path,
    only_brain: Option<&str>,
    git: bool,
) -> Result<ExportReport, BrainError> {
    let conn =
        Connection::open_with_flags(db_path, OpenFlags::SQLITE_OPEN_READ_ONLY).map_err(db)?;
    let db_dir = db_path
        .parent()
        .unwrap_or_else(|| Path::new("."))
        .to_path_buf();
    let mut report = ExportReport::default();

    let brains: Vec<LegacyBrain> = {
        let mut stmt = conn
            .prepare(
                "SELECT id, slug, name, kind, description, status, created_at, updated_at
                 FROM brains ORDER BY slug",
            )
            .map_err(db)?;
        let rows = stmt
            .query_map([], |row| {
                Ok(LegacyBrain {
                    id: row.get(0)?,
                    slug: row.get(1)?,
                    name: row.get(2)?,
                    kind: row.get(3)?,
                    description: row.get(4)?,
                    status: row.get(5)?,
                    created_at: row.get(6)?,
                    updated_at: row.get(7)?,
                })
            })
            .map_err(db)?;
        rows.collect::<Result<Vec<_>, _>>().map_err(db)?
    };

    fs::create_dir_all(out_root)?;
    for LegacyBrain {
        id: brain_id,
        slug,
        name,
        kind,
        description,
        status,
        created_at,
        updated_at,
    } in brains
    {
        if only_brain.is_some_and(|wanted| wanted != slug && wanted != brain_id) {
            continue;
        }
        let dir = out_root.join(&slug);
        if dir.join("brain.toml").exists() {
            return Err(BrainError::Conflict(format!(
                "ya existe un cerebro exportado en {}",
                dir.display()
            )));
        }
        let repo = init_brain_dir(&dir, &name, &slug, &kind, &description, git)?;
        let mut repo = repo;
        repo.meta.status = status;
        repo.meta.created = created_at;
        repo.meta.updated = updated_at;
        repo.write_meta()?;
        repo.log_append_at(
            &now_iso(),
            "migrate",
            &format!("exportado desde SQLite v1.6.0 — cerebro {slug}"),
        )?;
        report.brains += 1;
        export_brain(&conn, &db_dir, &mut repo, &brain_id, git, &mut report)?;
        if git {
            run_git(&dir, &["add", "-A"]);
            run_git(
                &dir,
                &[
                    "-c",
                    "user.name=Brain",
                    "-c",
                    "user.email=brain@local",
                    "commit",
                    "-q",
                    "-m",
                    &format!("migrate: exporta {slug} desde SQLite"),
                ],
            );
        }
    }
    Ok(report)
}

fn export_brain(
    conn: &Connection,
    db_dir: &Path,
    repo: &mut BrainRepo,
    brain_id: &str,
    _git: bool,
    report: &mut ExportReport,
) -> Result<(), BrainError> {
    let items: Vec<LegacyItem> = {
        let mut stmt = conn
            .prepare(
                "SELECT id, type, slug, title, summary, content, status, priority, scope,
                        author, source, metadata, card_type, created_at, updated_at, deleted_at
                 FROM knowledge_items WHERE brain_id = ?1 ORDER BY created_at, id",
            )
            .map_err(db)?;
        let rows = stmt
            .query_map(params![brain_id], |row| {
                Ok(LegacyItem {
                    id: row.get(0)?,
                    old_type: row.get(1)?,
                    slug: row.get(2)?,
                    title: row.get(3)?,
                    summary: row.get(4)?,
                    content: row.get(5)?,
                    status: row.get(6)?,
                    priority: row.get(7)?,
                    scope: row.get(8)?,
                    author: row.get(9)?,
                    source: row.get(10)?,
                    metadata: row.get(11)?,
                    card_type: row.get(12)?,
                    created_at: row.get(13)?,
                    updated_at: row.get(14)?,
                    deleted_at: row.get(15)?,
                })
            })
            .map_err(db)?;
        rows.collect::<Result<Vec<_>, _>>().map_err(db)?
    };

    let mut used: HashSet<String> = HashSet::new();
    let mut id_map: HashMap<String, String> = HashMap::new();
    for item in &items {
        if item.deleted_at.is_some() {
            report.skipped_deleted += 1;
            continue;
        }
        let base = if validate_slug(&item.slug).is_ok() {
            item.slug.clone()
        } else {
            slugify(&item.title).unwrap_or_else(|_| "page".into())
        };
        let id = unique_id(&base, &mut used);
        id_map.insert(item.id.clone(), id);
    }

    let mut relations: HashMap<String, Vec<Relation>> = HashMap::new();
    {
        let mut stmt = conn
            .prepare(
                "SELECT source_id, target_id, relation_type FROM knowledge_relations
                 WHERE brain_id = ?1 ORDER BY created_at",
            )
            .map_err(db)?;
        let rows = stmt
            .query_map(params![brain_id], |row| {
                Ok((
                    row.get::<_, String>(0)?,
                    row.get::<_, String>(1)?,
                    row.get::<_, String>(2)?,
                ))
            })
            .map_err(db)?;
        for row in rows {
            let (source, target, kind) = row.map_err(db)?;
            if let (Some(source), Some(target)) = (id_map.get(&source), id_map.get(&target))
                && source != target
            {
                relations
                    .entry(source.clone())
                    .or_default()
                    .push(Relation::new(kind, target.clone()));
                report.relations += 1;
            }
        }
    }

    let mut tags_stmt = conn
        .prepare(
            "SELECT t.name FROM item_tags it JOIN tags t ON t.id = it.tag_id
             WHERE it.item_id = ?1 ORDER BY t.name",
        )
        .map_err(db)?;
    let mut sources_stmt = conn
        .prepare(
            "SELECT kind, path, symbol, commit_hash, url FROM knowledge_sources
             WHERE item_id = ?1 ORDER BY created_at",
        )
        .map_err(db)?;
    let mut decision_stmt = conn
        .prepare(
            "SELECT rationale, alternatives, consequences, superseded_by
             FROM decision_details WHERE item_id = ?1",
        )
        .map_err(db)?;
    let mut correction_stmt = conn
        .prepare("SELECT context, solution, prevents FROM correction_details WHERE item_id = ?1")
        .map_err(db)?;
    let mut discovery_stmt = conn
        .prepare("SELECT evidence, confidence FROM discovery_details WHERE item_id = ?1")
        .map_err(db)?;

    for item in &items {
        let Some(new_id) = id_map.get(&item.id) else {
            continue;
        };
        let kind = map_kind(&item.old_type);
        let body = if item.content.trim().is_empty() {
            item.summary.clone()
        } else {
            item.content.clone()
        };
        let mut page = Page::new(kind, &item.title, &body, Vec::new());
        page.id = new_id.clone();
        page.summary = item.summary.clone();
        page.status = map_status(&item.status).to_string();
        page.created = item.created_at.clone();
        page.updated = item.updated_at.clone();
        page.related = relations.remove(new_id).unwrap_or_default();

        let tags: Vec<String> = tags_stmt
            .query_map(params![item.id], |row| row.get::<_, String>(0))
            .map_err(db)?
            .collect::<Result<Vec<_>, _>>()
            .map_err(db)?;
        page.tags = tags;

        let sources: Vec<String> = sources_stmt
            .query_map(params![item.id], |row| {
                Ok((
                    row.get::<_, String>(0)?,
                    row.get::<_, Option<String>>(1)?,
                    row.get::<_, Option<String>>(2)?,
                    row.get::<_, Option<String>>(3)?,
                    row.get::<_, Option<String>>(4)?,
                ))
            })
            .map_err(db)?
            .filter_map(|row| row.ok())
            .map(
                |(kind, path, symbol, commit_hash, url)| match kind.as_str() {
                    "file" => {
                        let path = path.unwrap_or_default();
                        match symbol {
                            Some(symbol) => format!("file:{path}#{symbol}"),
                            None => format!("file:{path}"),
                        }
                    }
                    "symbol" => format!("symbol:{}", symbol.unwrap_or_default()),
                    "commit" => format!("commit:{}", commit_hash.unwrap_or_default()),
                    "url" => url.unwrap_or_default(),
                    other => format!("{other}:{}", path.unwrap_or_default()),
                },
            )
            .filter(|source| !source.is_empty())
            .collect();
        page.sources = sources;

        page.extra
            .insert("legacy_id".into(), Value::String(item.id.clone()));
        if item.old_type != kind {
            page.extra
                .insert("legacy_type".into(), Value::String(item.old_type.clone()));
        }
        if let Some(card_type) = &item.card_type {
            page.extra
                .insert("card_type".into(), Value::String(card_type.clone()));
        }
        if page.status != item.status {
            page.extra
                .insert("legacy_status".into(), Value::String(item.status.clone()));
        }
        if item.priority != "normal" {
            page.extra
                .insert("priority".into(), Value::String(item.priority.clone()));
        }
        if item.scope != "brain" {
            page.extra
                .insert("scope".into(), Value::String(item.scope.clone()));
        }
        if let Some(author) = &item.author
            && !author.trim().is_empty()
        {
            page.extra
                .insert("author".into(), Value::String(author.clone()));
        }
        if item.source != "manual" {
            page.extra
                .insert("source".into(), Value::String(item.source.clone()));
        }
        if item.metadata.trim() != "{}" && !item.metadata.trim().is_empty() {
            page.extra.insert(
                "legacy_metadata".into(),
                Value::String(item.metadata.clone()),
            );
        }

        match item.old_type.as_str() {
            "decision" => {
                if let Some((rationale, alternatives, consequences, superseded_by)) = decision_stmt
                    .query_row(params![item.id], |row| {
                        Ok((
                            row.get::<_, String>(0)?,
                            row.get::<_, String>(1)?,
                            row.get::<_, String>(2)?,
                            row.get::<_, Option<String>>(3)?,
                        ))
                    })
                    .optional()
                    .map_err(db)?
                {
                    if !rationale.is_empty() {
                        page.extra
                            .insert("rationale".into(), Value::String(rationale));
                    }
                    let alternatives = json_strings(&alternatives);
                    if !alternatives.is_empty() {
                        page.extra.insert(
                            "alternatives".into(),
                            Value::Sequence(alternatives.into_iter().map(Value::String).collect()),
                        );
                    }
                    if !consequences.is_empty() {
                        page.extra
                            .insert("consequences".into(), Value::String(consequences));
                    }
                    if let Some(target) = superseded_by
                        && let Some(target) = id_map.get(&target)
                    {
                        page.extra
                            .insert("superseded_by".into(), Value::String(target.clone()));
                    }
                }
            }
            "correction" => {
                if let Some((context, solution, prevents)) = correction_stmt
                    .query_row(params![item.id], |row| {
                        Ok((
                            row.get::<_, String>(0)?,
                            row.get::<_, String>(1)?,
                            row.get::<_, String>(2)?,
                        ))
                    })
                    .optional()
                    .map_err(db)?
                {
                    for (key, value) in [
                        ("context", context),
                        ("solution", solution),
                        ("prevents", prevents),
                    ] {
                        if !value.is_empty() {
                            page.extra.insert(key.into(), Value::String(value));
                        }
                    }
                }
            }
            "discovery" => {
                if let Some((evidence, confidence)) = discovery_stmt
                    .query_row(params![item.id], |row| {
                        Ok((row.get::<_, String>(0)?, row.get::<_, f64>(1)?))
                    })
                    .optional()
                    .map_err(db)?
                {
                    if !evidence.is_empty() {
                        page.extra
                            .insert("evidence".into(), Value::String(evidence));
                    }
                    page.extra.insert(
                        "confidence".into(),
                        Value::Number(serde_yaml_ng::Number::from(confidence)),
                    );
                }
            }
            _ => {}
        }

        repo.create_page(page, "ingest", &format!("exporta {kind} — {}", item.title))?;
        report.pages += 1;
    }

    export_sessions(conn, repo, brain_id, &mut used, report)?;
    export_attachments(conn, db_dir, repo, brain_id, report)?;
    Ok(())
}

fn export_sessions(
    conn: &Connection,
    repo: &mut BrainRepo,
    brain_id: &str,
    used: &mut HashSet<String>,
    report: &mut ExportReport,
) -> Result<(), BrainError> {
    let sessions: Vec<LegacySession> = {
        let mut stmt = conn
            .prepare(
                "SELECT id, goal, agent, client, status, summary, started_at, closed_at
                 FROM sessions WHERE brain_id = ?1 ORDER BY started_at",
            )
            .map_err(db)?;
        let rows = stmt
            .query_map(params![brain_id], |row| {
                Ok(LegacySession {
                    id: row.get(0)?,
                    goal: row.get(1)?,
                    agent: row.get(2)?,
                    client: row.get(3)?,
                    status: row.get(4)?,
                    summary: row.get(5)?,
                    started_at: row.get(6)?,
                    closed_at: row.get(7)?,
                })
            })
            .map_err(db)?;
        rows.collect::<Result<Vec<_>, _>>().map_err(db)?
    };
    for LegacySession {
        id,
        goal,
        agent,
        client,
        status,
        summary,
        started_at,
        closed_at,
    } in sessions
    {
        let mut body = format!("## Objetivo\n\n{}\n", goal.trim());
        let latest = {
            let mut stmt = conn
                .prepare(
                    "SELECT done, discovered, decided, pending, notes FROM session_summaries
                     WHERE session_id = ?1 ORDER BY created_at DESC LIMIT 1",
                )
                .map_err(db)?;
            stmt.query_row(params![id], |row| {
                Ok((
                    row.get::<_, String>(0)?,
                    row.get::<_, String>(1)?,
                    row.get::<_, String>(2)?,
                    row.get::<_, String>(3)?,
                    row.get::<_, String>(4)?,
                ))
            })
            .optional()
            .map_err(db)?
        };
        if let Some((done, discovered, decided, pending, notes)) = latest {
            body.push_str("\n## Resumen\n\n");
            for (label, raw) in [
                ("Hecho", done),
                ("Descubierto", discovered),
                ("Decidido", decided),
                ("Pendiente", pending),
            ] {
                let entries = json_strings(&raw);
                if !entries.is_empty() {
                    body.push_str(&format!("### {label}\n\n"));
                    for entry in entries {
                        body.push_str(&format!("- {entry}\n"));
                    }
                    body.push('\n');
                }
            }
            if !notes.trim().is_empty() {
                body.push_str("### Notas\n\n");
                body.push_str(notes.trim());
                body.push('\n');
            }
        } else if let Some(summary) = &summary
            && !summary.trim().is_empty()
        {
            body.push_str("\n## Resumen\n\n");
            body.push_str(summary.trim());
            body.push('\n');
        }

        let date: String = started_at.chars().take(10).collect();
        let goal_slug = slugify(&goal).unwrap_or_else(|_| "sesion".into());
        let short: String = id
            .chars()
            .filter(|ch| ch.is_ascii_alphanumeric())
            .take(6)
            .collect::<String>()
            .to_ascii_lowercase();
        let base: String = format!("{date}-{goal_slug}").chars().take(48).collect();
        let base = base.trim_end_matches('-').to_string();
        let base = if short.is_empty() {
            base
        } else {
            format!("{base}-{short}")
        };
        let page_id = unique_id(&base, used);
        let title = if goal.trim().is_empty() {
            "Sesión".to_string()
        } else {
            format!("Sesión: {}", first_line(&goal))
        };
        let mut page = Page::new("session", &title, &body, Vec::new());
        page.id = page_id;
        page.summary = first_line(&goal);
        page.status = if status == "closed" {
            "archived"
        } else {
            "active"
        }
        .into();
        page.created = started_at.clone();
        page.updated = closed_at.clone().unwrap_or(started_at);
        page.extra.insert("legacy_id".into(), Value::String(id));
        if let Some(agent) = agent {
            page.extra.insert("agent".into(), Value::String(agent));
        }
        if let Some(client) = client {
            page.extra.insert("client".into(), Value::String(client));
        }
        repo.create_page(
            page,
            "session",
            &format!("exporta sesión — {}", first_line(&goal)),
        )?;
        report.sessions += 1;
    }
    Ok(())
}

fn export_attachments(
    conn: &Connection,
    db_dir: &Path,
    repo: &mut BrainRepo,
    brain_id: &str,
    report: &mut ExportReport,
) -> Result<(), BrainError> {
    let rows: Vec<(String, String)> = {
        let mut stmt = conn
            .prepare("SELECT file_name, storage_path FROM attachments WHERE brain_id = ?1")
            .map_err(db)?;
        let rows = stmt
            .query_map(params![brain_id], |row| Ok((row.get(0)?, row.get(1)?)))
            .map_err(db)?;
        rows.collect::<Result<Vec<_>, _>>().map_err(db)?
    };
    if rows.is_empty() {
        return Ok(());
    }
    fs::create_dir_all(repo.attachments_dir())?;
    for (file_name, storage_path) in rows {
        let Some(name) = Path::new(&file_name)
            .file_name()
            .map(|name| name.to_string_lossy().to_string())
        else {
            continue;
        };
        let storage = Path::new(&storage_path);
        let candidates = if storage.is_absolute() {
            vec![storage.to_path_buf()]
        } else {
            vec![
                db_dir.join("attachments").join(storage),
                db_dir.join(storage),
            ]
        };
        if let Some(source) = candidates.into_iter().find(|candidate| candidate.is_file()) {
            fs::copy(&source, repo.attachments_dir().join(&name))?;
            report.attachments += 1;
        }
    }
    Ok(())
}

fn map_kind(old: &str) -> &'static str {
    match old {
        "memory" => "memory",
        "decision" => "decision",
        "discovery" => "discovery",
        "correction" => "correction",
        "wiki" => "wiki",
        "incidencia" => "incidencia",
        _ => "wiki",
    }
}

fn map_status(old: &str) -> &'static str {
    match old {
        "archived" | "deprecated" => "archived",
        "superseded" => "superseded",
        _ => "active",
    }
}

fn unique_id(base: &str, used: &mut HashSet<String>) -> String {
    let base: String = base.chars().take(64).collect();
    let base = base.trim_matches('-').to_string();
    let base = if base.is_empty() {
        "page".to_string()
    } else {
        base
    };
    if used.insert(base.clone()) {
        return base;
    }
    for n in 2..100_000 {
        let suffix = format!("-{n}");
        let prefix: String = base.chars().take(64 - suffix.len()).collect();
        let candidate = format!("{}{suffix}", prefix.trim_end_matches('-'));
        if used.insert(candidate.clone()) {
            return candidate;
        }
    }
    base
}

fn json_strings(raw: &str) -> Vec<String> {
    serde_json::from_str::<Vec<String>>(raw).unwrap_or_default()
}
