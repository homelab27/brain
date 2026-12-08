use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct EmbeddingProfileInfo {
    pub id: String,
    pub provider: String,
    pub model: String,
    pub dimensions: u32,
    pub metric: String,
    pub normalized: bool,
    pub created_at: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct EmbeddingStats {
    pub profile: EmbeddingProfileInfo,
    pub indexed_items: i64,
    pub total_items: i64,
    pub stale_items: i64,
    pub ann_available: bool,
    pub ann_entries: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct HybridHit {
    pub id: String,
    pub kind: String,
    pub slug: String,
    pub title: String,
    pub summary: String,
    pub status: String,
    pub tags: Vec<String>,
    pub snippet: String,
    pub score: f64,
    pub lexical_score: f64,
    pub vector_score: f64,
    pub graph: bool,
    pub reason: String,
}
