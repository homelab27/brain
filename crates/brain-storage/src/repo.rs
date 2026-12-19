//! Repositorio markdown por cerebro: páginas, índice, log, búsqueda y lint.

use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::{Path, PathBuf};
use std::time::SystemTime;

use brain_core::{BrainError, slugify, validate_slug};
use rusqlite::{Connection, params};
use serde::{Deserialize, Serialize};

use crate::page::{PAGE_STATUSES, PAGE_TYPES, Page, first_line, now_iso, parse_page, render_page};

fn db_err(error: rusqlite::Error) -> BrainError {
    BrainError::Storage(error.to_string())
}

const AGENTS_TEMPLATE: &str = include_str!("../templates/AGENTS.md");

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct BrainMeta {
    pub name: String,
    pub slug: String,
    #[serde(default = "default_kind")]
    pub kind: String,
    #[serde(default)]
    pub description: String,
    #[serde(default = "default_status")]
    pub status: String,
    #[serde(default)]
    pub created: String,
    #[serde(default)]
    pub updated: String,
}

fn default_kind() -> String {
    "project".into()
}

fn default_status() -> String {
    "active".into()
}

#[derive(Debug, Clone, Default)]
pub struct PageFilter {
    pub kind: Option<String>,
    pub status: Option<String>,
    pub tags: Vec<String>,
}

#[derive(Debug, Clone, Default)]
pub struct SearchOptions {
    pub kind: Option<String>,
    pub status: Option<String>,
    pub tags: Vec<String>,
    pub limit: usize,
}

#[derive(Debug, Clone, Serialize)]
pub struct SearchHit {
    pub id: String,
    pub slug: String,
    pub kind: String,
    pub title: String,
    pub summary: String,
    pub status: String,
    pub tags: Vec<String>,
    pub snippet: String,
    pub score: f64,
}

#[derive(Debug, Clone, Serialize)]
pub struct LintFinding {
    pub severity: String,
    pub path: String,
    pub message: String,
}

#[derive(Debug, Clone, Serialize)]
pub struct PageSummary {
    pub id: String,
    pub slug: String,
    pub kind: String,
    pub title: String,
    pub summary: String,
    pub status: String,
}

impl From<&Page> for PageSummary {
    fn from(page: &Page) -> Self {
        Self {
            id: page.id.clone(),
            slug: page.id.clone(),
            kind: page.kind.clone(),
            title: page.title.clone(),
            summary: page.summary.clone(),
            status: page.status.clone(),
        }
    }
}

/// Inicializa un cerebro en un directorio concreto.
pub fn init_brain_dir(
    dir: &Path,
    name: &str,
    slug: &str,
    kind: &str,
    description: &str,
    git: bool,
) -> Result<BrainRepo, BrainError> {
    fs::create_dir_all(dir)?;
    create_skeleton(dir, name, slug, kind, description, git)?;
    BrainRepo::open(dir)
}

/// Conjunto de cerebros bajo `<home>/brains`.
#[derive(Debug, Clone)]
pub struct BrainStore {
    pub root: PathBuf,
}

impl BrainStore {
    pub fn new(root: PathBuf) -> Self {
        Self { root }
    }

    pub fn list(&self, include_archived: bool) -> Result<Vec<BrainMeta>, BrainError> {
        if !self.root.exists() {
            return Ok(Vec::new());
        }
        let mut metas = Vec::new();
        for entry in fs::read_dir(&self.root)? {
            let entry = entry?;
            let dir = entry.path();
            let meta_path = dir.join("brain.toml");
            if !meta_path.is_file() {
                continue;
            }
            match read_meta(&meta_path) {
                Ok(meta) if include_archived || meta.status == "active" => metas.push(meta),
                Ok(_) => {}
                Err(error) => {
                    eprintln!("brain: ignorando {}: {error}", dir.display());
                }
            }
        }
        metas.sort_by(|a, b| a.slug.cmp(&b.slug));
        Ok(metas)
    }

    pub fn open(&self, brain: &str) -> Result<BrainRepo, BrainError> {
        let slug = if self.root.join(brain).join("brain.toml").is_file() {
            brain.to_string()
        } else {
            // Acepta el nombre visible además del slug.
            self.list(true)
                .ok()
                .and_then(|metas| {
                    metas
                        .into_iter()
                        .find(|meta| meta.name.eq_ignore_ascii_case(brain))
                        .map(|meta| meta.slug)
                })
                .ok_or_else(|| BrainError::NotFound(format!("brain '{brain}'")))?
        };
        BrainRepo::open(self.root.join(slug))
    }

