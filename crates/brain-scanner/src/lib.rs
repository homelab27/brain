//! Scanner determinista de repositorios con Tree-sitter.

mod chunks;
mod symbols;

use std::collections::HashMap;
use std::fs;
use std::path::Path;

use anyhow::Result;
use brain_core::{ScanChunk, ScanFile, ScanSymbol};
use ignore::WalkBuilder;
use ignore::gitignore::{Gitignore, GitignoreBuilder};
use sha2::{Digest, Sha256};

pub use symbols::Language;

const MAX_FILE_BYTES: u64 = 2 * 1024 * 1024;
const MAX_CHUNK_BYTES: usize = 32 * 1024;
const TEXT_CHUNK_LINES: usize = 120;

const EXCLUDED_DIRS: &[&str] = &[
    ".git",
    "node_modules",
    "target",
    "dist",
    "build",
    ".venv",
    "venv",
    "vendor",
    "__pycache__",
    "coverage",
    ".brain",
    ".idea",
    ".vscode",
    ".next",
    ".turbo",
    ".gradle",
];

#[derive(Debug, Default)]
pub struct ScanOutput {
    pub files: Vec<ScanFile>,
    pub skipped: i64,
}

pub fn scan(root: &Path, known_hashes: &HashMap<String, String>) -> Result<ScanOutput> {
    let custom = custom_ignore(root)?;
    let mut builder = WalkBuilder::new(root);
    builder
        .hidden(false)
        .follow_links(false)
        .require_git(false)
        .git_ignore(true)
        .git_exclude(true)
        .ignore(true)
        .parents(true);

    let mut output = ScanOutput::default();
    for entry in builder.build() {
        let entry = match entry {
            Ok(entry) => entry,
            Err(_) => {
                output.skipped += 1;
                continue;
            }
        };
        if !entry
            .file_type()
            .map(|kind| kind.is_file())
            .unwrap_or(false)
        {
            continue;
        }
        let path = entry.path();
        let Ok(relative) = path.strip_prefix(root) else {
            continue;
        };
        let relative = relative.to_string_lossy().replace('\\', "/");
        if is_excluded(&relative) || is_hidden_file(&relative) {
            continue;
        }
        if is_secret_file(&relative) {
            output.skipped += 1;
            continue;
        }
        if custom.matched_path_or_any_parents(path, false).is_ignore() {
            continue;
        }
        let Ok(metadata) = entry.metadata() else {
            output.skipped += 1;
            continue;
        };
        if metadata.len() > MAX_FILE_BYTES {
            output.skipped += 1;
            continue;
        }
        let Ok(bytes) = fs::read(path) else {
            output.skipped += 1;
            continue;
        };
        if bytes.iter().take(1024).any(|byte| *byte == 0) {
            output.skipped += 1;
            continue;
        }
        let hash = sha256(&bytes);
        let language = detect_language(path);
        if known_hashes.get(&relative) == Some(&hash) {
            output.files.push(ScanFile {
                path: relative,
                language: language
                    .map(|language| language.label().to_string())
                    .unwrap_or_else(|| "text".into()),
                content_hash: hash,
                size_bytes: metadata.len() as i64,
                unchanged: true,
                symbols: Vec::new(),
                chunks: Vec::new(),
            });
            continue;
        }
        let source = String::from_utf8_lossy(&bytes);
        let symbols = language
            .and_then(|language| symbols::extract(language, &source))
            .unwrap_or_default();
        let chunks = chunks::build(&source, &symbols);
        output.files.push(ScanFile {
            path: relative,
            language: language
                .map(|language| language.label().to_string())
                .unwrap_or_else(|| "text".into()),
            content_hash: hash,
            size_bytes: metadata.len() as i64,
            unchanged: false,
            symbols,
            chunks,
        });
    }
    Ok(output)
}

fn custom_ignore(root: &Path) -> Result<Gitignore> {
    let mut builder = GitignoreBuilder::new(root);
    let path = root.join(".brain/ignore");
    if path.is_file() {
        builder.add(path);
    }
    Ok(builder.build()?)
}

fn is_excluded(relative: &str) -> bool {
    relative
        .split('/')
        .any(|component| EXCLUDED_DIRS.contains(&component))
}

fn is_hidden_file(relative: &str) -> bool {
    relative
        .rsplit('/')
        .next()
        .map(|name| name.starts_with('.'))
        .unwrap_or(false)
}

fn is_secret_file(relative: &str) -> bool {
    let name = relative.rsplit('/').next().unwrap_or(relative);
    name.starts_with(".env")
        || name.ends_with(".pem")
        || name.ends_with(".key")
        || name.ends_with(".p12")
        || name == "id_rsa"
        || name == "id_ed25519"
}

fn detect_language(path: &Path) -> Option<Language> {
    let extension = path.extension()?.to_str()?.to_ascii_lowercase();
    Language::from_extension(&extension)
}

fn sha256(bytes: &[u8]) -> String {
    let mut hasher = Sha256::new();
    hasher.update(bytes);
    hasher
        .finalize()
        .iter()
        .map(|byte| format!("{byte:02x}"))
        .collect()
}

pub(crate) fn sha256_text(text: &str) -> String {
    sha256(text.as_bytes())
}

pub(crate) fn max_chunk_bytes() -> usize {
    MAX_CHUNK_BYTES
}

pub(crate) fn text_chunk_lines() -> usize {
    TEXT_CHUNK_LINES
}

pub(crate) fn make_scan_symbol(
    name: String,
    kind: &str,
    start_line: i64,
    end_line: i64,
    signature: Option<String>,
    parent_index: Option<usize>,
) -> ScanSymbol {
    ScanSymbol {
        name,
        kind: kind.to_string(),
        start_line,
        end_line,
        signature,
        parent_index,
    }
}

pub(crate) fn make_scan_chunk(
    start_line: i64,
    end_line: i64,
    kind: &str,
    content: String,
) -> ScanChunk {
    let hash = sha256_text(&content);
    ScanChunk {
        start_line,
        end_line,
        kind: kind.to_string(),
        content,
        content_hash: hash,
    }
}
