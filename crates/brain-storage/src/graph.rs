use std::collections::HashMap;

use brain_core::{BrainError, GraphNeighbor, GraphStats, new_id};
use rusqlite::{OptionalExtension, params};

use crate::{Storage, storage_err};

impl Storage {
    pub fn sync_knowledge_graph(&self, brain_key: &str) -> Result<GraphStats, BrainError> {
        let brain_id = self.resolve_brain_id(brain_key)?;
        let tx = self
            .connection()
            .unchecked_transaction()
            .map_err(storage_err)?;
        tx.execute(
            "DELETE FROM graph_edges WHERE brain_id = ?1 AND graph = 'knowledge'",
            params![brain_id],
        )
        .map_err(storage_err)?;
        tx.execute(
            "DELETE FROM graph_nodes WHERE brain_id = ?1 AND graph = 'knowledge'",
            params![brain_id],
        )
        .map_err(storage_err)?;

        let items: Vec<(String, String, String)> = {
            let mut stmt = tx
                .prepare(
                    "SELECT id, type, title FROM knowledge_items
                     WHERE brain_id = ?1 AND deleted_at IS NULL",
                )
                .map_err(storage_err)?;
            let mut rows = stmt.query(params![brain_id]).map_err(storage_err)?;
            let mut items = Vec::new();
            while let Some(row) = rows.next().map_err(storage_err)? {
                items.push((
                    row.get(0).map_err(storage_err)?,
                    row.get(1).map_err(storage_err)?,
                    row.get(2).map_err(storage_err)?,
                ));
            }
            items
        };
        for (item_id, kind, title) in items {
            tx.execute(
                "INSERT INTO graph_nodes (id, brain_id, graph, kind, ref_id, label)
                 VALUES (?1, ?2, 'knowledge', ?3, ?4, ?5)",
                params![new_id(), brain_id, kind, item_id, title],
            )
            .map_err(storage_err)?;
        }

        let relations: Vec<(String, String, String, f64, String)> = {
            let mut stmt = tx
                .prepare(
                    "SELECT source_id, target_id, relation_type, confidence, origin
                     FROM knowledge_relations WHERE brain_id = ?1",
                )
                .map_err(storage_err)?;
            let mut rows = stmt.query(params![brain_id]).map_err(storage_err)?;
            let mut relations = Vec::new();
            while let Some(row) = rows.next().map_err(storage_err)? {
                relations.push((
                    row.get(0).map_err(storage_err)?,
                    row.get(1).map_err(storage_err)?,
                    row.get(2).map_err(storage_err)?,
                    row.get(3).map_err(storage_err)?,
                    row.get(4).map_err(storage_err)?,
                ));
            }
            relations
        };
        for (source, target, relation, confidence, origin) in relations {
            let source_node = node_id(&tx, &brain_id, &source)?;
            let target_node = node_id(&tx, &brain_id, &target)?;
            if let (Some(source_node), Some(target_node)) = (source_node, target_node) {
                tx.execute(
                    "INSERT OR IGNORE INTO graph_edges
                     (id, brain_id, graph, source_node_id, target_node_id, relation,
                      confidence, origin, metadata)
                     VALUES (?1, ?2, 'knowledge', ?3, ?4, ?5, ?6, ?7, '{}')",
                    params![
                        new_id(),
                        brain_id,
                        source_node,
                        target_node,
                        relation,
                        confidence,
                        origin
                    ],
                )
                .map_err(storage_err)?;
            }
        }
        tx.commit().map_err(storage_err)?;
        self.graph_stats(brain_key)
    }

    pub fn graph_stats(&self, brain_key: &str) -> Result<GraphStats, BrainError> {
        let brain_id = self.resolve_brain_id(brain_key)?;
        let nodes: i64 = self
            .connection()
            .query_row(
                "SELECT COUNT(*) FROM graph_nodes
                 WHERE brain_id = ?1 AND graph = 'knowledge'",
                params![brain_id],
                |row| row.get(0),
            )
            .map_err(storage_err)?;
        let edges: i64 = self
            .connection()
            .query_row(
                "SELECT COUNT(*) FROM graph_edges
                 WHERE brain_id = ?1 AND graph = 'knowledge'",
                params![brain_id],
                |row| row.get(0),
            )
            .map_err(storage_err)?;
        Ok(GraphStats { nodes, edges })
    }

    pub fn graph_neighbors(
        &self,
        brain_key: &str,
        key: &str,
        depth: u32,
    ) -> Result<Vec<GraphNeighbor>, BrainError> {
        let item = self.get_item(brain_key, key)?;
        if depth == 0 {
            return Ok(Vec::new());
        }
        let depth = i64::from(depth.min(5));
        let mut stmt = self
            .connection()
            .prepare(
                "WITH RECURSIVE walk(node_id, depth, relation) AS (
                   SELECT id, 0, '' FROM graph_nodes
                   WHERE brain_id = ?1 AND graph = 'knowledge' AND ref_id = ?2
                   UNION ALL
                   SELECT CASE WHEN e.source_node_id = w.node_id
                               THEN e.target_node_id ELSE e.source_node_id END,
                          w.depth + 1, e.relation
                   FROM walk w
                   JOIN graph_edges e ON e.brain_id = ?1 AND e.graph = 'knowledge'
                     AND (e.source_node_id = w.node_id OR e.target_node_id = w.node_id)
                   WHERE w.depth < ?3
                 )
                 SELECT n.ref_id, n.kind, n.label, w.depth, w.relation
                 FROM walk w JOIN graph_nodes n ON n.id = w.node_id
                 WHERE w.depth > 0 AND n.ref_id <> ?2
                 ORDER BY w.depth, n.label",
            )
            .map_err(storage_err)?;
        let mut rows = stmt
            .query(params![item.brain_id, item.id, depth])
            .map_err(storage_err)?;
        let mut found: HashMap<String, GraphNeighbor> = HashMap::new();
        while let Some(row) = rows.next().map_err(storage_err)? {
            let id: String = row.get(0).map_err(storage_err)?;
            if found.contains_key(&id) {
                continue;
            }
            let kind: String = row.get(1).map_err(storage_err)?;
            found.insert(
                id.clone(),
                GraphNeighbor {
                    id,
                    title: row.get(2).map_err(storage_err)?,
                    kind: kind.parse().map_err(BrainError::Storage)?,
                    relation: row.get(4).map_err(storage_err)?,
                    depth: row.get::<_, i64>(3).map_err(storage_err)? as u32,
                },
            );
        }
        let mut neighbors: Vec<GraphNeighbor> = found.into_values().collect();
        neighbors.sort_by(|left, right| {
            left.depth
                .cmp(&right.depth)
                .then_with(|| left.title.cmp(&right.title))
        });
        Ok(neighbors)
    }
}

fn node_id(
    tx: &rusqlite::Transaction<'_>,
    brain_id: &str,
    item_id: &str,
) -> Result<Option<String>, BrainError> {
    tx.query_row(
        "SELECT id FROM graph_nodes
         WHERE brain_id = ?1 AND graph = 'knowledge' AND ref_id = ?2",
        params![brain_id, item_id],
        |row| row.get(0),
    )
    .optional()
    .map_err(storage_err)
}