    pub fn create(
        &self,
        name: &str,
        slug: Option<&str>,
        kind: &str,
        description: &str,
        path: Option<&Path>,
        git: bool,
    ) -> Result<BrainRepo, BrainError> {
        let slug = match slug {
            Some(slug) => {
                validate_slug(slug)?;
                slug.to_string()
            }
            None => slugify(name)?,
        };
        fs::create_dir_all(&self.root)?;
        let dir = match path {
            Some(path) => {
                let path = path.to_path_buf();
                fs::create_dir_all(&path)?;
                path.canonicalize()?
            }
            None => self.root.join(&slug),
        };
        if dir.join("brain.toml").exists() {
            return Err(BrainError::Conflict(format!(
                "ya existe un brain en {}",
                dir.display()
            )));
        }
        let link = self.root.join(&slug);
        if dir != link && !link.exists() {
            #[cfg(unix)]
            std::os::unix::fs::symlink(&dir, &link)?;
        }
        create_skeleton(&dir, name, &slug, kind, description, git)?;
        BrainRepo::open(dir)
    }
}

/// Un cerebro: directorio con `brain.toml`, `AGENTS.md` y `wiki/`.
#[derive(Debug, Clone)]
pub struct BrainRepo {
    pub root: PathBuf,
    pub meta: BrainMeta,
}

impl BrainRepo {
    pub fn open(root: impl Into<PathBuf>) -> Result<Self, BrainError> {
        let root = root.into();
        let meta = read_meta(&root.join("brain.toml"))?;
        Ok(Self { root, meta })
    }

    pub fn wiki_dir(&self) -> PathBuf {
        self.root.join("wiki")
    }

    pub fn index_path(&self) -> PathBuf {
        self.wiki_dir().join("index.md")
    }

    pub fn log_path(&self) -> PathBuf {
        self.wiki_dir().join("log.md")
    }

    pub fn pages_dir(&self) -> PathBuf {
        self.wiki_dir().join("pages")
    }

    pub fn sessions_dir(&self) -> PathBuf {
        self.wiki_dir().join("sessions")
    }

    pub fn attachments_dir(&self) -> PathBuf {
        self.wiki_dir().join("attachments")
    }

    pub fn set_name(&mut self, name: &str) -> Result<(), BrainError> {
        self.meta.name = name.trim().to_string();
        self.meta.updated = now_iso();
        self.write_meta()
    }

    pub fn set_status(&mut self, status: &str) -> Result<(), BrainError> {
        if !matches!(status, "active" | "archived") {
            return Err(BrainError::Invalid(format!(
                "estado de brain inválido: {status}"
            )));
        }
        self.meta.status = status.to_string();
        self.meta.updated = now_iso();
        self.write_meta()
    }

    pub(crate) fn write_meta(&self) -> Result<(), BrainError> {
        fs::write(
            self.root.join("brain.toml"),
            toml::to_string_pretty(&self.meta)
                .map_err(|error| BrainError::Storage(error.to_string()))?,
        )?;
        Ok(())
    }

    fn page_dir(&self, kind: &str) -> PathBuf {
        if kind == "session" {
            self.sessions_dir()
        } else {
            self.pages_dir()
        }
    }

    fn page_file(&self, kind: &str, id: &str) -> PathBuf {
        self.page_dir(kind).join(format!("{id}.md"))
    }

    pub fn page_exists(&self, id: &str) -> bool {
        if validate_slug(id).is_err() {
            return false;
        }
        self.pages_dir().join(format!("{id}.md")).is_file()
            || self.sessions_dir().join(format!("{id}.md")).is_file()
    }

    fn unique_id(&self, base: &str) -> String {
        let base = if validate_slug(base).is_ok() {
            base.to_string()
        } else {
            slugify(base).unwrap_or_else(|_| "page".into())
        };
        if !self.page_exists(&base) {
            return base;
        }
        for n in 2..10_000 {
            let suffix = format!("-{n}");
            let max_base = 64usize.saturating_sub(suffix.len());
            let prefix: String = base.chars().take(max_base).collect();
            let prefix = prefix.trim_end_matches('-');
            let candidate = format!("{prefix}{suffix}");
            if !self.page_exists(&candidate) {
                return candidate;
            }
        }
        base
    }

    /// Crea una página, actualiza `index.md` y añade una entrada a `log.md`.
    pub fn create_page(
        &mut self,
        mut page: Page,
        log_kind: &str,
        log_summary: &str,
    ) -> Result<Page, BrainError> {
        if !PAGE_TYPES.contains(&page.kind.as_str()) {
            return Err(BrainError::Invalid(format!(
                "tipo de página inválido: '{}'; usa uno de {}",
                page.kind,
                PAGE_TYPES.join(", ")
            )));
        }
        let now = now_iso();
        if page.created.is_empty() {
            page.created = now.clone();
        }
        if page.updated.is_empty() {
            page.updated = now;
        }
        if page.id.is_empty() {
            let base = slugify(&page.title).unwrap_or_else(|_| "page".into());
            page.id = self.unique_id(&base);
        } else {
            validate_slug(&page.id)?;
            if self.page_exists(&page.id) {
                return Err(BrainError::Conflict(format!(
                    "ya existe la página '{}'",
                    page.id
                )));
            }
        }
        let dir = self.page_dir(&page.kind);
        fs::create_dir_all(&dir)?;
        let path = self.page_file(&page.kind, &page.id);
        fs::write(&path, render_page(&page)?)?;
        self.update_index(&page)?;
        self.log_append(log_kind, log_summary)?;
        Ok(page)
    }

