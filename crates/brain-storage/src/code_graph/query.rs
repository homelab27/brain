use std::collections::HashMap;

use brain_core::{BrainError, CodeGraphStats, GraphImpactNode};
use rusqlite::params;

use crate::{Storage, storage_err};

impl Storage {
    pub fn code_graph_stats(&self, brain_key: &str) -> Result<CodeGraphStats, BrainError> {
        let brain_id = self.resolve_brain_id(brain_key)?;
        let nodes: i64 = self
            .connection()
            .query_row(
                "SELECT COUNT(*) FROM graph_nodes
                 WHERE brain_id = ?1 AND graph = 'code'",
                params![brain_id],
                |row| row.get(0),
            )
            .map_err(storage_err)?;
        let edges: i64 = self
            .connection()
            .query_row(
                "SELECT COUNT(*) FROM graph_edges
                 WHERE brain_id = ?1 AND graph = 'code'",
                params![brain_id],
                |row| row.get(0),
            )
            .map_err(storage_err)?;
        Ok(CodeGraphStats { nodes, edges })
    }

    pub fn impact_nodes(
        &self,
        brain_key: &str,
        target: &str,
        depth: u32,
    ) -> Result<Vec<GraphImpactNode>, BrainError> {
        self.traverse(brain_key, target, depth, true)
    }

    pub fn dependency_nodes(
        &self,
        brain_key: &str,
        target: &str,
        depth: u32,
    ) -> Result<Vec<GraphImpactNode>, BrainError> {
        self.traverse(brain_key, target, depth, false)
    }

    fn traverse(
        &self,
        brain_key: &str,
        target: &str,
        depth: u32,
        reverse: bool,
    ) -> Result<Vec<GraphImpactNode>, BrainError> {
        let brain_id = self.resolve_brain_id(brain_key)?;
        let exists: i64 = self
            .connection()
            .query_row(
                "SELECT COUNT(*) FROM graph_nodes
                 WHERE brain_id = ?1 AND graph = 'code' AND (ref_id = ?2 OR label = ?2)",
                params![brain_id, target],
                |row| row.get(0),
            )
            .map_err(storage_err)?;
        if exists == 0 {
            return Err(BrainError::NotFound(format!("nodo de código '{target}'")));
        }
        let depth = i64::from(depth.clamp(1, 5));
        let (join, next) = if reverse {
            ("e.target_node_id = w.node_id", "e.source_node_id")
        } else {
            ("e.source_node_id = w.node_id", "e.target_node_id")
        };
        let sql = format!(
            "WITH RECURSIVE walk(node_id, depth, relation) AS (
               SELECT id, 0, '' FROM graph_nodes
               WHERE brain_id = ?1 AND graph = 'code' AND (ref_id = ?2 OR label = ?2)
               UNION ALL
               SELECT {next}, w.depth + 1, e.relation
               FROM walk w
               JOIN graph_edges e ON e.brain_id = ?1 AND e.graph = 'code' AND {join}
               WHERE w.depth < ?3
             )
             SELECT n.id, n.label, n.kind, w.relation, w.depth
             FROM walk w JOIN graph_nodes n ON n.id = w.node_id
             WHERE w.depth > 0
             ORDER BY w.depth"
        );
        let mut stmt = self.connection().prepare(&sql).map_err(storage_err)?;
        let mut rows = stmt
            .query(params![brain_id, target, depth])
            .map_err(storage_err)?;
        let mut found: HashMap<String, GraphImpactNode> = HashMap::new();
        while let Some(row) = rows.next().map_err(storage_err)? {
            let id: String = row.get(0).map_err(storage_err)?;
            if found.contains_key(&id) {
                continue;
            }
            found.insert(
                id.clone(),
                GraphImpactNode {
                    id,
                    label: row.get(1).map_err(storage_err)?,
                    kind: row.get(2).map_err(storage_err)?,
                    relation: row.get(3).map_err(storage_err)?,
                    depth: row.get::<_, i64>(4).map_err(storage_err)? as u32,
                },
            );
        }
        let mut nodes: Vec<GraphImpactNode> = found.into_values().collect();
        nodes.sort_by(|left, right| {
            left.depth
                .cmp(&right.depth)
                .then_with(|| left.label.cmp(&right.label))
        });
        Ok(nodes)
    }
}
