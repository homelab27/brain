use std::collections::HashSet;

use brain_core::{ScanChunk, ScanSymbol};

use super::{make_scan_chunk, max_chunk_bytes, text_chunk_lines};

pub fn build(source: &str, symbols: &[ScanSymbol]) -> Vec<ScanChunk> {
    let lines: Vec<&str> = source.lines().collect();
    if lines.is_empty() {
        return Vec::new();
    }
    let mut chunks = Vec::new();
    let mut seen = HashSet::new();
    for symbol in symbols {
        if symbol.kind == "import" {
            continue;
        }
        let start = (symbol.start_line.max(1) as usize) - 1;
        let end = (symbol.end_line.max(1) as usize).min(lines.len());
        if start >= end || !seen.insert((start, end)) {
            continue;
        }
        chunks.push(make_chunk(&lines, start, end, &symbol.kind));
    }
    if chunks.is_empty() {
        let window = text_chunk_lines();
        for (index, slice) in lines.chunks(window).enumerate() {
            if slice.iter().all(|line| line.trim().is_empty()) {
                continue;
            }
            let start = index * window;
            let end = start + slice.len();
            chunks.push(make_chunk(&lines, start, end, "text"));
        }
    }
    chunks
}

pub(crate) fn redact(text: &str) -> String {
    text.lines().map(redact_line).collect::<Vec<_>>().join("\n")
}

fn redact_line(line: &str) -> String {
    let lower = line.to_ascii_lowercase();
    let markers = [
        "password",
        "passwd",
        "secret",
        "token",
        "api_key",
        "apikey",
        "private_key",
        "access_key",
    ];
    if !markers.iter().any(|marker| lower.contains(marker)) {
        return line.to_string();
    }
    if let Some(index) = line.find('=') {
        let rest = line[index + 1..].trim();
        if !rest.is_empty() {
            return format!("{} [REDACTED]", &line[..=index]);
        }
    }
    if let Some(index) = line.find(':') {
        let rest = line[index + 1..].trim();
        let type_like = rest.starts_with('&')
            || rest.starts_with("String")
            || rest.starts_with("Option")
            || rest.starts_with("Vec")
            || rest.starts_with("str")
            || rest.starts_with("bool")
            || rest.starts_with("u")
            || rest.starts_with("i")
            || rest.starts_with("f");
        if !rest.is_empty() && !type_like {
            return format!("{} [REDACTED]", &line[..=index]);
        }
    }
    line.to_string()
}

fn make_chunk(lines: &[&str], start: usize, end: usize, kind: &str) -> ScanChunk {
    let raw = lines[start..end].join("\n");
    let redacted = redact(&raw);
    let limit = max_chunk_bytes();
    let content = if redacted.len() <= limit {
        redacted
    } else {
        let mut text: String = redacted.chars().take(limit).collect();
        text.push_str("\n[truncado]");
        text
    };
    make_scan_chunk(start as i64 + 1, end as i64, kind, content)
}