    /// Edita una página existente y registra el cambio en índice y log.
    pub fn update_page<F>(
        &mut self,
        id: &str,
        log_summary: &str,
        edit: F,
    ) -> Result<Page, BrainError>
    where
        F: FnOnce(&mut Page) -> Result<(), BrainError>,
    {
        let mut page = self.get_page(id)?;
        let original_kind = page.kind.clone();
        edit(&mut page)?;
        page.kind = original_kind.clone();
        page.id = id.to_string();
        page.updated = now_iso();
        if !PAGE_STATUSES.contains(&page.status.as_str()) {
            page.status = "active".into();
        }
        let path = self.page_file(&original_kind, id);
        fs::write(&path, render_page(&page)?)?;
        self.update_index(&page)?;
        self.log_append("ingest", log_summary)?;
        Ok(page)
    }

    pub fn get_page(&self, id: &str) -> Result<Page, BrainError> {
        if validate_slug(id).is_err() {
            return Err(BrainError::Invalid(format!(
                "id de página inválido: '{id}'"
            )));
        }
        for dir in [self.pages_dir(), self.sessions_dir()] {
            let path = dir.join(format!("{id}.md"));
            if path.is_file() {
                let text = fs::read_to_string(&path)?;
                let mut page = parse_page(&text)
                    .map_err(|error| BrainError::Invalid(format!("{}: {error}", path.display())))?;
                page.id = id.to_string();
                return Ok(page);
            }
        }
        Err(BrainError::NotFound(format!("página '{id}'")))
    }

    /// Todas las páginas válidas, con errores de parseo separados.
    fn scan_pages(&self) -> (Vec<Page>, Vec<(PathBuf, String)>) {
        let mut valid = Vec::new();
        let mut invalid = Vec::new();
        for dir in [self.pages_dir(), self.sessions_dir()] {
            let Ok(entries) = fs::read_dir(&dir) else {
                continue;
            };
            let mut files: Vec<PathBuf> = entries
                .filter_map(|entry| entry.ok().map(|entry| entry.path()))
                .filter(|path| path.extension().is_some_and(|ext| ext == "md"))
                .collect();
            files.sort();
            for path in files {
                let stem = path
                    .file_stem()
                    .map(|stem| stem.to_string_lossy().to_string())
                    .unwrap_or_default();
                match fs::read_to_string(&path)
                    .map_err(BrainError::from)
                    .and_then(|text| parse_page(&text))
                {
                    Ok(mut page) => {
                        page.id = stem;
                        valid.push(page);
                    }
                    Err(error) => invalid.push((path, error.to_string())),
                }
            }
        }
        valid.sort_by(|a, b| a.kind.cmp(&b.kind).then_with(|| a.title.cmp(&b.title)));
        (valid, invalid)
    }

    pub fn list_pages(&self, filter: &PageFilter) -> Result<Vec<Page>, BrainError> {
        let (pages, _) = self.scan_pages();
        Ok(pages
            .into_iter()
            .filter(|page| matches_filter(page, filter))
            .collect())
    }

    pub fn list_summaries(&self, kind: Option<&str>) -> Result<Vec<PageSummary>, BrainError> {
        let filter = PageFilter {
            kind: kind.map(str::to_string),
            ..PageFilter::default()
        };
        Ok(self
            .list_pages(&filter)?
            .iter()
            .map(PageSummary::from)
            .collect())
    }

    fn update_index(&self, page: &Page) -> Result<(), BrainError> {
        let path = self.index_path();
        fs::create_dir_all(self.wiki_dir())?;
        let existing = fs::read_to_string(&path).unwrap_or_default();
        let rel = if page.kind == "session" {
            format!("sessions/{}.md", page.id)
        } else {
            format!("pages/{}.md", page.id)
        };
        let line = format!(
            "- [{}]({}) — {}",
            one_line(&page.title),
            rel,
            one_line(&page.summary)
        );
        let mut lines: Vec<String> = existing.lines().map(str::to_string).collect();
        if lines.is_empty() {
            lines.push("# Índice".into());
        }
        let needle = format!("]({rel})");
        if let Some(position) = lines
            .iter()
            .position(|candidate| candidate.contains(&needle))
        {
            lines[position] = line;
        } else {
            let heading = format!("## {}", page.kind);
            if let Some(heading_pos) = lines
                .iter()
                .position(|candidate| candidate.trim() == heading)
            {
                let mut end = heading_pos + 1;
                let mut index = heading_pos + 1;
                while index < lines.len() && !lines[index].starts_with("## ") {
                    if !lines[index].trim().is_empty() {
                        end = index + 1;
                    }
                    index += 1;
                }
                lines.insert(end, line);
            } else {
                if lines.last().is_some_and(|last| !last.trim().is_empty()) {
                    lines.push(String::new());
                }
                lines.push(heading);
                lines.push(line);
            }
        }
        fs::write(path, format!("{}\n", lines.join("\n")))?;
        Ok(())
    }

