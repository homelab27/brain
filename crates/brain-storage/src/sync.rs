use brain_core::{BrainError, JobInfo, ScanSnapshotInfo, new_id};
use rusqlite::{OptionalExtension, params, params_from_iter, types::Value};

use crate::{Storage, storage_err};

impl Storage {
    pub fn last_snapshot(
        &self,
        repository_id: &str,
    ) -> Result<Option<ScanSnapshotInfo>, BrainError> {
        self.connection()
            .query_row(
                "SELECT id, branch, commit_hash, working_tree_hash FROM scan_snapshots
                 WHERE repository_id = ?1 ORDER BY started_at DESC LIMIT 1",
                params![repository_id],
                |row| {
                    Ok(ScanSnapshotInfo {
                        id: row.get(0)?,
                        branch: row.get(1)?,
                        commit_hash: row.get(2)?,
                        working_tree_hash: row.get(3)?,
                    })
                },
            )
            .optional()
            .map_err(storage_err)
    }

    pub fn update_repository_branch(
        &self,
        repository_id: &str,
        name: &str,
        head: Option<&str>,
    ) -> Result<(), BrainError> {
        let is_default: bool = self
            .connection()
            .query_row(
                "SELECT default_branch = ?2 FROM repositories WHERE id = ?1",
                params![repository_id, name],
                |row| row.get(0),
            )
            .map_err(storage_err)?;
        self.connection()
            .execute(
                "INSERT INTO repository_branches
                 (id, repository_id, name, head_commit, is_default)
                 VALUES (?1, ?2, ?3, ?4, ?5)
                 ON CONFLICT(repository_id, name) DO UPDATE SET
                   head_commit = excluded.head_commit,
                   is_default = excluded.is_default,
                   updated_at = strftime('%Y-%m-%dT%H:%M:%fZ','now')",
                params![new_id(), repository_id, name, head, is_default],
            )
            .map_err(storage_err)?;
        Ok(())
    }

    pub fn start_job(
        &self,
        brain_key: &str,
        kind: &str,
        payload: serde_json::Value,
    ) -> Result<String, BrainError> {
        let brain_id = self.resolve_brain_id(brain_key)?;
        let payload = serde_json::to_string(&payload)
            .map_err(|error| BrainError::Invalid(error.to_string()))?;
        let id = new_id();
        self.connection()
            .execute(
                "INSERT INTO jobs
                 (id, brain_id, kind, status, payload, started_at)
                 VALUES (?1, ?2, ?3, 'running', ?4, strftime('%Y-%m-%dT%H:%M:%fZ','now'))",
                params![id, brain_id, kind, payload],
            )
            .map_err(storage_err)?;
        Ok(id)
    }

    pub fn finish_job(
        &self,
        id: &str,
        success: bool,
        result: Option<&serde_json::Value>,
        error: Option<&str>,
    ) -> Result<(), BrainError> {
        let status = if success { "succeeded" } else { "failed" };
        let result = result.map(|value| value.to_string());
        self.connection()
            .execute(
                "UPDATE jobs SET status = ?1, result = ?2, error = ?3,
                 finished_at = strftime('%Y-%m-%dT%H:%M:%fZ','now'),
                 updated_at = strftime('%Y-%m-%dT%H:%M:%fZ','now')
                 WHERE id = ?4",
                params![status, result, error, id],
            )
            .map_err(storage_err)?;
        Ok(())
    }

    pub fn list_jobs(
        &self,
        brain_key: &str,
        status: Option<&str>,
        limit: usize,
    ) -> Result<Vec<JobInfo>, BrainError> {
        let brain_id = self.resolve_brain_id(brain_key)?;
        let mut sql = String::from(
            "SELECT id, kind, status, created_at, finished_at, error FROM jobs
             WHERE brain_id = ?1",
        );
        let mut values = vec![Value::Text(brain_id)];
        if let Some(status) = status {
            sql.push_str(" AND status = ?");
            values.push(Value::Text(status.to_string()));
        }
        sql.push_str(" ORDER BY created_at DESC LIMIT ?");
        values.push(Value::Integer(limit as i64));
        let mut stmt = self.connection().prepare(&sql).map_err(storage_err)?;
        let mut rows = stmt.query(params_from_iter(values)).map_err(storage_err)?;
        let mut jobs = Vec::new();
        while let Some(row) = rows.next().map_err(storage_err)? {
            jobs.push(JobInfo {
                id: row.get(0).map_err(storage_err)?,
                kind: row.get(1).map_err(storage_err)?,
                status: row.get(2).map_err(storage_err)?,
                created_at: row.get(3).map_err(storage_err)?,
                finished_at: row.get(4).map_err(storage_err)?,
                error: row.get(5).map_err(storage_err)?,
            });
        }
        Ok(jobs)
    }
}
