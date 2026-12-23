//! Repositorio markdown por cerebro: páginas, índice, log, búsqueda y doctor.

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
pub struct DoctorFinding {
    pub severity: String,
    pub path: String,
    pub message: String,
}

#[derive(Debug, Clone, Serialize)]
pub struct FixAction {
    pub action: String,
    pub path: String,
    pub detail: String,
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

#[derive(Debug, Clone, Serialize, PartialEq)]
pub struct CommitInfo {
    pub hash: String,
    pub date: String,
    pub message: String,
}

#[derive(Debug, Clone, Serialize, PartialEq)]
pub struct ImportedPage {
    pub id: String,
    pub title: String,
    pub kind: String,
    pub source: String,
    pub renamed_from: Option<String>,
}

#[derive(Debug, Default, Serialize, PartialEq)]
pub struct ImportReport {
    pub pages: Vec<ImportedPage>,
    pub renamed: Vec<(String, String)>,
}

#[derive(Debug, Clone, Serialize, PartialEq)]
pub struct SyncReport {
    pub remote: String,
    pub committed: bool,
    pub pulled: bool,
    pub pushed: bool,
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

impl BrainStore {
    /// Comprobaciones del almacén: symlinks, brain.toml y default_brain.
    pub fn doctor(&self, default_brain: Option<&str>) -> Result<Vec<DoctorFinding>, BrainError> {
        let mut findings = Vec::new();
        if !self.root.exists() {
            return Ok(findings);
        }
        for entry in fs::read_dir(&self.root)? {
            let entry = entry?;
            let path = entry.path();
            let symlink = fs::symlink_metadata(&path)?.file_type().is_symlink();
            if symlink && fs::metadata(&path).is_err() {
                findings.push(finding(
                    "error",
                    path.display(),
                    "symlink roto en el almacén de cerebros",
                ));
                continue;
            }
            if !path.is_dir() {
                continue;
            }
            let meta_path = path.join("brain.toml");
            if !meta_path.is_file() {
                findings.push(finding(
                    "warning",
                    path.display(),
                    "directorio sin brain.toml",
                ));
                continue;
            }
            match read_meta(&meta_path) {
                Ok(meta) => {
                    let dir_name = entry.file_name().to_string_lossy().to_string();
                    if meta.slug != dir_name {
                        findings.push(finding(
                            "warning",
                            meta_path.display(),
                            format!(
                                "slug '{}' no coincide con el directorio '{}'",
                                meta.slug, dir_name
                            ),
                        ));
                    }
                }
                Err(error) => {
                    findings.push(finding("error", meta_path.display(), error.to_string()))
                }
            }
        }
        if let Some(default) = default_brain
            .map(str::trim)
            .filter(|value| !value.is_empty())
        {
            match self.open(default) {
                Ok(repo) => {
                    if repo.meta.status != "active" {
                        findings.push(finding(
                            "error",
                            self.root.join(default).display(),
                            format!("default_brain '{default}' está {}", repo.meta.status),
                        ));
                    }
                }
                Err(error) => findings.push(finding(
                    "error",
                    self.root.join(default).display(),
                    format!("default_brain '{default}' no es válido: {error}"),
                )),
            }
        }
        Ok(findings)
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
        unique_id_with(base, |candidate| self.page_exists(candidate))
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
        self.git_autocommit(&format!("feat(ingest): {} {}", page.kind, page.id));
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
        self.git_autocommit(&format!(
            "feat(ingest): actualiza {} {}",
            page.kind, page.id
        ));
        Ok(page)
    }

    fn git_autocommit(&self, message: &str) {
        if !self.root.join(".git").exists() {
            return;
        }
        if run_git_output(&self.root, &["add", "-A"]).is_err() {
            return;
        }
        if run_git_output(&self.root, &["diff", "--cached", "--quiet"]).is_ok() {
            return;
        }
        let _ = run_git_output(
            &self.root,
            &[
                "-c",
                "user.name=Brain",
                "-c",
                "user.email=brain@local",
                "commit",
                "-q",
                "-m",
                message,
            ],
        );
    }

    fn page_rel_path(&self, id: &str) -> Result<String, BrainError> {
        if validate_slug(id).is_err() {
            return Err(BrainError::Invalid(format!(
                "id de página inválido: '{id}'"
            )));
        }
        for (dir, prefix) in [
            (self.pages_dir(), "wiki/pages"),
            (self.sessions_dir(), "wiki/sessions"),
        ] {
            if dir.join(format!("{id}.md")).is_file() {
                return Ok(format!("{prefix}/{id}.md"));
            }
        }
        Err(BrainError::NotFound(format!("página '{id}'")))
    }