    pub fn log_append(&self, kind: &str, summary: &str) -> Result<(), BrainError> {
        self.log_append_at(&now_iso(), kind, summary)
    }

    pub fn log_append_at(&self, at: &str, kind: &str, summary: &str) -> Result<(), BrainError> {
        let path = self.log_path();
        fs::create_dir_all(self.wiki_dir())?;
        if !path.is_file() {
            fs::write(&path, "# Log\n")?;
        }
        let entry = format!("\n## [{at}] {kind} — {}\n", one_line(summary));
        let mut file = fs::OpenOptions::new().append(true).open(&path)?;
        use std::io::Write;
        file.write_all(entry.as_bytes())?;
        Ok(())
    }

    /// Contexto acotado: índice + log reciente + última sesión.
    pub fn context(&self, budget_tokens: usize) -> Result<String, BrainError> {
        let max_chars = budget_tokens.max(200).saturating_mul(4);
        let header = format!("# Brain: {} ({})\n\n", self.meta.name, self.meta.slug);
        let index = fs::read_to_string(self.index_path()).unwrap_or_default();
        let log = fs::read_to_string(self.log_path()).unwrap_or_default();
        let tail = self.context_tail(&log);
        let header_chars = header.chars().count();
        let tail_chars = tail.chars().count();
        let index_budget = max_chars.saturating_sub(header_chars + tail_chars + 64);

        let mut out = header;
        out.push_str("## Índice\n\n");
        let index_trimmed = truncate_chars(index.trim(), index_budget);
        out.push_str(&index_trimmed);
        if index_trimmed.chars().count() < index.trim().chars().count() {
            out.push_str("\n… (índice truncado)");
        }
        out.push('\n');
        out.push_str(&tail);
        let out = truncate_chars(out.trim_end(), max_chars);
        Ok(out)
    }

    fn context_tail(&self, log: &str) -> String {
        let mut out = String::from("\n## Log reciente\n\n");
        let entries: Vec<&str> = log
            .lines()
            .filter(|line| line.starts_with("## ["))
            .collect();
        let start = entries.len().saturating_sub(6);
        for entry in &entries[start..] {
            out.push_str(entry);
            out.push('\n');
        }
        let (pages, _) = self.scan_pages();
        if let Some(latest) = pages
            .iter()
            .filter(|page| page.kind == "session")
            .max_by(|a, b| a.updated.cmp(&b.updated))
        {
            out.push_str(&format!(
                "\n## Última sesión: {}\n\n",
                one_line(&latest.title)
            ));
            if !latest.summary.is_empty() {
                out.push_str(&one_line(&latest.summary));
                out.push('\n');
            }
            let body = truncate_chars(latest.body.trim(), 600);
            if !body.is_empty() && body != latest.summary {
                out.push_str(&body);
                out.push('\n');
            }
        }
        out
    }

    pub fn lint(&self) -> Result<Vec<LintFinding>, BrainError> {
        let mut findings = Vec::new();
        let (pages, invalid) = self.scan_pages();
        for (path, error) in invalid {
            findings.push(LintFinding {
                severity: "error".into(),
                path: path.display().to_string(),
                message: error,
            });
        }

        let index_text = fs::read_to_string(self.index_path()).unwrap_or_default();
        let referenced = extract_index_targets(&index_text);
        let mut ids: BTreeMap<String, PathBuf> = BTreeMap::new();
        for page in &pages {
            let rel = if page.kind == "session" {
                format!("sessions/{}.md", page.id)
            } else {
                format!("pages/{}.md", page.id)
            };
            let path = self.wiki_dir().join(&rel);
            if let Some(previous) = ids.insert(page.id.clone(), path.clone()) {
                findings.push(LintFinding {
                    severity: "error".into(),
                    path: path.display().to_string(),
                    message: format!(
                        "id duplicado '{}' (también en {})",
                        page.id,
                        previous.display()
                    ),
                });
            }
            if !PAGE_TYPES.contains(&page.kind.as_str()) {
                findings.push(LintFinding {
                    severity: "warning".into(),
                    path: path.display().to_string(),
                    message: format!("tipo desconocido '{}'", page.kind),
                });
            }
            if !PAGE_STATUSES.contains(&page.status.as_str()) {
                findings.push(LintFinding {
                    severity: "warning".into(),
                    path: path.display().to_string(),
                    message: format!("estado desconocido '{}'", page.status),
                });
            }
            if !referenced.contains(&rel) {
                findings.push(LintFinding {
                    severity: "warning".into(),
                    path: path.display().to_string(),
                    message: "huérfana: sin entrada en index.md".into(),
                });
            }
            for relation in &page.related {
                if !self.page_exists(&relation.target) {
                    findings.push(LintFinding {
                        severity: "error".into(),
                        path: path.display().to_string(),
                        message: format!("relación rota: '{}' no existe", relation.target),
                    });
                }
            }
            for target in extract_wiki_links(&page.body) {
                if !self.page_exists(&target) {
                    findings.push(LintFinding {
                        severity: "error".into(),
                        path: path.display().to_string(),
                        message: format!("enlace roto: [[{target}]] no existe"),
                    });
                }
            }
        }
        for target in &referenced {
            if !self.wiki_dir().join(target).is_file() {
                findings.push(LintFinding {
                    severity: "error".into(),
                    path: self.index_path().display().to_string(),
                    message: format!("entrada de índice rota: {target}"),
                });
            }
        }
        let log_text = fs::read_to_string(self.log_path()).unwrap_or_default();
        for (number, line) in log_text.lines().enumerate() {
            if line.starts_with("## ") && !(line.starts_with("## [") && line.contains("] ")) {
                findings.push(LintFinding {
                    severity: "warning".into(),
                    path: self.log_path().display().to_string(),
                    message: format!(
                        "línea {}: entrada de log sin formato '## [ISO] tipo — resumen'",
                        number + 1
                    ),
                });
            }
        }
        Ok(findings)
    }

