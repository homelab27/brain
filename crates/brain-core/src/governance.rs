use serde::{Deserialize, Serialize};
use serde_json::Value;

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct DoctorFinding {
    pub id: String,
    pub rule_id: String,
    pub severity: String,
    pub item_id: Option<String>,
    pub message: String,
    pub evidence: Value,
    pub proposal: Value,
    pub confidence: f64,
    pub requires_approval: bool,
    pub status: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct DoctorReport {
    pub id: String,
    pub status: String,
    pub stats: Value,
    pub findings: Vec<DoctorFinding>,
    pub started_at: String,
    pub finished_at: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct CuratorProposal {
    pub id: String,
    pub kind: String,
    pub status: String,
    pub item_id: Option<String>,
    pub diff: String,
    pub reason: String,
    pub evidence: Value,
    pub impact: String,
    pub author: Option<String>,
    pub base_revision: Option<u32>,
    pub created_at: String,
    pub applied_at: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct AuditEvent {
    pub id: String,
    pub actor: Option<String>,
    pub action: String,
    pub object_type: String,
    pub object_id: Option<String>,
    pub before_state: Value,
    pub after_state: Value,
    pub origin: Option<String>,
    pub created_at: String,
}
