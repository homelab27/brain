use std::collections::{HashMap, HashSet};

use brain_core::BrainError;
use rusqlite::Transaction;

use super::{ChunkRow, FileRow, SymbolRow, insert_edge};

pub(crate) fn add_imports(
    tx: &Transaction<'_>,
    brain_id: &str,
    files: &[FileRow],
    symbols: &[SymbolRow],
    nodes: &HashMap<String, String>,
) -> Result<(), BrainError> {
    let paths: HashSet<String> = files.iter().map(|file| file.path.clone()).collect();
    let file_by_id: HashMap<&str, &FileRow> =
        files.iter().map(|file| (file.id.as_str(), file)).collect();
    for symbol in symbols.iter().filter(|symbol| symbol.kind == "import") {
        let Some(file) = file_by_id.get(symbol.file_id.as_str()) else {
            continue;
        };
        let Some(language) = file.language.as_deref() else {
            continue;
        };
        let text = symbol.signature.as_deref().unwrap_or(symbol.name.as_str());
        if let Some(target) = resolve_import(language, &file.path, text, &paths) {
            let Some(target_file) = files.iter().find(|candidate| candidate.path == target) else {
                continue;
            };
            insert_edge(
                tx,
                brain_id,
                nodes,
                &file.id,
                &target_file.id,
                "IMPORTS",
                0.7,
            )?;
        }
    }
    Ok(())
}

pub(crate) fn add_calls(
    tx: &Transaction<'_>,
    brain_id: &str,
    files: &[FileRow],
    symbols: &[SymbolRow],
    chunks: &[ChunkRow],
    nodes: &HashMap<String, String>,
) -> Result<(), BrainError> {
    let mut by_file: HashMap<&str, Vec<&SymbolRow>> = HashMap::new();
    for symbol in symbols {
        if symbol.kind == "function" || symbol.kind == "method" {
            by_file
                .entry(symbol.file_id.as_str())
                .or_default()
                .push(symbol);
        }
    }
    let mut content_by_file: HashMap<&str, String> = HashMap::new();
    for chunk in chunks {
        content_by_file
            .entry(chunk.file_id.as_str())
            .or_default()
            .push_str(&chunk.content);
        content_by_file
            .entry(chunk.file_id.as_str())
            .or_default()
            .push('\n');
    }
    let _ = files;
    let mut seen = HashSet::new();
    for (file_id, file_symbols) in by_file {
        let Some(content) = content_by_file.get(file_id) else {
            continue;
        };
        for source in &file_symbols {
            for target in &file_symbols {
                if source.id == target.id || !seen.insert((source.id.clone(), target.id.clone())) {
                    continue;
                }
                if content.contains(&format!("{}(", target.name)) {
                    insert_edge(tx, brain_id, nodes, &source.id, &target.id, "CALLS", 0.4)?;
                }
            }
        }
    }
    Ok(())
}

pub(crate) fn add_implements(
    tx: &Transaction<'_>,
    brain_id: &str,
    symbols: &[SymbolRow],
    nodes: &HashMap<String, String>,
) -> Result<(), BrainError> {
    let mut candidates: HashMap<&str, Vec<&SymbolRow>> = HashMap::new();
    for symbol in symbols {
        if matches!(symbol.kind.as_str(), "trait" | "interface" | "class") {
            candidates
                .entry(symbol.name.as_str())
                .or_default()
                .push(symbol);
        }
    }
    for symbol in symbols {
        let Some(signature) = symbol.signature.as_deref() else {
            continue;
        };
        let language = if symbol.kind == "impl" {
            "rust"
        } else if symbol.kind == "class" {
            if signature.contains("implements") {
                "typescript"
            } else if signature.starts_with("class ") {
                "python"
            } else {
                continue;
            }
        } else {
            continue;
        };
        for name in implements_names(language, signature) {
            if let Some(targets) = candidates.get(name.as_str()) {
                for target in targets {
                    if target.id != symbol.id {
                        insert_edge(
                            tx,
                            brain_id,
                            nodes,
                            &symbol.id,
                            &target.id,
                            "IMPLEMENTS",
                            0.5,
                        )?;
                    }
                }
            }
        }
    }
    Ok(())
}

pub(crate) fn add_tests(
    tx: &Transaction<'_>,
    brain_id: &str,
    files: &[FileRow],
    nodes: &HashMap<String, String>,
) -> Result<(), BrainError> {
    for file in files {
        let Some(source_path) = tested_source(&file.path) else {
            continue;
        };
        let Some(source) = files.iter().find(|candidate| candidate.path == source_path) else {
            continue;
        };
        insert_edge(tx, brain_id, nodes, &file.id, &source.id, "TESTED_BY", 1.0)?;
    }
    Ok(())
}