    fn index_db_path(&self) -> PathBuf {
        self.root.join(".brain").join("index.sqlite")
    }

    fn ensure_index(&self) -> Result<(), BrainError> {
        let db_path = self.index_db_path();
        let existed = db_path.exists();
        let (pages, _) = self.scan_pages();
        let conn = Connection::open(&db_path).map_err(db_err)?;
        conn.execute_batch(
            "CREATE TABLE IF NOT EXISTS meta (key TEXT PRIMARY KEY, value TEXT NOT NULL);",
        )
        .map_err(db_err)?;
        let indexed_count: usize = conn
            .query_row("SELECT value FROM meta WHERE key = 'pages'", [], |row| {
                row.get::<_, String>(0)
            })
            .ok()
            .and_then(|value| value.parse().ok())
            .unwrap_or(usize::MAX);
        let stale = if !existed {
            true
        } else {
            indexed_count != pages.len() || index_is_older(&db_path, self)
        };
        if !stale {
            return Ok(());
        }
        let tx = conn.unchecked_transaction().map_err(db_err)?;
        tx.execute_batch(
            "DROP TABLE IF EXISTS pages_fts;
             DROP TABLE IF EXISTS pages;
             CREATE TABLE pages (
                id TEXT PRIMARY KEY,
                kind TEXT NOT NULL,
                title TEXT NOT NULL,
                summary TEXT NOT NULL,
                status TEXT NOT NULL,
                tags TEXT NOT NULL,
                updated TEXT NOT NULL
             );
             CREATE VIRTUAL TABLE pages_fts USING fts5(
                id UNINDEXED, title, summary, content, tokenize = 'porter unicode61'
             );
             DELETE FROM meta WHERE key = 'pages';",
        )
        .map_err(db_err)?;
        for page in &pages {
            tx.execute(
                "INSERT OR REPLACE INTO pages (id, kind, title, summary, status, tags, updated)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)",
                params![
                    page.id,
                    page.kind,
                    page.title,
                    page.summary,
                    page.status,
                    page.tags.join(","),
                    page.updated
                ],
            )
            .map_err(db_err)?;
            tx.execute(
                "INSERT INTO pages_fts (id, title, summary, content) VALUES (?1, ?2, ?3, ?4)",
                params![page.id, page.title, page.summary, indexable_text(page)],
            )
            .map_err(db_err)?;
        }
        tx.execute(
            "INSERT OR REPLACE INTO meta (key, value) VALUES ('pages', ?1)",
            params![pages.len().to_string()],
        )
        .map_err(db_err)?;
        tx.commit().map_err(db_err)?;
        Ok(())
    }

    pub fn search(
        &self,
        query: &str,
        options: &SearchOptions,
    ) -> Result<Vec<SearchHit>, BrainError> {
        let Some(pattern) = fts_pattern(query) else {
            return Ok(Vec::new());
        };
        fs::create_dir_all(self.root.join(".brain"))?;
        self.ensure_index()?;
        let conn = Connection::open(self.index_db_path()).map_err(db_err)?;
        let limit = if options.limit == 0 {
            20
        } else {
            options.limit
        };
        let fetch = (limit.saturating_mul(10)).clamp(20, 1000) as i64;
        let mut stmt = conn
            .prepare(
                "SELECT p.id, p.kind, p.title, p.summary, p.status, p.tags, p.updated,
                    bm25(pages_fts) AS score,
                    snippet(pages_fts, 3, '»', '«', '…', 12) AS snip
             FROM pages_fts JOIN pages p ON p.id = pages_fts.id
             WHERE pages_fts MATCH ?1
             ORDER BY score
             LIMIT ?2",
            )
            .map_err(db_err)?;
        let mut hits = Vec::new();
        let rows = stmt
            .query_map(params![pattern, fetch], |row| {
                let tags: String = row.get(5)?;
                Ok(SearchHit {
                    id: row.get(0)?,
                    slug: row.get(0)?,
                    kind: row.get(1)?,
                    title: row.get(2)?,
                    summary: row.get(3)?,
                    status: row.get(4)?,
                    tags: tags
                        .split(',')
                        .map(str::trim)
                        .filter(|tag| !tag.is_empty())
                        .map(str::to_string)
                        .collect(),
                    snippet: row.get("snip").unwrap_or_default(),
                    score: row.get(7)?,
                })
            })
            .map_err(db_err)?;
        for row in rows {
            let hit = row.map_err(db_err)?;
            if options
                .kind
                .as_deref()
                .is_some_and(|kind| !kind.eq_ignore_ascii_case(&hit.kind))
            {
                continue;
            }
            if options
                .status
                .as_deref()
                .is_some_and(|status| !status.eq_ignore_ascii_case(&hit.status))
            {
                continue;
            }
            if !options.tags.is_empty()
                && !options
                    .tags
                    .iter()
                    .all(|tag| hit.tags.iter().any(|item| item.eq_ignore_ascii_case(tag)))
            {
                continue;
            }
            hits.push(hit);
            if hits.len() >= limit {
                break;
            }
        }
        Ok(hits)
    }