    pub fn page_history(&self, id: &str, limit: usize) -> Result<Vec<CommitInfo>, BrainError> {
        let rel = self.page_rel_path(id)?;
        if !self.root.join(".git").exists() {
            return Ok(Vec::new());
        }
        if run_git_output(&self.root, &["rev-parse", "--verify", "-q", "HEAD"]).is_err() {
            return Ok(Vec::new());
        }
        let limit = if limit == 0 { 20 } else { limit };
        let count = format!("-n{limit}");
        let format = "--format=%H\x1f%aI\x1f%s\x1e";
        let output = run_git_output(&self.root, &["log", "--follow", &count, format, "--", &rel])?;
        let mut commits = Vec::new();
        for record in output.split('\x1e') {
            let record = record.trim();
            if record.is_empty() {
                continue;
            }
            let mut fields = record.splitn(3, '\x1f');
            let hash = fields.next().unwrap_or("").to_string();
            let date = fields.next().unwrap_or("").to_string();
            let message = fields.next().unwrap_or("").to_string();
            if hash.is_empty() {
                continue;
            }
            commits.push(CommitInfo {
                hash,
                date,
                message,
            });
        }
        Ok(commits)
    }

    pub fn page_diff(&self, id: &str, rev: &str) -> Result<String, BrainError> {
        let rel = self.page_rel_path(id)?;
        let rev = rev.trim();
        if rev.is_empty() || rev.starts_with('-') {
            return Err(BrainError::Invalid(format!("revisión inválida: '{rev}'")));
        }
        if !self.root.join(".git").exists() {
            return Err(BrainError::Invalid(
                "el cerebro no es un repositorio git".into(),
            ));
        }
        run_git_output(&self.root, &["show", "--no-color", rev, "--", &rel])
            .map_err(|error| BrainError::Invalid(format!("revisión '{rev}' no válida: {error}")))
    }

    pub fn backlinks(&self, id: &str) -> Result<Vec<PageSummary>, BrainError> {
        if validate_slug(id).is_err() {
            return Err(BrainError::Invalid(format!(
                "id de página inválido: '{id}'"
            )));
        }
        if !self.page_exists(id) {
            return Err(BrainError::NotFound(format!("página '{id}'")));
        }
        let mut links = Vec::new();
        for page in self.list_pages(&PageFilter::default())? {
            if page.id == id {
                continue;
            }
            let by_relation = page.related.iter().any(|relation| relation.target == id);
            let by_link = extract_wiki_links(&page.body)
                .iter()
                .any(|target| target == id);
            if by_relation || by_link {
                links.push(PageSummary::from(&page));
            }
        }
        Ok(links)
    }

    /// Importa los `.md` de un directorio como páginas, sin sobrescribir ids.
    pub fn import_markdown(
        &mut self,
        path: &Path,
        kind: Option<&str>,
        dry_run: bool,
    ) -> Result<ImportReport, BrainError> {
        if let Some(kind) = kind
            && !PAGE_TYPES.contains(&kind)
        {
            return Err(BrainError::Invalid(format!(
                "tipo de página inválido: '{kind}'; usa uno de {}",
                PAGE_TYPES.join(", ")
            )));
        }
        if !path.is_dir() {
            return Err(BrainError::Invalid(format!(
                "no es un directorio: {}",
                path.display()
            )));
        }
        let mut files = Vec::new();
        collect_markdown_files(path, &mut files)?;
        files.sort();
        let mut taken = self.existing_page_ids();
        let mut report = ImportReport::default();
        for file in files {
            let text = fs::read_to_string(&file)?;
            let mut page = parse_import_page(&text, &file, kind);
            let base = page.id.clone();
            let final_id = unique_id_with(&base, |candidate| taken.contains(candidate));
            taken.insert(final_id.clone());
            let renamed_from = (final_id != base).then(|| base.clone());
            if let Some(from) = &renamed_from {
                report.renamed.push((from.clone(), final_id.clone()));
            }
            let source = file
                .strip_prefix(path)
                .unwrap_or(&file)
                .to_string_lossy()
                .to_string();
            let title = page.title.clone();
            let page_kind = page.kind.clone();
            page.id = final_id.clone();
            if !dry_run {
                self.create_page(
                    page,
                    "ingest",
                    &format!("importa {} — {}", page_kind, title),
                )?;
            }
            report.pages.push(ImportedPage {
                id: final_id,
                title,
                kind: page_kind,
                source,
                renamed_from,
            });
        }
        Ok(report)
    }

    fn existing_page_ids(&self) -> BTreeSet<String> {
        let mut ids = BTreeSet::new();
        for dir in [self.pages_dir(), self.sessions_dir()] {
            let Ok(entries) = fs::read_dir(&dir) else {
                continue;
            };
            for entry in entries.filter_map(|entry| entry.ok()) {
                let path = entry.path();
                if path.extension().is_some_and(|ext| ext == "md")
                    && let Some(stem) = path.file_stem().and_then(|stem| stem.to_str())
                {
                    ids.insert(stem.to_string());
                }
            }
        }
        ids
    }

