use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct ScanSnapshotInfo {
    pub id: String,
    pub branch: String,
    pub commit_hash: Option<String>,
    pub working_tree_hash: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct SyncReport {
    pub repository: String,
    pub branch: String,
    pub commit: Option<String>,
    pub changed_files: i64,
    pub removed_files: i64,
    pub unchanged_files: i64,
    pub skipped_files: i64,
    pub commits: i64,
    pub snapshot_id: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct JobInfo {
    pub id: String,
    pub kind: String,
    pub status: String,
    pub created_at: String,
    pub finished_at: Option<String>,
    pub error: Option<String>,
}