    /// Crea una página de sesión y devuelve su id.
    pub fn start_session(&mut self, goal: &str) -> Result<Page, BrainError> {
        let title = format!("Sesión: {}", one_line(goal));
        let body = format!("# {}\n\n## Objetivo\n\n{}\n", one_line(goal), goal.trim());
        let mut page = Page::new("session", &title, &body, Vec::new());
        page.summary = one_line(goal);
        page.extra.insert(
            "goal".into(),
            serde_yaml_ng::Value::String(goal.trim().to_string()),
        );
        let page = self.create_page(
            page,
            "session",
            &format!("inicia sesión — {}", one_line(goal)),
        )?;
        Ok(page)
    }

    /// Añade un resumen a la sesión más reciente (o a la indicada) y cierra si procede.
    pub fn summarize_session(
        &mut self,
        session: Option<&str>,
        summary_markdown: &str,
        close: bool,
    ) -> Result<Page, BrainError> {
        let id = match session {
            Some(id) => id.to_string(),
            None => {
                let (pages, _) = self.scan_pages();
                pages
                    .iter()
                    .filter(|page| page.kind == "session")
                    .max_by(|a, b| a.updated.cmp(&b.updated))
                    .map(|page| page.id.clone())
                    .ok_or_else(|| BrainError::NotFound("no hay sesiones abiertas".into()))?
            }
        };
        let page = self.update_page(&id, &format!("resumen de sesión {id}"), |page| {
            page.body.push_str("\n\n## Resumen\n\n");
            page.body.push_str(summary_markdown.trim());
            page.body.push('\n');
            if page.summary.is_empty() || page.summary.starts_with("Sesión:") {
                page.summary = first_line(summary_markdown);
            }
            if close {
                page.status = "archived".into();
            }
            Ok(())
        })?;
        Ok(page)
    }
}

fn matches_filter(page: &Page, filter: &PageFilter) -> bool {
    if let Some(kind) = filter.kind.as_deref()
        && !kind.eq_ignore_ascii_case(&page.kind)
    {
        return false;
    }
    if let Some(status) = filter.status.as_deref()
        && !status.eq_ignore_ascii_case(&page.status)
    {
        return false;
    }
    if !filter.tags.is_empty()
        && !filter
            .tags
            .iter()
            .all(|tag| page.tags.iter().any(|item| item.eq_ignore_ascii_case(tag)))
    {
        return false;
    }
    true
}

fn read_meta(path: &Path) -> Result<BrainMeta, BrainError> {
    let text = fs::read_to_string(path)
        .map_err(|error| BrainError::NotFound(format!("{}: {error}", path.display())))?;
    toml::from_str(&text)
        .map_err(|error| BrainError::Invalid(format!("{}: {error}", path.display())))
}

fn create_skeleton(
    dir: &Path,
    name: &str,
    slug: &str,
    kind: &str,
    description: &str,
    git: bool,
) -> Result<(), BrainError> {
    fs::create_dir_all(dir.join("raw"))?;
    fs::create_dir_all(dir.join("wiki").join("pages"))?;
    fs::create_dir_all(dir.join("wiki").join("sessions"))?;
    fs::create_dir_all(dir.join("wiki").join("attachments"))?;
    let now = now_iso();
    let meta = BrainMeta {
        name: name.trim().to_string(),
        slug: slug.to_string(),
        kind: kind.to_string(),
        description: description.to_string(),
        status: "active".into(),
        created: now.clone(),
        updated: now,
    };
    fs::write(
        dir.join("brain.toml"),
        toml::to_string_pretty(&meta).map_err(|error| BrainError::Storage(error.to_string()))?,
    )?;
    let agents = AGENTS_TEMPLATE
        .replace("{{name}}", &meta.name)
        .replace("{{slug}}", slug);
    fs::write(dir.join("AGENTS.md"), agents)?;
    fs::write(dir.join(".gitignore"), ".brain/\n.DS_Store\n")?;
    fs::write(dir.join("raw").join(".gitkeep"), "")?;
    fs::write(dir.join("wiki").join("attachments").join(".gitkeep"), "")?;
    fs::write(dir.join("wiki").join("index.md"), "# Índice\n")?;
    fs::write(dir.join("wiki").join("log.md"), "# Log\n")?;
    if git {
        run_git(dir, &["init", "-q"]);
        run_git(dir, &["add", "-A"]);
        run_git(
            dir,
            &[
                "-c",
                "user.name=Brain",
                "-c",
                "user.email=brain@local",
                "commit",
                "-q",
                "-m",
                &format!("chore: inicia cerebro {slug}"),
            ],
        );
    }
    Ok(())
}

