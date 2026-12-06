use std::collections::HashMap;

use brain_core::{BrainError, CommitGraphStats, CommitInfo, new_id};
use rusqlite::params;

use crate::{Storage, storage_err};

impl Storage {
    pub fn ingest_commits(
        &self,
        brain_key: &str,
        repository_id: &str,
        commits: &[CommitInfo],
    ) -> Result<CommitGraphStats, BrainError> {
        let brain_id = self.resolve_brain_id(brain_key)?;
        let exists: bool = self
            .connection()
            .query_row(
                "SELECT EXISTS(SELECT 1 FROM repositories
                 WHERE id = ?1 AND brain_id = ?2)",
                params![repository_id, brain_id],
                |row| row.get(0),
            )
            .map_err(storage_err)?;
        if !exists {
            return Err(BrainError::NotFound(format!(
                "repositorio '{repository_id}'"
            )));
        }
        let tx = self
            .connection()
            .unchecked_transaction()
            .map_err(storage_err)?;
        tx.execute(
            "DELETE FROM graph_nodes
             WHERE brain_id = ?1 AND graph = 'commit' AND ref_id IN
               (SELECT commit_hash FROM repository_commits WHERE repository_id = ?2)",
            params![brain_id, repository_id],
        )
        .map_err(storage_err)?;

        let mut nodes: HashMap<String, String> = HashMap::new();
        for commit in commits {
            let parent = commit.parents.first().cloned();
            let metadata = serde_json::to_string(&serde_json::json!({
                "parents": commit.parents
            }))
            .map_err(|error| BrainError::Storage(error.to_string()))?;
            tx.execute(
                "INSERT INTO repository_commits
                 (id, repository_id, commit_hash, parent_hash, author, committed_at,
                  summary, metadata)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8)
                 ON CONFLICT(repository_id, commit_hash) DO UPDATE SET
                   parent_hash = excluded.parent_hash,
                   author = excluded.author,
                   committed_at = excluded.committed_at,
                   summary = excluded.summary,
                   metadata = excluded.metadata",
                params![
                    new_id(),
                    repository_id,
                    commit.hash,
                    parent,
                    commit.author,
                    commit.committed_at,
                    commit.summary,
                    metadata
                ],
            )
            .map_err(storage_err)?;
            tx.execute(
                "INSERT INTO graph_nodes (id, brain_id, graph, kind, ref_id, label)
                 VALUES (?1, ?2, 'commit', 'commit', ?3, ?4)
                 ON CONFLICT(brain_id, graph, ref_id) DO UPDATE SET label = excluded.label",
                params![new_id(), brain_id, commit.hash, commit.summary],
            )
            .map_err(storage_err)?;
            let node_id: String = tx
                .query_row(
                    "SELECT id FROM graph_nodes
                     WHERE brain_id = ?1 AND graph = 'commit' AND ref_id = ?2",
                    params![brain_id, commit.hash],
                    |row| row.get(0),
                )
                .map_err(storage_err)?;
            nodes.insert(commit.hash.clone(), node_id);
        }
        for commit in commits {
            for parent in &commit.parents {
                if let (Some(source), Some(target)) = (nodes.get(&commit.hash), nodes.get(parent)) {
                    tx.execute(
                        "INSERT OR IGNORE INTO graph_edges
                         (id, brain_id, graph, source_node_id, target_node_id, relation,
                          confidence, origin, metadata)
                         VALUES (?1, ?2, 'commit', ?3, ?4, 'PARENT', 1.0, 'scan', '{}')",
                        params![new_id(), brain_id, source, target],
                    )
                    .map_err(storage_err)?;
                }
            }
        }
        tx.commit().map_err(storage_err)?;
        self.commit_graph_stats(brain_key)
    }

    pub fn commit_graph_stats(&self, brain_key: &str) -> Result<CommitGraphStats, BrainError> {
        let brain_id = self.resolve_brain_id(brain_key)?;
        let nodes: i64 = self
            .connection()
            .query_row(
                "SELECT COUNT(*) FROM graph_nodes
                 WHERE brain_id = ?1 AND graph = 'commit'",
                params![brain_id],
                |row| row.get(0),
            )
            .map_err(storage_err)?;
        let edges: i64 = self
            .connection()
            .query_row(
                "SELECT COUNT(*) FROM graph_edges
                 WHERE brain_id = ?1 AND graph = 'commit'",
                params![brain_id],
                |row| row.get(0),
            )
            .map_err(storage_err)?;
        Ok(CommitGraphStats {
            commits: nodes,
            nodes,
            edges,
        })
    }

    pub fn list_commits(
        &self,
        brain_key: &str,
        limit: usize,
    ) -> Result<Vec<CommitInfo>, BrainError> {
        let brain_id = self.resolve_brain_id(brain_key)?;
        let mut stmt = self
            .connection()
            .prepare(
                "SELECT rc.commit_hash, rc.parent_hash, rc.author, rc.committed_at,
                        rc.summary, rc.metadata
                 FROM repository_commits rc
                 JOIN repositories r ON r.id = rc.repository_id
                 WHERE r.brain_id = ?1
                 ORDER BY rc.committed_at DESC LIMIT ?2",
            )
            .map_err(storage_err)?;
        let mut rows = stmt
            .query(params![brain_id, limit as i64])
            .map_err(storage_err)?;
        let mut commits = Vec::new();
        while let Some(row) = rows.next().map_err(storage_err)? {
            let parent_hash: Option<String> = row.get(1).map_err(storage_err)?;
            let metadata: String = row.get(5).map_err(storage_err)?;
            let parents: Vec<String> = serde_json::from_str::<serde_json::Value>(&metadata)
                .ok()
                .and_then(|value| {
                    value.get("parents").and_then(|parents| {
                        parents.as_array().map(|items| {
                            items
                                .iter()
                                .filter_map(|item| item.as_str().map(str::to_string))
                                .collect()
                        })
                    })
                })
                .filter(|parents: &Vec<String>| !parents.is_empty())
                .or_else(|| parent_hash.map(|parent| vec![parent]))
                .unwrap_or_default();
            commits.push(CommitInfo {
                hash: row.get(0).map_err(storage_err)?,
                parents,
                author: row.get(2).map_err(storage_err)?,
                committed_at: row.get(3).map_err(storage_err)?,
                summary: row.get(4).map_err(storage_err)?,
            });
        }
        Ok(commits)
    }
}