    /// Commitea el cerebro y hace pull/push contra el remote git del usuario.
    pub fn sync(
        &self,
        remote: Option<&str>,
        pull: bool,
        push: bool,
        message: Option<&str>,
    ) -> Result<SyncReport, BrainError> {
        if !self.root.join(".git").exists() {
            return Err(BrainError::Invalid(format!(
                "el cerebro '{}' no es un repo git ({}); usa create sin --no-git o ejecuta git init",
                self.meta.slug,
                self.root.display()
            )));
        }
        let url = match remote {
            Some(url) => {
                match run_git_output(&self.root, &["remote", "get-url", "origin"]) {
                    Ok(current) if current.trim() == url => {}
                    Ok(_) => {
                        run_git_output(&self.root, &["remote", "set-url", "origin", url])?;
                    }
                    Err(_) => {
                        run_git_output(&self.root, &["remote", "add", "origin", url])?;
                    }
                }
                url.to_string()
            }
            None => run_git_output(&self.root, &["remote", "get-url", "origin"])
                .map_err(|_| {
                    BrainError::Invalid(format!(
                        "sin remote configurado en '{}'; usa brain sync --remote <url> o configura origin",
                        self.meta.slug
                    ))
                })?
                .trim()
                .to_string(),
        };

        run_git_output(&self.root, &["add", "-A"])?;
        let committed = run_git_output(&self.root, &["diff", "--cached", "--quiet"]).is_err();
        if committed {
            let message = message
                .map(str::trim)
                .filter(|message| !message.is_empty())
                .unwrap_or("chore(sync): sincroniza cerebro");
            run_git_output(
                &self.root,
                &[
                    "-c",
                    "user.name=Brain",
                    "-c",
                    "user.email=brain@local",
                    "commit",
                    "-q",
                    "-m",
                    message,
                ],
            )?;
        }

        let branch = run_git_output(&self.root, &["symbolic-ref", "--short", "HEAD"])?
            .trim()
            .to_string();
        let mut pulled = false;
        if pull {
            if let Err(error) =
                run_git_output(&self.root, &["pull", "--no-edit", "origin", &branch])
            {
                let _ = run_git(&self.root, &["merge", "--abort"]);
                let status = run_git_output(&self.root, &["status", "--short", "--branch"])
                    .unwrap_or_default();
                return Err(BrainError::Storage(format!(
                    "pull falló; merge abortado. git status:\n{}\n{error}",
                    status.trim()
                )));
            }
            pulled = true;
        }

        let do_push = push || !pull;
        let mut pushed = false;
        if do_push {
            run_git_output(&self.root, &["push", "-u", "origin", &branch])?;
            pushed = true;
        }

        Ok(SyncReport {
            remote: url,
            committed,
            pulled,
            pushed,
        })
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

    /// Comprobaciones mecánicas de salud del cerebro markdown.
    pub fn doctor(&self) -> Result<Vec<DoctorFinding>, BrainError> {
        let mut findings = Vec::new();
        for required in ["brain.toml", "wiki/index.md", "wiki/log.md"] {
            let path = self.root.join(required);
            if !path.is_file() {
                findings.push(finding(
                    "error",
                    path.display(),
                    "falta fichero obligatorio",
                ));
            }
        }
        let agents_path = self.root.join("AGENTS.md");
        if !agents_path.is_file() {
            findings.push(finding(
                "warning",
                agents_path.display(),
                "falta fichero esperado",
            ));
        }
        for dir in ["raw", "wiki/pages", "wiki/sessions", "wiki/attachments"] {
            let path = self.root.join(dir);
            if !path.is_dir() {
                findings.push(finding(
                    "warning",
                    path.display(),
                    "falta directorio esperado",
                ));
            }
        }

        let (pages, invalid) = self.scan_pages();
        for (path, error) in invalid {
            findings.push(finding("error", path.display(), error));
        }

        let index_text = fs::read_to_string(self.index_path()).unwrap_or_default();
        let index_path = self.index_path().display().to_string();
        let mut referenced = BTreeSet::new();
        for target in extract_index_targets(&index_text) {
            if !referenced.insert(target.clone()) {
                findings.push(finding(
                    "error",
                    &index_path,
                    format!("entrada duplicada en index.md: {target}"),
                ));
            }
        }
        for line in index_text.lines() {
            if let Some(heading) = line.strip_prefix("## ") {
                let kind = heading.trim();
                if !kind.is_empty() && !PAGE_TYPES.contains(&kind) {
                    findings.push(finding(
                        "warning",
                        &index_path,
                        format!("sección de índice de tipo desconocido: '{kind}'"),
                    ));
                }
            }
        }

        let mut referenced_attachments = BTreeSet::new();
        let mut ids: BTreeMap<String, PathBuf> = BTreeMap::new();
        for page in &pages {
            let rel = if page.kind == "session" {
                format!("sessions/{}.md", page.id)
            } else {
                format!("pages/{}.md", page.id)
            };
            let path = self.wiki_dir().join(&rel);
            if let Some(previous) = ids.insert(page.id.clone(), path.clone()) {
                findings.push(finding(
                    "error",
                    path.display(),
                    format!(
                        "id duplicado '{}' (también en {})",
                        page.id,
                        previous.display()
                    ),
                ));
            }
            if let Ok(text) = fs::read_to_string(&path)
                && let Ok(raw) = parse_page(&text)
                && raw.id != page.id
            {
                findings.push(finding(
                    "error",
                    path.display(),
                    format!(
                        "id del frontmatter '{}' no coincide con el fichero '{}'",
                        raw.id, page.id
                    ),
                ));
            }
            if !PAGE_TYPES.contains(&page.kind.as_str()) {
                findings.push(finding(
                    "warning",
                    path.display(),
                    format!("tipo desconocido '{}'", page.kind),
                ));
            }
            if !PAGE_STATUSES.contains(&page.status.as_str()) {
                findings.push(finding(
                    "warning",
                    path.display(),
                    format!("estado desconocido '{}'", page.status),
                ));
            }
            let created = check_timestamp(&page.created, "created", &path, &mut findings);
            let updated = check_timestamp(&page.updated, "updated", &path, &mut findings);
            if let (Some(created), Some(updated)) = (created, updated)
                && updated < created
            {
                findings.push(finding(
                    "error",
                    path.display(),
                    "updated es anterior a created",
                ));
            }
            if let Some(confidence) = page.extra.get("confidence") {
                let valid = confidence
                    .as_f64()
                    .is_some_and(|value| (0.0..=1.0).contains(&value));
                if !valid {
                    findings.push(finding(
                        "error",
                        path.display(),
                        "confidence inválido o fuera de 0..1",
                    ));
                }
            }
            if !referenced.contains(&rel) {
                findings.push(finding(
                    "warning",
                    path.display(),
                    "huérfana: sin entrada en index.md",
                ));
            }
            for relation in &page.related {
                if !self.page_exists(&relation.target) {
                    findings.push(finding(
                        "error",
                        path.display(),
                        format!("relación rota: '{}' no existe", relation.target),
                    ));
                }
            }
            for target in extract_wiki_links(&page.body) {
                if !self.page_exists(&target) {
                    findings.push(finding(
                        "error",
                        path.display(),
                        format!("enlace roto: [[{target}]] no existe"),
                    ));
                }
            }
            let page_dir = if page.kind == "session" {
                self.sessions_dir()
            } else {
                self.pages_dir()
            };
            for target in extract_markdown_targets(&page.body) {
                let attachment = attachment_name(&target);
                let resolved = [page_dir.join(&target), self.wiki_dir().join(&target)]
                    .into_iter()
                    .find(|candidate| candidate.is_file());
                match resolved {
                    Some(resolved) => {
                        if let Some(name) = attachment {
                            referenced_attachments.insert(name);
                        } else if resolved.starts_with(self.attachments_dir())
                            && let Some(name) = resolved.file_name()
                        {
                            referenced_attachments.insert(name.to_string_lossy().to_string());
                        }
                    }
                    None => {
                        if let Some(name) = attachment {
                            referenced_attachments.insert(name);
                            findings.push(finding(
                                "error",
                                path.display(),
                                format!("adjunto inexistente: {target}"),
                            ));
                        } else {
                            findings.push(finding(
                                "error",
                                path.display(),
                                format!("enlace markdown roto: {target}"),
                            ));
                        }
                    }
                }
            }
            for embed in extract_embeds(&page.body) {
                let name = attachment_name(&embed)
                    .unwrap_or_else(|| embed.trim_start_matches("attachments/").to_string());
                if self.attachments_dir().join(&name).is_file() {
                    referenced_attachments.insert(name);
                } else if !self.page_exists(&embed) {
                    findings.push(finding(
                        "error",
                        path.display(),
                        format!("embed roto: ![[{embed}]]"),
                    ));
                }
            }
        }
        for target in &referenced {
            if !self.wiki_dir().join(target).is_file() {
                findings.push(finding(
                    "error",
                    &index_path,
                    format!("entrada de índice rota: {target}"),
                ));
            }
        }
        if let Ok(entries) = fs::read_dir(self.attachments_dir()) {
            for entry in entries.flatten() {
                let path = entry.path();
                if !path.is_file() {
                    continue;
                }
                let name = entry.file_name().to_string_lossy().to_string();
                if name.starts_with('.') {
                    continue;
                }
                if !referenced_attachments.contains(&name) {
                    findings.push(finding(
                        "warning",
                        path.display(),
                        format!("adjunto huérfano: '{name}' no está referenciado"),
                    ));
                }
            }
        }
        let log_text = fs::read_to_string(self.log_path()).unwrap_or_default();
        for (number, line) in log_text.lines().enumerate() {
            if line.starts_with("## ") && !(line.starts_with("## [") && line.contains("] ")) {
                findings.push(finding(
                    "warning",
                    self.log_path().display(),
                    format!(
                        "línea {}: entrada de log sin formato '## [ISO] tipo — resumen'",
                        number + 1
                    ),
                ));
            }
        }
        Ok(findings)
    }

    /// Reparaciones seguras e idempotentes de lo que detecta `doctor`.
    pub fn doctor_fix(&self) -> Result<Vec<FixAction>, BrainError> {
        let mut actions = Vec::new();
        if self.sync_index(false)? {
            let action = FixAction {
                action: "índice reconstruido".into(),
                path: self.index_db_path().display().to_string(),
                detail: ".brain/index.sqlite".into(),
            };
            self.log_append("doctor", "índice reconstruido")?;
            actions.push(action);
        }

        let index_path = self.index_path();
        let index_text = fs::read_to_string(&index_path).unwrap_or_default();
        let mut seen = BTreeSet::new();
        let mut kept = Vec::new();
        let mut duplicates = Vec::new();
        for line in index_text.lines() {
            let targets = extract_index_targets(line);
            let mut duplicate = None;
            for target in &targets {
                if !seen.insert(target.clone()) {
                    duplicate = Some(target.clone());
                    break;
                }
            }
            match duplicate {
                Some(target) => duplicates.push(target),
                None => kept.push(line.to_string()),
            }
        }
        if !duplicates.is_empty() {
            fs::write(&index_path, format!("{}\n", kept.join("\n")))?;
            for target in duplicates {
                let action = FixAction {
                    action: "entrada duplicada eliminada".into(),
                    path: index_path.display().to_string(),
                    detail: target.clone(),
                };
                self.log_append(
                    "doctor",
                    &format!("entrada duplicada eliminada de index.md: {target}"),
                )?;
                actions.push(action);
            }
        }

        let index_text = fs::read_to_string(&index_path).unwrap_or_default();
        let mut referenced: BTreeSet<String> =
            extract_index_targets(&index_text).into_iter().collect();
        let (pages, _) = self.scan_pages();
        for page in &pages {
            let rel = if page.kind == "session" {
                format!("sessions/{}.md", page.id)
            } else {
                format!("pages/{}.md", page.id)
            };
            if referenced.insert(rel.clone()) {
                self.update_index(page)?;
                let action = FixAction {
                    action: "entrada añadida a index.md".into(),
                    path: index_path.display().to_string(),
                    detail: rel.clone(),
                };
                self.log_append("doctor", &format!("entrada añadida a index.md: {rel}"))?;
                actions.push(action);
            }
        }
        Ok(actions)
    }

    fn index_db_path(&self) -> PathBuf {
        self.root.join(".brain").join("index.sqlite")
    }

    /// Fuerza la reconstrucción completa del índice FTS.
    pub fn rebuild_index(&self) -> Result<(), BrainError> {
        self.sync_index(true).map(|_| ())
    }

    fn ensure_index(&self) -> Result<(), BrainError> {
        self.sync_index(false).map(|_| ())
    }

    /// Sincroniza el índice FTS; devuelve `true` si lo reconstruyó.
    fn sync_index(&self, force: bool) -> Result<bool, BrainError> {
        let db_path = self.index_db_path();
        let existed = db_path.exists();
        let (pages, _) = self.scan_pages();
        fs::create_dir_all(self.root.join(".brain"))?;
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
        let stale = force
            || if !existed {
                true
            } else {
                indexed_count != pages.len() || index_is_older(&db_path, self)
            };
        if !stale {
            return Ok(false);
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
        Ok(true)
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

/// Ejecuta git en el repo y devuelve stdout; los fallos incluyen stderr.
pub fn run_git_output(dir: &Path, args: &[&str]) -> Result<String, BrainError> {
    let output = std::process::Command::new("git")
        .arg("-C")
        .arg(dir)
        .args(args)
        .output()?;
    if !output.status.success() {
        let stderr = String::from_utf8_lossy(&output.stderr).trim().to_string();
        let stdout = String::from_utf8_lossy(&output.stdout).trim().to_string();
        let detail = if stderr.is_empty() { stdout } else { stderr };
        return Err(BrainError::Storage(format!(
            "git {}: {detail}",
            args.join(" ")
        )));
    }
    Ok(String::from_utf8_lossy(&output.stdout).into_owned())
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

fn extract_index_targets(index: &str) -> Vec<String> {
    let mut targets = Vec::new();
    for line in index.lines() {
        let mut rest = line;
        while let Some(start) = rest.find("](") {
            rest = &rest[start + 2..];
            if let Some(end) = rest.find(')') {
                let target = rest[..end].trim().trim_start_matches("./");
                if target.ends_with(".md") {
                    targets.push(target.to_string());
                }
                rest = &rest[end + 1..];
            } else {
                break;
            }
        }
    }
    targets
}

fn finding(
    severity: &str,
    path: impl std::fmt::Display,
    message: impl Into<String>,
) -> DoctorFinding {
    DoctorFinding {
        severity: severity.into(),
        path: path.to_string(),
        message: message.into(),
    }
}

fn check_timestamp(
    value: &str,
    field: &str,
    path: &Path,
    findings: &mut Vec<DoctorFinding>,
) -> Option<i64> {
    let value = value.trim();
    if value.is_empty() {
        findings.push(finding("warning", path.display(), format!("falta {field}")));
        return None;
    }
    match parse_iso_timestamp(value) {
        Some(seconds) => Some(seconds),
        None => {
            findings.push(finding(
                "error",
                path.display(),
                format!("{field} no es ISO-8601: '{value}'"),
            ));
            None
        }
    }
}

/// Parsea `YYYY-MM-DDTHH:MM:SS[.fff][Z|±HH:MM]` a segundos Unix.
fn parse_iso_timestamp(value: &str) -> Option<i64> {
    let value = value.trim();
    if !value.is_ascii() || value.len() < 19 {
        return None;
    }
    let bytes = value.as_bytes();
    if bytes[4] != b'-'
        || bytes[7] != b'-'
        || !matches!(bytes[10], b'T' | b't' | b' ')
        || bytes[13] != b':'
        || bytes[16] != b':'
    {
        return None;
    }
    let year = value[0..4].parse::<i64>().ok()?;
    let month = value[5..7].parse::<u32>().ok()?;
    let day = value[8..10].parse::<u32>().ok()?;
    let hour = value[11..13].parse::<u32>().ok()?;
    let minute = value[14..16].parse::<u32>().ok()?;
    let second = value[17..19].parse::<u32>().ok()?;
    if !(1..=12).contains(&month)
        || day < 1
        || day > days_in_month(year, month)
        || hour > 23
        || minute > 59
        || second > 60
    {
        return None;
    }
    let mut rest = &value[19..];
    if let Some(stripped) = rest.strip_prefix('.') {
        let digits = stripped
            .bytes()
            .take_while(|byte| byte.is_ascii_digit())
            .count();
        if digits == 0 || digits > 9 {
            return None;
        }
        rest = &stripped[digits..];
    }
    let offset: i64 = if rest.is_empty() || rest == "Z" || rest == "z" {
        0
    } else if (rest.starts_with('+') || rest.starts_with('-'))
        && rest.len() == 6
        && rest.as_bytes()[3] == b':'
    {
        let sign = if rest.starts_with('-') { -1 } else { 1 };
        let hours = rest[1..3].parse::<i64>().ok()?;
        let minutes = rest[4..6].parse::<i64>().ok()?;
        if hours > 23 || minutes > 59 {
            return None;
        }
        sign * (hours * 3600 + minutes * 60)
    } else {
        return None;
    };
    let days = days_from_civil(year, month, day);
    Some(days * 86_400 + hour as i64 * 3600 + minute as i64 * 60 + second as i64 - offset)
}

fn days_in_month(year: i64, month: u32) -> u32 {
    match month {
        1 | 3 | 5 | 7 | 8 | 10 | 12 => 31,
        4 | 6 | 9 | 11 => 30,
        2 if (year % 4 == 0 && year % 100 != 0) || year % 400 == 0 => 29,
        2 => 28,
        _ => 0,
    }
}

fn days_from_civil(year: i64, month: u32, day: u32) -> i64 {
    let y = if month <= 2 { year - 1 } else { year };
    let era = if y >= 0 { y } else { y - 399 } / 400;
    let yoe = y - era * 400;
    let mp = month as i64 + if month > 2 { -3 } else { 9 };
    let doy = (153 * mp + 2) / 5 + day as i64 - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    era * 146_097 + doe - 719_468
}

fn unique_id_with(base: &str, is_taken: impl Fn(&str) -> bool) -> String {
    let base = if validate_slug(base).is_ok() {
        base.to_string()
    } else {
        slugify(base).unwrap_or_else(|_| "page".into())
    };
    if !is_taken(&base) {
        return base;
    }
    for n in 2..10_000 {
        let suffix = format!("-{n}");
        let max_base = 64usize.saturating_sub(suffix.len());
        let prefix: String = base.chars().take(max_base).collect();
        let prefix = prefix.trim_end_matches('-');
        let candidate = format!("{prefix}{suffix}");
        if !is_taken(&candidate) {
            return candidate;
        }
    }
    base
}

fn collect_markdown_files(dir: &Path, out: &mut Vec<PathBuf>) -> Result<(), BrainError> {
    for entry in fs::read_dir(dir)? {
        let path = entry?.path();
        if path.is_dir() {
            collect_markdown_files(&path, out)?;
        } else if path.extension().is_some_and(|ext| ext == "md") {
            out.push(path);
        }
    }
    Ok(())
}

fn split_external_frontmatter(text: &str) -> (Option<&str>, &str) {
    let Some(rest) = text
        .strip_prefix("---\n")
        .or_else(|| text.strip_prefix("---\r\n"))
    else {
        return (None, text);
    };
    let Some((yaml, after)) = rest.split_once("\n---") else {
        return (None, text);
    };
    let yaml = yaml.strip_suffix('\r').unwrap_or(yaml);
    let body = after
        .strip_prefix("\r\n")
        .or_else(|| after.strip_prefix('\n'))
        .unwrap_or(after);
    (Some(yaml), body)
}

fn parse_import_page(text: &str, source: &Path, kind_override: Option<&str>) -> Page {
    use serde_yaml_ng::Value;

    let text = text.strip_prefix('\u{feff}').unwrap_or(text);
    let (yaml, body) = split_external_frontmatter(text);
    let mut fields = BTreeMap::new();
    if let Some(yaml) = yaml
        && let Ok(Value::Mapping(mapping)) = serde_yaml_ng::from_str(yaml)
    {
        for (key, value) in mapping {
            if let Some(key) = key.as_str() {
                fields.insert(key.to_string(), value);
            }
        }
    }
    let title = fields
        .get("title")
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|title| !title.is_empty())
        .map(str::to_string)
        .unwrap_or_else(|| {
            source
                .file_stem()
                .and_then(|stem| stem.to_str())
                .unwrap_or("página")
                .to_string()
        });
    let kind = kind_override
        .map(str::to_string)
        .or_else(|| {
            fields
                .get("type")
                .or_else(|| fields.get("kind"))
                .and_then(Value::as_str)
                .filter(|kind| PAGE_TYPES.contains(kind))
                .map(str::to_string)
        })
        .unwrap_or_else(|| "memory".into());
    let id = match fields
        .get("id")
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|id| !id.is_empty())
    {
        Some(raw) if validate_slug(raw).is_ok() => raw.to_string(),
        Some(raw) => {
            slugify(raw).unwrap_or_else(|_| slugify(&title).unwrap_or_else(|_| "page".into()))
        }
        None => slugify(&title).unwrap_or_else(|_| "page".into()),
    };
    let status = fields
        .get("status")
        .and_then(Value::as_str)
        .filter(|status| PAGE_STATUSES.contains(status))
        .unwrap_or("active")
        .to_string();
    let tags = match fields.get("tags") {
        Some(Value::Sequence(items)) => items
            .iter()
            .filter_map(Value::as_str)
            .map(str::trim)
            .filter(|tag| !tag.is_empty())
            .map(str::to_string)
            .collect(),
        Some(Value::String(tags)) => tags
            .split(',')
            .map(str::trim)
            .filter(|tag| !tag.is_empty())
            .map(str::to_string)
            .collect(),
        _ => Vec::new(),
    };
    let mut page = Page::new(&kind, &title, body.trim(), tags);
    page.id = id;
    page.status = status;
    if let Some(summary) = fields
        .get("summary")
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|summary| !summary.is_empty())
    {
        page.summary = summary.to_string();
    }
    page
}

fn extract_markdown_targets(body: &str) -> Vec<String> {
    let mut targets = Vec::new();
    let mut rest = body;
    while let Some(start) = rest.find("](") {
        let after = &rest[start + 2..];
        let Some(end) = after.find(')') else {
            break;
        };
        let raw = after[..end].trim();
        rest = &after[end + 1..];
        if raw.is_empty() {
            continue;
        }
        let dest = if raw.starts_with('<') {
            raw.split('>').next().unwrap_or(raw).trim_start_matches('<')
        } else {
            raw.split_whitespace().next().unwrap_or(raw)
        };
        let dest = dest.split('#').next().unwrap_or(dest).trim();
        if dest.is_empty()
            || dest.contains("://")
            || dest.starts_with("mailto:")
            || dest.starts_with('/')
            || dest.starts_with('#')
        {
            continue;
        }
        targets.push(dest.to_string());
    }
    targets
}

fn extract_embeds(body: &str) -> Vec<String> {
    let mut embeds = Vec::new();
    let mut rest = body;
    while let Some(start) = rest.find("![[") {
        let after = &rest[start + 3..];
        let Some(end) = after.find("]]") else {
            break;
        };
        let target = after[..end].split('|').next().unwrap_or("").trim();
        if !target.is_empty() {
            embeds.push(target.to_string());
        }
        rest = &after[end + 2..];
    }
    embeds
}

fn attachment_name(target: &str) -> Option<String> {
    let normalized = target.trim_start_matches("./");
    let index = normalized.find("attachments/")?;
    let name = &normalized[index + "attachments/".len()..];
    if name.is_empty() || name.contains('/') {
        None
    } else {
        Some(name.to_string())
    }
}

pub fn extract_wiki_links(body: &str) -> Vec<String> {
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
            repo.doctor()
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
    fn doctor_detects_orphans_and_broken_links() {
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
        let findings = repo.doctor().unwrap();
        assert!(findings.iter().any(|f| f.message.contains("huérfana")));
        assert!(findings.iter().any(|f| f.message.contains("enlace roto")));
    }

    #[test]
    fn doctor_fix_repairs_index_idempotently() {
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
        let index_path = repo.index_path();
        let index = fs::read_to_string(&index_path).unwrap();
        let entry = index
            .lines()
            .find(|line| line.contains("](pages/"))
            .unwrap()
            .to_string();
        fs::write(&index_path, format!("{index}{entry}\n")).unwrap();

        let actions = repo.doctor_fix().unwrap();
        assert!(
            actions
                .iter()
                .any(|a| a.action.contains("duplicada") && a.detail.contains(".md"))
        );
        assert!(
            actions
                .iter()
                .any(|a| a.action.contains("añadida") && a.detail.contains("suelta.md"))
        );
        let findings = repo.doctor().unwrap();
        assert!(
            !findings
                .iter()
                .any(|f| f.message.contains("huérfana") || f.message.contains("duplicada"))
        );
        assert!(findings.iter().any(|f| f.message.contains("enlace roto")));
        let log = fs::read_to_string(repo.log_path()).unwrap();
        assert!(log.matches("] doctor — ").count() >= 2);

        let actions = repo.doctor_fix().unwrap();
        assert!(actions.is_empty(), "{actions:?}");
        assert_eq!(fs::read_to_string(repo.log_path()).unwrap(), log);
    }

    #[test]
    fn rebuild_index_forces_reconstruction() {
        let (_dir, mut repo) = setup();
        repo.create_page(
            Page::new("wiki", "Con índice", "texto único", vec![]),
            "ingest",
            "a",
        )
        .unwrap();
        repo.rebuild_index().unwrap();
        let db = repo.root.join(".brain/index.sqlite");
        let conn = Connection::open(&db).unwrap();
        conn.execute("DELETE FROM pages_fts", []).unwrap();
        drop(conn);
        let options = SearchOptions {
            limit: 10,
            ..SearchOptions::default()
        };
        assert!(repo.search("texto", &options).unwrap().is_empty());
        repo.rebuild_index().unwrap();
        assert_eq!(repo.search("texto", &options).unwrap().len(), 1);
    }

    #[test]
    fn parse_timestamps_iso() {
        assert_eq!(parse_iso_timestamp("1970-01-01T00:00:00Z"), Some(0));
        assert_eq!(
            parse_iso_timestamp("2023-11-14T22:13:20.502Z"),
            Some(1_700_000_000)
        );
        assert_eq!(parse_iso_timestamp("1970-01-01T01:00:00+01:00"), Some(0));
        assert!(parse_iso_timestamp("14/11/2023").is_none());
        assert!(parse_iso_timestamp("2023-02-30T00:00:00Z").is_none());
        assert!(parse_iso_timestamp("2023-11-14T22:13:20").is_some());
    }

    #[cfg(unix)]
    #[test]
    fn store_doctor_detecta_symlink_roto_y_default() {
        let (dir, mut repo) = setup();
        let store = BrainStore::new(dir.path().join("brains"));
        std::os::unix::fs::symlink(dir.path().join("no-existe"), store.root.join("roto")).unwrap();
        repo.set_status("archived").unwrap();
        let findings = store.doctor(Some("brain")).unwrap();
        let messages: Vec<String> = findings.iter().map(|f| f.message.clone()).collect();
        assert!(
            messages.iter().any(|m| m.contains("symlink roto")),
            "{messages:?}"
        );
        assert!(
            messages
                .iter()
                .any(|m| m.contains("default_brain 'brain' está archived")),
            "{messages:?}"
        );
        let findings = store.doctor(Some("fantasma")).unwrap();
        assert!(
            findings
                .iter()
                .any(|f| f.message.contains("default_brain 'fantasma'"))
        );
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