/// Ejecuta git en el repo; ignora fallos (git es opcional).
pub fn run_git(dir: &Path, args: &[&str]) -> bool {
    std::process::Command::new("git")
        .arg("-C")
        .arg(dir)
        .args(args)
        .output()
        .map(|output| output.status.success())
        .unwrap_or(false)
}

fn index_is_older(db_path: &Path, repo: &BrainRepo) -> bool {
    let Ok(db_modified) = fs::metadata(db_path).and_then(|meta| meta.modified()) else {
        return true;
    };
    let mut newest: Option<SystemTime> = None;
    for dir in [repo.pages_dir(), repo.sessions_dir()] {
        let Ok(entries) = fs::read_dir(&dir) else {
            continue;
        };
        for entry in entries.flatten() {
            let path = entry.path();
            if path.extension().is_some_and(|ext| ext == "md")
                && let Ok(modified) = fs::metadata(&path).and_then(|meta| meta.modified())
            {
                newest = Some(newest.map_or(modified, |current| current.max(modified)));
            }
        }
    }
    newest.is_some_and(|modified| modified > db_modified)
}

fn indexable_text(page: &Page) -> String {
    let mut text = page.body.clone();
    if !page.extra.is_empty()
        && let Ok(extra) = serde_yaml_ng::to_string(&page.extra)
    {
        text.push('\n');
        text.push_str(&extra);
    }
    text
}

fn fts_pattern(query: &str) -> Option<String> {
    let tokens: Vec<String> = query
        .split(|ch: char| !ch.is_alphanumeric())
        .filter(|token| !token.is_empty())
        .map(|token| format!("\"{}\"", token.replace('"', " ")))
        .collect();
    if tokens.is_empty() {
        None
    } else {
        Some(tokens.join(" OR "))
    }
}

fn extract_index_targets(index: &str) -> BTreeSet<String> {
    let mut targets = BTreeSet::new();
    for line in index.lines() {
        let mut rest = line;
        while let Some(start) = rest.find("](") {
            rest = &rest[start + 2..];
            if let Some(end) = rest.find(')') {
                let target = rest[..end].trim().trim_start_matches("./");
                if target.ends_with(".md") {
                    targets.insert(target.to_string());
                }
                rest = &rest[end + 1..];
            } else {
                break;
            }
        }
    }
    targets
}

fn extract_wiki_links(body: &str) -> Vec<String> {
    let mut links = Vec::new();
    let mut rest = body;
    while let Some(start) = rest.find("[[") {
        let after = &rest[start + 2..];
        // Ignora embeds ![[...]]
        if start > 0 && rest[..start].ends_with('!') {
            rest = after;
            continue;
        }
        let Some(end) = after.find("]]") else {
            break;
        };
        let target = after[..end].split('|').next().unwrap_or("").trim();
        if !target.is_empty() {
            links.push(target.to_string());
        }
        rest = &after[end + 2..];
    }
    links
}

fn one_line(text: &str) -> String {
    text.lines()
        .map(str::trim)
        .filter(|line| !line.is_empty())
        .collect::<Vec<_>>()
        .join(" ")
}

