use std::fs::{self, File};
use std::io;
use std::path::Path;
use std::time::{SystemTime, UNIX_EPOCH};

use anyhow::Result;
use brain_core::KnowledgeType;
use brain_storage::Storage;
use tempfile::TempDir;
use walkdir::WalkDir;
use zip::write::SimpleFileOptions;

use super::frontmatter::{FrontMatter, FrontSource, render};

#[derive(serde::Serialize)]
struct Manifest {
    version: u32,
    brain: String,
    name: String,
    exported_at_epoch: u64,
    items: usize,
}

pub fn export(storage: &Storage, brain: &str, out: &Path, zip: bool) -> Result<()> {
    let info = storage.get_brain(brain)?;
    let items = storage.list_items(brain, None, None, true, 100_000)?;
    if zip {
        let temp = TempDir::new()?;
        write_tree(storage, brain, temp.path(), &items, &info)?;
        zip_dir(temp.path(), out)?;
    } else {
        write_tree(storage, brain, out, &items, &info)?;
    }
    println!(
        "Exportados {} items de '{}' en {}",
        items.len(),
        info.slug,
        out.display()
    );
    Ok(())
}

fn write_tree(
    storage: &Storage,
    brain: &str,
    root: &Path,
    items: &[brain_core::KnowledgeItem],
    info: &brain_core::Brain,
) -> Result<()> {
    fs::create_dir_all(root)?;
    let manifest = Manifest {
        version: 1,
        brain: info.slug.clone(),
        name: info.name.clone(),
        exported_at_epoch: now_epoch(),
        items: items.len(),
    };
    fs::write(
        root.join("manifest.json"),
        serde_json::to_string_pretty(&manifest)?,
    )?;

    for item in items {
        let mut front_matter = FrontMatter {
            id: Some(item.id.clone()),
            brain: Some(info.slug.clone()),
            kind: Some(item.kind.as_str().to_string()),
            card_type: item.card_type.clone(),
            slug: Some(item.slug.clone()),
            title: Some(item.title.clone()),
            summary: Some(item.summary.clone()),
            status: Some(item.status.as_str().to_string()),
            priority: Some(item.priority.as_str().to_string()),
            scope: Some(item.scope.as_str().to_string()),
            tags: Some(item.tags.clone()),
            source: Some(item.source.as_str().to_string()),
            created_at: Some(item.created_at.clone()),
            updated_at: Some(item.updated_at.clone()),
            ..FrontMatter::default()
        };
        front_matter.sources = Some(
            storage
                .item_sources(brain, &item.id)?
                .into_iter()
                .map(|source| FrontSource {
                    kind: source.kind.as_str().to_string(),
                    path: source.path,
                    symbol: source.symbol,
                    url: source.url,
                    commit: source.commit_hash,
                    start_line: source.start_line,
                    end_line: source.end_line,
                })
                .collect(),
        );
        match item.kind {
            KnowledgeType::Decision => {
                if let Ok(detail) = storage.decision_detail(&item.id) {
                    front_matter.rationale = Some(detail.rationale);
                    front_matter.consequences = Some(detail.consequences);
                    front_matter.alternatives = Some(
                        detail
                            .alternatives
                            .as_array()
                            .map(|values| {
                                values
                                    .iter()
                                    .filter_map(|value| value.as_str().map(str::to_string))
                                    .collect()
                            })
                            .unwrap_or_default(),
                    );
                }
            }
            KnowledgeType::Correction => {
                if let Ok(detail) = storage.correction_detail(&item.id) {
                    front_matter.context = Some(detail.context);
                    front_matter.solution = Some(detail.solution);
                    front_matter.prevents = Some(detail.prevents);
                }
            }
            KnowledgeType::Discovery => {
                if let Ok(detail) = storage.discovery_detail(&item.id) {
                    front_matter.evidence = Some(detail.evidence);
                    front_matter.confidence = Some(detail.confidence);
                }
            }
            _ => {}
        }
        let text = render(&front_matter, &item.content)?;
        let directory = root.join("items").join(item.kind.as_str());
        fs::create_dir_all(&directory)?;
        fs::write(directory.join(format!("{}.md", item.slug)), text)?;
    }
    Ok(())
}

fn zip_dir(root: &Path, out: &Path) -> Result<()> {
    if let Some(parent) = out.parent() {
        fs::create_dir_all(parent)?;
    }
    let file = File::create(out)?;
    let mut writer = zip::ZipWriter::new(file);
    let options = SimpleFileOptions::default().compression_method(zip::CompressionMethod::Deflated);
    for entry in WalkDir::new(root) {
        let entry = entry?;
        if !entry.file_type().is_file() {
            continue;
        }
        let path = entry.path();
        let name = path
            .strip_prefix(root)?
            .to_string_lossy()
            .replace('\\', "/");
        writer.start_file(name, options)?;
        let mut source = File::open(path)?;
        io::copy(&mut source, &mut writer)?;
    }
    writer.finish()?;
    Ok(())
}

fn now_epoch() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|duration| duration.as_secs())
        .unwrap_or_default()
}
