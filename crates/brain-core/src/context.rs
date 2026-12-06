use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct ContextRequest {
    pub task: String,
    pub budget_tokens: u32,
    pub branch: Option<String>,
    pub commit: Option<String>,
    pub include_code: bool,
    pub max_candidates: usize,
}

impl Default for ContextRequest {
    fn default() -> Self {
        Self {
            task: String::new(),
            budget_tokens: 6000,
            branch: None,
            commit: None,
            include_code: true,
            max_candidates: 40,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct ContextItem {
    pub id: String,
    pub kind: String,
    pub title: String,
    pub summary: String,
    pub content: String,
    pub score: f64,
    pub status: String,
    pub tags: Vec<String>,
    pub path: Option<String>,
    pub reason: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct ContextExclusion {
    pub id: String,
    pub title: String,
    pub reason: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct ContextPack {
    pub id: String,
    pub brain: String,
    pub task: String,
    pub branch: Option<String>,
    pub commit: Option<String>,
    pub budget_tokens: u32,
    pub estimated_tokens: u32,
    pub over_budget: bool,
    pub constraints: Vec<ContextItem>,
    pub knowledge: Vec<ContextItem>,
    pub code: Vec<ContextItem>,
    pub excluded: Vec<ContextExclusion>,
    pub warnings: Vec<String>,
    pub created_at: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct ContextPackInfo {
    pub id: String,
    pub task: String,
    pub budget_tokens: u32,
    pub estimated_tokens: u32,
    pub created_at: String,
}

pub fn estimate_tokens(text: &str) -> u32 {
    ((text.chars().count() as f64) / 4.0).ceil() as u32
}