fn truncate_chars(text: &str, max_chars: usize) -> String {
    if text.chars().count() <= max_chars {
        return text.to_string();
    }
    text.chars().take(max_chars).collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::page::Relation;
    use tempfile::tempdir;

    fn setup() -> (tempfile::TempDir, BrainRepo) {
        let dir = tempdir().unwrap();
        let store = BrainStore::new(dir.path().join("brains"));
        let repo = store
            .create("Brain", Some("brain"), "knowledge", "prueba", None, false)
            .unwrap();
        (dir, repo)
    }

    #[test]
    fn create_list_get_update() {
        let (_dir, mut repo) = setup();
        let page = Page::new(
            "memory",
            "FTS5 permite BM25",
            "Detalle de la memoria",
            vec!["sqlite".into()],
        );
        let created = repo.create_page(page, "ingest", "guarda memoria").unwrap();
        assert_eq!(created.id, "fts5-permite-bm25");
        assert!(repo.root.join("wiki/pages/fts5-permite-bm25.md").is_file());
        let index = fs::read_to_string(repo.index_path()).unwrap();
        assert!(index.contains("](pages/fts5-permite-bm25.md)"));
        assert!(
            fs::read_to_string(repo.log_path())
                .unwrap()
                .contains("ingest — guarda memoria")
        );

        let listed = repo.list_pages(&PageFilter::default()).unwrap();
        assert_eq!(listed.len(), 1);
        assert_eq!(listed[0].kind, "memory");

        let updated = repo
            .update_page(&created.id, "actualiza", |page| {
                page.title = "FTS5 usa BM25".into();
                page.tags.push("busqueda".into());
                page.related.push(Relation::new("related_to", "otra"));
                Ok(())
            })
            .unwrap();
        assert_eq!(updated.title, "FTS5 usa BM25");
        assert!(
            repo.lint()
                .unwrap()
                .iter()
                .any(|finding| finding.message.contains("relación rota"))
        );
    }

    #[test]
    fn duplicate_titles_get_unique_ids() {
        let (_dir, mut repo) = setup();
        let a = repo
            .create_page(Page::new("memory", "Misma", "uno", vec![]), "ingest", "a")
            .unwrap();
        let b = repo
            .create_page(Page::new("memory", "Misma", "dos", vec![]), "ingest", "b")
            .unwrap();
        assert_eq!(a.id, "misma");
        assert_eq!(b.id, "misma-2");
    }

    #[test]
    fn search_index_rebuilds_and_filters() {
        let (_dir, mut repo) = setup();
        repo.create_page(
            Page::new(
                "memory",
                "SQLite FTS5",
                "búsqueda BM25 local",
                vec!["db".into()],
            ),
            "ingest",
            "uno",
        )
        .unwrap();
        repo.create_page(
            Page::new(
                "decision",
                "Usar ripgrep",
                "búsqueda simple en ficheros",
                vec!["cli".into()],
            ),
            "ingest",
            "dos",
        )
        .unwrap();
        let hits = repo
            .search(
                "búsqueda",
                &SearchOptions {
                    limit: 10,
                    ..SearchOptions::default()
                },
            )
            .unwrap();
        assert_eq!(hits.len(), 2);
        let hits = repo
            .search(
                "sqlite",
                &SearchOptions {
                    kind: Some("memory".into()),
                    limit: 10,
                    ..SearchOptions::default()
                },
            )
            .unwrap();
        assert_eq!(hits.len(), 1);
        assert_eq!(hits[0].kind, "memory");
        // Índice derivado borrable: se reconstruye solo.
        fs::remove_file(repo.index_db_path()).unwrap();
        assert_eq!(
            repo.search(
                "bm25",
                &SearchOptions {
                    limit: 10,
                    ..SearchOptions::default()
                }
            )
            .unwrap()
            .len(),
            1
        );
        // El fichero markdown es la fuente de verdad.
        let path = repo.pages_dir().join("sqlite-fts5.md");
        let text = fs::read_to_string(&path).unwrap();
        fs::write(&path, text.replace("BM25 local", "BM25 reconstruido")).unwrap();
        let hits = repo
            .search(
                "reconstruido",
                &SearchOptions {
                    limit: 10,
                    ..SearchOptions::default()
                },
            )
            .unwrap();
        assert_eq!(hits.len(), 1);
    }

    #[test]
    fn lint_detects_orphans_and_broken_links() {
        let (_dir, mut repo) = setup();
        repo.create_page(
            Page::new("wiki", "Con índice", "texto", vec![]),
            "ingest",
            "a",
        )
        .unwrap();
        fs::write(
            repo.pages_dir().join("suelta.md"),
            "---\nid: suelta\ntitle: Suelta\ntype: wiki\n---\n\n[[no-existe]]\n",
        )
        .unwrap();
        let findings = repo.lint().unwrap();
        assert!(findings.iter().any(|f| f.message.contains("huérfana")));
        assert!(findings.iter().any(|f| f.message.contains("enlace roto")));
    }

    #[test]
    fn context_respects_budget() {
        let (_dir, mut repo) = setup();
        repo.create_page(
            Page::new("memory", "Dato", &"x".repeat(20_000), vec![]),
            "ingest",
            "a",
        )
        .unwrap();
        let context = repo.context(500).unwrap();
        assert!(context.chars().count() <= 2000);
        assert!(context.contains("Índice"));
    }

    #[test]
    fn sessions_start_summarize() {
        let (_dir, mut repo) = setup();
        let session = repo.start_session("migrar storage").unwrap();
        assert_eq!(session.kind, "session");
        let updated = repo
            .summarize_session(
                Some(&session.id),
                "Hecho: pruebas en verde\nPendiente: release",
                true,
            )
            .unwrap();
        assert_eq!(updated.status, "archived");
        assert!(updated.body.contains("Hecho: pruebas en verde"));
        assert!(updated.body.contains("Pendiente: release"));
    }

    #[test]
    fn store_lists_and_renames() {
        let (dir, repo) = setup();
        let store = BrainStore::new(dir.path().join("brains"));
        assert_eq!(store.list(false).unwrap().len(), 1);
        let mut repo = repo;
        repo.set_name("Nuevo").unwrap();
        let opened = store.open("brain").unwrap();
        assert_eq!(opened.meta.name, "Nuevo");
        assert!(store.open("Nuevo").is_ok());
        repo.set_status("archived").unwrap();
        assert!(store.list(false).unwrap().is_empty());
        assert_eq!(store.list(true).unwrap().len(), 1);
    }
}
