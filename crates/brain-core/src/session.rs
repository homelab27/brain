use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SessionStatus {
    Open,
    Closed,
}

impl SessionStatus {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Open => "open",
            Self::Closed => "closed",
        }
    }
}

impl std::str::FromStr for SessionStatus {
    type Err = String;

    fn from_str(value: &str) -> Result<Self, Self::Err> {
        match value.trim() {
            "open" => Ok(Self::Open),
            "closed" => Ok(Self::Closed),
            other => Err(format!("estado de sesión inválido: '{other}'")),
        }
    }
}

impl std::fmt::Display for SessionStatus {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(self.as_str())
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct Session {
    pub id: String,
    pub brain_id: String,
    pub goal: String,
    pub agent: Option<String>,
    pub client: Option<String>,
    pub status: SessionStatus,
    pub summary: Option<String>,
    pub started_at: String,
    pub closed_at: Option<String>,
    pub metadata: serde_json::Value,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct SessionEvent {
    pub id: String,
    pub session_id: String,
    pub seq: i64,
    pub kind: String,
    pub payload: serde_json::Value,
    pub created_at: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct SessionSummary {
    pub id: String,
    pub session_id: String,
    pub goal: String,
    pub done: Vec<String>,
    pub discovered: Vec<String>,
    pub decided: Vec<String>,
    pub pending: Vec<String>,
    pub notes: String,
    pub created_at: String,
}

#[derive(Debug, Clone, Default)]
pub struct SessionSummaryInput {
    pub goal: String,
    pub done: Vec<String>,
    pub discovered: Vec<String>,
    pub decided: Vec<String>,
    pub pending: Vec<String>,
    pub notes: String,
}