fn resolve_import(
    language: &str,
    file_path: &str,
    text: &str,
    paths: &HashSet<String>,
) -> Option<String> {
    match language {
        "typescript" | "tsx" | "javascript" => {
            let module = quoted(text)?;
            if !module.starts_with('.') {
                return None;
            }
            let base = join_relative(parent_dir(file_path), module);
            for suffix in [
                "",
                ".ts",
                ".tsx",
                ".js",
                ".jsx",
                ".mjs",
                ".cjs",
                "/index.ts",
                "/index.tsx",
                "/index.js",
            ] {
                let candidate = format!("{base}{suffix}");
                if paths.contains(&candidate) {
                    return Some(candidate);
                }
            }
            None
        }
        "rust" => {
            let use_part = text.split("use ").nth(1)?;
            let use_part = use_part.split(';').next()?.split(" as ").next()?.trim();
            let parts: Vec<&str> = use_part.split("::").collect();
            let first = parts.first()?;
            if matches!(*first, "std" | "core" | "alloc") {
                return None;
            }
            let mut start = 0;
            let mut path = String::new();
            match *first {
                "crate" => start = 1,
                "self" => {
                    start = 1;
                    path = parent_dir(file_path).to_string();
                }
                "super" => {
                    start = 1;
                    path = parent_dir(parent_dir(file_path)).to_string();
                }
                _ => {}
            }
            if !path.is_empty() {
                path.push('/');
            }
            path.push_str(&parts[start..].join("/"));
            for candidate in [
                format!("{path}.rs"),
                format!("{path}/mod.rs"),
                format!("src/{path}.rs"),
                format!("src/{path}/mod.rs"),
            ] {
                if paths.contains(&candidate) {
                    return Some(candidate);
                }
            }
            None
        }
        "python" => {
            let text = text.trim();
            let module = if let Some(rest) = text.strip_prefix("from ") {
                rest.split(" import").next()?.trim()
            } else if let Some(rest) = text.strip_prefix("import ") {
                rest.split(',').next()?.trim()
            } else {
                return None;
            };
            let dots = module.chars().take_while(|ch| *ch == '.').count();
            let rest = &module[dots..];
            let mut base = parent_dir(file_path).to_string();
            for _ in 1..dots {
                base = parent_dir(&base).to_string();
            }
            let path = if rest.is_empty() {
                base
            } else {
                let relative = rest.replace('.', "/");
                if base.is_empty() {
                    relative
                } else {
                    format!("{base}/{relative}")
                }
            };
            for candidate in [
                format!("{path}.py"),
                format!("{path}/__init__.py"),
                format!("src/{path}.py"),
            ] {
                if paths.contains(&candidate) {
                    return Some(candidate);
                }
            }
            None
        }
        _ => None,
    }
}

fn implements_names(language: &str, signature: &str) -> Vec<String> {
    let signature = signature.trim();
    match language {
        "rust" => {
            let Some(rest) = signature.strip_prefix("impl") else {
                return Vec::new();
            };
            let rest = rest.trim_start_matches(|ch: char| ch == '<' || ch.is_whitespace());
            if let Some((trait_part, _)) = rest.split_once(" for ") {
                let name = trait_part
                    .split('<')
                    .next()
                    .unwrap_or("")
                    .trim()
                    .to_string();
                if name.is_empty() {
                    Vec::new()
                } else {
                    vec![name]
                }
            } else {
                Vec::new()
            }
        }
        "typescript" | "tsx" | "javascript" => signature
            .split_once("implements ")
            .map(|(_, rest)| {
                rest.split('{')
                    .next()
                    .unwrap_or(rest)
                    .split(',')
                    .map(|part| {
                        part.trim()
                            .split('<')
                            .next()
                            .unwrap_or("")
                            .trim()
                            .to_string()
                    })
                    .filter(|name| !name.is_empty())
                    .collect()
            })
            .unwrap_or_default(),
        "python" => {
            let (Some(start), Some(end)) = (signature.find('('), signature.find(')')) else {
                return Vec::new();
            };
            if end <= start {
                return Vec::new();
            }
            signature[start + 1..end]
                .split(',')
                .map(|part| {
                    part.trim()
                        .split('(')
                        .next()
                        .unwrap_or("")
                        .trim()
                        .to_string()
                })
                .filter(|name| !name.is_empty())
                .collect()
        }
        _ => Vec::new(),
    }
}

fn tested_source(path: &str) -> Option<String> {
    if let Some(rest) = path.strip_prefix("tests/")
        && let Some(stem) = rest.strip_suffix(".rs")
    {
        return Some(format!("src/{stem}.rs"));
    }
    let (directory, name) = match path.rsplit_once('/') {
        Some((directory, name)) => (Some(directory), name),
        None => (None, path),
    };
    let prefix = directory
        .map(|directory| format!("{directory}/"))
        .unwrap_or_default();
    if let Some(stem) = name
        .strip_prefix("test_")
        .and_then(|n| n.strip_suffix(".py"))
    {
        return Some(format!("{prefix}{stem}.py"));
    }
    if let Some(stem) = name.strip_suffix("_test.go") {
        return Some(format!("{prefix}{stem}.go"));
    }
    for (suffix, extension) in [
        (".test.ts", ".ts"),
        (".spec.ts", ".ts"),
        (".test.tsx", ".tsx"),
        (".spec.tsx", ".tsx"),
        (".test.js", ".js"),
        (".spec.js", ".js"),
    ] {
        if let Some(stem) = name.strip_suffix(suffix) {
            return Some(format!("{prefix}{stem}{extension}"));
        }
    }
    None
}

fn quoted(text: &str) -> Option<&str> {
    let start = text.find(['\'', '"'])?;
    let quote = text[start..].chars().next()?;
    let rest = &text[start + 1..];
    let end = rest.find(quote)?;
    Some(&rest[..end])
}

fn parent_dir(path: &str) -> &str {
    path.rsplit_once('/')
        .map(|(directory, _)| directory)
        .unwrap_or("")
}

fn join_relative(directory: &str, relative: &str) -> String {
    let mut parts: Vec<&str> = if directory.is_empty() {
        Vec::new()
    } else {
        directory.split('/').collect()
    };
    for segment in relative.split('/') {
        match segment {
            "" | "." => {}
            ".." => {
                parts.pop();
            }
            other => parts.push(other),
        }
    }
    parts.join("/")
}
