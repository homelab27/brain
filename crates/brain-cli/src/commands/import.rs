use std::fs::{self, File};
use std::path::{Path, PathBuf};

use anyhow::{Context, Result, bail};
use brain_core::{ItemSource, ItemStatus, KnowledgeType, Priority, Scope, SourceKind};
use brain_storage::{ItemDetails, NewItem, NewSource, Storage};
use tempfile::TempDir;
use walkdir::WalkDir;
use zip::ZipArchive;

use super::frontmatter::parse;
use super::parse_value;

#[derive(Debug, Default)]
pub struct ImportReport {
    pub imported: usize,
    pub skipped: Vec<String>,
}

pub fn import(
    storage: &Storage,
    path: &Path,
    brain_override: Option<&str>,
    allow_duplicate: bool,
) -> Result<ImportReport> {
    let mut files = Vec::new();
    let mut _temp: Option<TempDir> = None;

    if path.is_dir() {
        collect_markdown(path, &mut files)?;
    } else if path.is_file()
        && path
            .extension()
            .map(|extension| extension.eq_ignore_ascii_case("zip"))
            .unwrap_or(false)
    {
        let temp = TempDir::new()?;
        extract_zip(path, temp.path())?;
        collect_markdown(temp.path(), &mut files)?;
        _temp = Some(temp);
    } else if path.is_file() {
        files.push(path.to_path_buf());
    } else {
        bail!("ruta no encontrada: {}", path.display());
    }

    if files.is_empty() {
        bail!("no hay archivos Markdown en {}", path.display());
    }

    let mut report = ImportReport::default();
    for file in files {
        match import_file(storage, &file, brain_override, allow_duplicate) {
            Ok(()) => report.imported += 1,
            Err(error) => report.skipped.push(format!("{}: {error}", file.display())),
        }
    }
    Ok(report)
}

fn import_file(
    storage: &Storage,
    path: &Path,
    brain_override: Option<&str>,
    allow_duplicate: bool,
) -> Result<()> {
    let text =
        fs::read_to_string(path).with_context(|| format!("no se pudo leer {}", path.display()))?;
    let (front_matter, body) = parse(&text)?;
    let brain = brain_override
        .map(str::to_string)
        .or(front_matter.brain.clone())
        .ok_or_else(|| {
            anyhow::anyhow!("falta el brain: usa --brain o añade 'brain' al front matter")
        })?;
    let kind: KnowledgeType = match front_matter.kind.as_deref() {
        Some(value) => parse_value(value)?,
        None => KnowledgeType::Wiki,
    };
    let title = front_matter
        .title
        .clone()
        .or_else(|| first_heading(body).map(str::to_string))
        .or_else(|| {
            path.file_stem()
                .and_then(|stem| stem.to_str())
                .map(str::to_string)
        })
        .unwrap_or_else(|| "Importado".to_string());
    let summary = front_matter.summary.clone().unwrap_or_default();
    let alternatives = front_matter.alternatives.clone().unwrap_or_default();

    let mut input = NewItem::new(kind, &title, body.trim_end());
    input.id = front_matter.id.as_deref();
    input.card_type = front_matter.card_type.as_deref();
    input.slug = front_matter.slug.as_deref();
    input.summary = &summary;
    input.tags = front_matter.tags.clone().unwrap_or_default();
    input.status = front_matter
        .status
        .as_deref()
        .map(parse_value::<ItemStatus>)
        .transpose()?;
    input.priority = front_matter
        .priority
        .as_deref()
        .map(parse_value::<Priority>)
        .transpose()?;
    input.scope = front_matter
        .scope
        .as_deref()
        .map(parse_value::<Scope>)
        .transpose()?;
    input.source = front_matter
        .source
        .as_deref()
        .map(parse_value::<ItemSource>)
        .transpose()?
        .unwrap_or_default();
    input.allow_duplicate = allow_duplicate;
    input.details = match kind {
        KnowledgeType::Decision => ItemDetails::Decision {
            rationale: front_matter.rationale.as_deref().unwrap_or(""),
            alternatives: &alternatives,
            consequences: front_matter.consequences.as_deref().unwrap_or(""),
        },
        KnowledgeType::Correction => ItemDetails::Correction {
            context: front_matter.context.as_deref().unwrap_or(""),
            solution: front_matter.solution.as_deref().unwrap_or(""),
            prevents: front_matter.prevents.as_deref().unwrap_or(""),
        },
        KnowledgeType::Discovery => ItemDetails::Discovery {
            evidence: front_matter.evidence.as_deref().unwrap_or(""),
            confidence: front_matter.confidence.unwrap_or(0.5),
        },
        _ => ItemDetails::None,
    };

    let item = storage.create_item(&brain, input)?;
    for source in front_matter.sources.unwrap_or_default() {
        let kind: SourceKind = parse_value(&source.kind)?;
        let mut input = NewSource::new(kind);
        input.path = source.path.as_deref();
        input.symbol = source.symbol.as_deref();
        input.url = source.url.as_deref();
        input.commit_hash = source.commit.as_deref();
        input.start_line = source.start_line;
        input.end_line = source.end_line;
        storage.add_item_source(&brain, &item.id, input)?;
    }
    Ok(())
}

fn collect_markdown(root: &Path, files: &mut Vec<PathBuf>) -> Result<()> {
    for entry in WalkDir::new(root).sort_by_file_name() {
        let entry = entry?;
        if entry.file_type().is_file()
            && entry
                .path()
                .extension()
                .map(|extension| extension.eq_ignore_ascii_case("md"))
                .unwrap_or(false)
        {
            files.push(entry.path().to_path_buf());
        }
    }
    Ok(())
}

fn extract_zip(path: &Path, root: &Path) -> Result<()> {
    let file = File::open(path).with_context(|| format!("no se pudo abrir {}", path.display()))?;
    let mut archive = ZipArchive::new(file)?;
    if archive.len() > 10_000 {
        bail!("el zip contiene demasiadas entradas");
    }
    let mut total: u64 = 0;
    for index in 0..archive.len() {
        let mut entry = archive.by_index(index)?;
        if entry.is_dir() {
            continue;
        }
        let Some(relative) = entry.enclosed_name() else {
            bail!("ruta insegura dentro del zip");
        };
        if entry
            .unix_mode()
            .is_some_and(|mode| mode & 0o170000 == 0o120000)
        {
            continue;
        }
        if entry.size() > 32 * 1024 * 1024 {
            bail!("archivo demasiado grande: {}", relative.display());
        }
        total += entry.size();
        if total > 200 * 1024 * 1024 {
            bail!("el zip supera el límite de tamaño");
        }
        let destination = root.join(relative);
        if let Some(parent) = destination.parent() {
            fs::create_dir_all(parent)?;
        }
        let mut output = File::create(&destination)?;
        std::io::copy(&mut entry, &mut output)?;
    }
    Ok(())
}

fn first_heading(body: &str) -> Option<&str> {
    body.lines()
        .map(str::trim)
        .find(|line| line.starts_with("# "))
        .map(|line| line.trim_start_matches("# ").trim())
        .filter(|line| !line.is_empty())
}
