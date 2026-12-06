use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct Repository {
    pub id: String,
    pub brain_id: String,
    pub name: String,
    pub remote_url: String,
    pub root_path: String,
    pub default_branch: String,
    pub created_at: String,
    pub updated_at: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct ScanSymbol {
    pub name: String,
    pub kind: String,
    pub start_line: i64,
    pub end_line: i64,
    pub signature: Option<String>,
    pub parent_index: Option<usize>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct ScanChunk {
    pub start_line: i64,
    pub end_line: i64,
    pub kind: String,
    pub content: String,
    pub content_hash: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct ScanFile {
    pub path: String,
    pub language: String,
    pub content_hash: String,
    pub size_bytes: i64,
    pub unchanged: bool,
    pub symbols: Vec<ScanSymbol>,
    pub chunks: Vec<ScanChunk>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
pub struct ScanStats {
    pub files: i64,
    pub symbols: i64,
    pub chunks: i64,
    pub skipped_files: i64,
    pub unchanged_files: i64,
    pub languages: BTreeMap<String, i64>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct ScanReport {
    pub snapshot_id: String,
    pub stats: ScanStats,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct SymbolHit {
    pub id: String,
    pub name: String,
    pub kind: String,
    pub path: String,
    pub start_line: i64,
    pub end_line: i64,
    pub signature: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct CodeFileInfo {
    pub id: String,
    pub repository_id: String,
    pub path: String,
    pub language: Option<String>,
    pub size_bytes: i64,
    pub content_hash: String,
    pub updated_at: String,
}
