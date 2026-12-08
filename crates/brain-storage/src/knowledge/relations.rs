use brain_core::{
    BrainError, KnowledgeRelation, KnowledgeSource, RelationOrigin, RelationType, SourceKind,
    new_id,
};
use rusqlite::{OptionalExtension, params};

use super::{ensure_tag, upsert_graph_node};
use crate::{Storage, storage_err};

pub struct NewSource<'a> {
    pub kind: SourceKind,
    pub path: Option<&'a str>,
    pub symbol: Option<&'a str>,
    pub start_line: Option<i64>,
    pub end_line: Option<i64>,
    pub commit_hash: Option<&'a str>,
    pub content_hash: Option<&'a str>,
    pub url: Option<&'a str>,
    pub metadata: serde_json::Value,
}

impl<'a> NewSource<'a> {
    pub fn new(kind: SourceKind) -> Self {
        Self {
            kind,
            path: None,
            symbol: None,
            start_line: None,
            end_line: None,
            commit_hash: None,
            content_hash: None,
            url: None,
            metadata: serde_json::json!({}),
        }
    }
}

impl Storage {
    pub fn add_item_source(
        &self,
        brain_key: &str,
        key: &str,
        input: NewSource<'_>,
    ) -> Result<KnowledgeSource, BrainError> {
        let brain_id = self.resolve_brain_id(brain_key)?;
        let item = self.find_item(&brain_id, key)?;
        if input.path.is_none()
            && input.symbol.is_none()
            && input.commit_hash.is_none()
            && input.url.is_none()
        {
            return Err(BrainError::Invalid(
                "la fuente necesita path, symbol, commit o url".into(),
            ));
        }
        let metadata = serde_json::to_string(&input.metadata)
            .map_err(|error| BrainError::Invalid(error.to_string()))?;
        let id = new_id();
        self.connection()
            .execute(
                "INSERT INTO knowledge_sources
                 (id, item_id, kind, path, symbol, start_line, end_line, commit_hash,
                  content_hash, url, metadata)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11)",
                params![
                    id,
                    item.id,
                    input.kind.as_str(),
                    input.path,
                    input.symbol,
                    input.start_line,
                    input.end_line,
                    input.commit_hash,
                    input.content_hash,
                    input.url,
                    metadata
                ],
            )
            .map_err(storage_err)?;
        self.source_by_id(&id)
    }

    pub fn item_sources(
        &self,
        brain_key: &str,
        key: &str,
    ) -> Result<Vec<KnowledgeSource>, BrainError> {
        let brain_id = self.resolve_brain_id(brain_key)?;
        let item = self.find_item(&brain_id, key)?;
        let mut stmt = self
            .connection()
            .prepare(
                "SELECT id, item_id, kind, path, symbol, start_line, end_line, commit_hash,
                        content_hash, url, metadata, created_at
                 FROM knowledge_sources WHERE item_id = ?1 ORDER BY created_at",
            )
            .map_err(storage_err)?;
        let mut rows = stmt.query(params![item.id]).map_err(storage_err)?;
        let mut sources = Vec::new();
        while let Some(row) = rows.next().map_err(storage_err)? {
            sources.push(row_to_source(row).map_err(storage_err)?);
        }
        Ok(sources)
    }

    pub fn add_relation(
        &self,
        brain_key: &str,
        source_key: &str,
        target_key: &str,
        relation_type: RelationType,
        confidence: f64,
        origin: RelationOrigin,
    ) -> Result<KnowledgeRelation, BrainError> {
        if !(0.0..=1.0).contains(&confidence) {
            return Err(BrainError::Invalid(
                "la confianza debe estar entre 0 y 1".into(),
            ));
        }
        let brain_id = self.resolve_brain_id(brain_key)?;
        let source = self.find_item(&brain_id, source_key)?;
        let target = self.find_item(&brain_id, target_key)?;
        if source.id == target.id {
            return Err(BrainError::Invalid(
                "una relación no puede apuntar al mismo item".into(),
            ));
        }
        if relation_type == RelationType::Supersedes
            && self.supersedes_reaches(&brain_id, &target.id, &source.id, None)?
        {
            return Err(BrainError::Conflict(
                "la relación supersedes crearía un ciclo".into(),
            ));
        }
        let exists: bool = self
            .connection()
            .query_row(
                "SELECT EXISTS(SELECT 1 FROM knowledge_relations
                 WHERE brain_id = ?1 AND source_id = ?2 AND target_id = ?3 AND relation_type = ?4)",
                params![brain_id, source.id, target.id, relation_type.as_str()],
                |row| row.get(0),
            )
            .map_err(storage_err)?;
        if exists {
            return Err(BrainError::Conflict("la relación ya existe".into()));
        }
        let metadata = serde_json::json!({}).to_string();
        let id = new_id();
        let tx = self
            .connection()
            .unchecked_transaction()
            .map_err(storage_err)?;
        tx.execute(
            "INSERT INTO knowledge_relations
             (id, brain_id, source_id, target_id, relation_type, confidence, origin, metadata)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8)",
            params![
                id,
                brain_id,
                source.id,
                target.id,
                relation_type.as_str(),
                confidence,
                origin.as_str(),
                metadata
            ],
        )
        .map_err(storage_err)?;
        upsert_graph_node(&tx, &brain_id, &source.id, source.kind, &source.title)?;
        upsert_graph_node(&tx, &brain_id, &target.id, target.kind, &target.title)?;
        let source_node: String = tx
            .query_row(
                "SELECT id FROM graph_nodes
                 WHERE brain_id = ?1 AND graph = 'knowledge' AND ref_id = ?2",
                params![brain_id, source.id],
                |row| row.get(0),
            )
            .map_err(storage_err)?;
        let target_node: String = tx
            .query_row(
                "SELECT id FROM graph_nodes
                 WHERE brain_id = ?1 AND graph = 'knowledge' AND ref_id = ?2",
                params![brain_id, target.id],
                |row| row.get(0),
            )
            .map_err(storage_err)?;
        tx.execute(
            "INSERT OR IGNORE INTO graph_edges
             (id, brain_id, graph, source_node_id, target_node_id, relation, confidence,
              origin, metadata)
             VALUES (?1, ?2, 'knowledge', ?3, ?4, ?5, ?6, ?7, '{}')",
            params![
                new_id(),
                brain_id,
                source_node,
                target_node,
                relation_type.as_str(),
                confidence,
                origin.as_str()
            ],
        )
        .map_err(storage_err)?;
        tx.commit().map_err(storage_err)?;
        self.relation_by_id(&id)
    }

    pub fn item_relations(
        &self,
        brain_key: &str,
        key: &str,
    ) -> Result<Vec<KnowledgeRelation>, BrainError> {
        let brain_id = self.resolve_brain_id(brain_key)?;
        let item = self.find_item(&brain_id, key)?;
        let mut stmt = self
            .connection()
            .prepare(
                "SELECT id, brain_id, source_id, target_id, relation_type, confidence,
                        origin, metadata, created_at
                 FROM knowledge_relations
                 WHERE brain_id = ?1 AND (source_id = ?2 OR target_id = ?2)
                 ORDER BY created_at DESC",
            )
            .map_err(storage_err)?;
        let mut rows = stmt
            .query(params![brain_id, item.id])
            .map_err(storage_err)?;
        let mut relations = Vec::new();
        while let Some(row) = rows.next().map_err(storage_err)? {
            relations.push(row_to_relation(row).map_err(storage_err)?);
        }
        Ok(relations)
    }

    pub fn delete_relation(&self, brain_key: &str, id: &str) -> Result<(), BrainError> {
        let brain_id = self.resolve_brain_id(brain_key)?;
        let relation: Option<(String, String, String)> = self
            .connection()
            .query_row(
                "SELECT source_id, target_id, relation_type FROM knowledge_relations
                 WHERE id = ?1 AND brain_id = ?2",
                params![id, brain_id],
                |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?)),
            )
            .optional()
            .map_err(storage_err)?;
        let Some((source_id, target_id, relation_type)) = relation else {
            return Err(BrainError::NotFound(format!("relación '{id}'")));
        };
        self.connection()
            .execute(
                "DELETE FROM knowledge_relations WHERE id = ?1 AND brain_id = ?2",
                params![id, brain_id],
            )
            .map_err(storage_err)?;
        self.connection()
            .execute(
                "DELETE FROM graph_edges
                 WHERE brain_id = ?1 AND graph = 'knowledge' AND relation = ?2
                   AND source_node_id = (SELECT id FROM graph_nodes
                     WHERE brain_id = ?1 AND graph = 'knowledge' AND ref_id = ?3)
                   AND target_node_id = (SELECT id FROM graph_nodes
                     WHERE brain_id = ?1 AND graph = 'knowledge' AND ref_id = ?4)",
                params![brain_id, relation_type, source_id, target_id],
            )
            .map_err(storage_err)?;
        Ok(())
    }

    pub fn update_relation(
        &self,
        brain_key: &str,
        id: &str,
        relation_type: Option<RelationType>,
        confidence: Option<f64>,
    ) -> Result<KnowledgeRelation, BrainError> {
        let brain_id = self.resolve_brain_id(brain_key)?;
        let current: Option<(String, String, String, f64)> = self
            .connection()
            .query_row(
                "SELECT source_id, target_id, relation_type, confidence
                 FROM knowledge_relations WHERE id = ?1 AND brain_id = ?2",
                params![id, brain_id],
                |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?, row.get(3)?)),
            )
            .optional()
            .map_err(storage_err)?;
        let Some((source_id, target_id, current_type, current_confidence)) = current else {
            return Err(BrainError::NotFound(format!("relación '{id}'")));
        };
        let old_type: RelationType = current_type.parse().map_err(BrainError::Storage)?;
        let new_type = relation_type.unwrap_or(old_type);
        let new_confidence = confidence.unwrap_or(current_confidence);
        if !(0.0..=1.0).contains(&new_confidence) {
            return Err(BrainError::Invalid(
                "la confianza debe estar entre 0 y 1".into(),
            ));
        }
        if new_type != old_type {
            let duplicate: bool = self
                .connection()
                .query_row(
                    "SELECT EXISTS(SELECT 1 FROM knowledge_relations
                     WHERE brain_id = ?1 AND source_id = ?2 AND target_id = ?3
                       AND relation_type = ?4 AND id <> ?5)",
                    params![brain_id, source_id, target_id, new_type.as_str(), id],
                    |row| row.get(0),
                )
                .map_err(storage_err)?;
            if duplicate {
                return Err(BrainError::Conflict("la relación ya existe".into()));
            }
            if new_type == RelationType::Supersedes
                && self.supersedes_reaches(&brain_id, &target_id, &source_id, Some(id))?
            {
                return Err(BrainError::Conflict(
                    "la relación supersedes crearía un ciclo".into(),
                ));
            }
        }
        let tx = self
            .connection()
            .unchecked_transaction()
            .map_err(storage_err)?;
        tx.execute(
            "UPDATE knowledge_relations
             SET relation_type = ?1, confidence = ?2
             WHERE id = ?3 AND brain_id = ?4",
            params![new_type.as_str(), new_confidence, id, brain_id],
        )
        .map_err(storage_err)?;
        tx.execute(
            "UPDATE graph_edges
             SET relation = ?1, confidence = ?2
             WHERE brain_id = ?3 AND graph = 'knowledge' AND relation = ?4
               AND source_node_id = (SELECT id FROM graph_nodes
                 WHERE brain_id = ?3 AND graph = 'knowledge' AND ref_id = ?5)
               AND target_node_id = (SELECT id FROM graph_nodes
                 WHERE brain_id = ?3 AND graph = 'knowledge' AND ref_id = ?6)",
            params![
                new_type.as_str(),
                new_confidence,
                brain_id,
                old_type.as_str(),
                source_id,
                target_id
            ],
        )
        .map_err(storage_err)?;
        tx.commit().map_err(storage_err)?;
        self.relation_by_id(id)
    }

    fn supersedes_reaches(
        &self,
        brain_id: &str,
        from: &str,
        target: &str,
        exclude: Option<&str>,
    ) -> Result<bool, BrainError> {
        let excluded = exclude.unwrap_or("");
        self.connection()
            .query_row(
                "WITH RECURSIVE reach(id) AS (
                   SELECT target_id FROM knowledge_relations
                   WHERE brain_id = ?1 AND source_id = ?2
                     AND relation_type = 'supersedes'
                     AND (?4 = '' OR id <> ?4)
                   UNION
                   SELECT r.target_id FROM knowledge_relations r
                   JOIN reach ON r.source_id = reach.id
                   WHERE r.brain_id = ?1 AND r.relation_type = 'supersedes'
                     AND (?4 = '' OR r.id <> ?4)
                 )
                 SELECT EXISTS(SELECT 1 FROM reach WHERE id = ?3)",
                params![brain_id, from, target, excluded],
                |row| row.get(0),
            )
            .map_err(storage_err)
    }

    pub fn add_item_tag(
        &self,
        brain_key: &str,
        key: &str,
        tag: &str,
    ) -> Result<Vec<String>, BrainError> {
        let brain_id = self.resolve_brain_id(brain_key)?;
        let item = self.find_item(&brain_id, key)?;
        let tx = self
            .connection()
            .unchecked_transaction()
            .map_err(storage_err)?;
        let tag_id = ensure_tag(&tx, &brain_id, tag)?;
        tx.execute(
            "INSERT OR IGNORE INTO item_tags (item_id, tag_id) VALUES (?1, ?2)",
            params![item.id, tag_id],
        )
        .map_err(storage_err)?;
        tx.commit().map_err(storage_err)?;
        self.item_tag_names(&item.id)
    }

    pub fn remove_item_tag(
        &self,
        brain_key: &str,
        key: &str,
        tag: &str,
    ) -> Result<Vec<String>, BrainError> {
        let brain_id = self.resolve_brain_id(brain_key)?;
        let item = self.find_item(&brain_id, key)?;
        let name = tag.trim().to_lowercase();
        let tag_id: Option<String> = self
            .connection()
            .query_row(
                "SELECT id FROM tags WHERE brain_id = ?1 AND name = ?2",
                params![brain_id, name],
                |row| row.get(0),
            )
            .optional()
            .map_err(storage_err)?;
        if let Some(tag_id) = tag_id {
            self.connection()
                .execute(
                    "DELETE FROM item_tags WHERE item_id = ?1 AND tag_id = ?2",
                    params![item.id, tag_id],
                )
                .map_err(storage_err)?;
        }
        self.item_tag_names(&item.id)
    }

    fn source_by_id(&self, id: &str) -> Result<KnowledgeSource, BrainError> {
        self.connection()
            .query_row(
                "SELECT id, item_id, kind, path, symbol, start_line, end_line, commit_hash,
                        content_hash, url, metadata, created_at
                 FROM knowledge_sources WHERE id = ?1",
                params![id],
                row_to_source,
            )
            .optional()
            .map_err(storage_err)?
            .ok_or_else(|| BrainError::NotFound(format!("fuente '{id}'")))
    }

    fn relation_by_id(&self, id: &str) -> Result<KnowledgeRelation, BrainError> {
        self.connection()
            .query_row(
                "SELECT id, brain_id, source_id, target_id, relation_type, confidence,
                        origin, metadata, created_at
                 FROM knowledge_relations WHERE id = ?1",
                params![id],
                row_to_relation,
            )
            .optional()
            .map_err(storage_err)?
            .ok_or_else(|| BrainError::NotFound(format!("relación '{id}'")))
    }
}

fn row_to_source(row: &rusqlite::Row<'_>) -> rusqlite::Result<KnowledgeSource> {
    let kind: String = row.get(2)?;
    let metadata: String = row.get(10)?;
    Ok(KnowledgeSource {
        id: row.get(0)?,
        item_id: row.get(1)?,
        kind: kind.parse().map_err(|error: String| {
            rusqlite::Error::InvalidColumnType(2, error, rusqlite::types::Type::Text)
        })?,
        path: row.get(3)?,
        symbol: row.get(4)?,
        start_line: row.get(5)?,
        end_line: row.get(6)?,
        commit_hash: row.get(7)?,
        content_hash: row.get(8)?,
        url: row.get(9)?,
        metadata: serde_json::from_str(&metadata).unwrap_or_else(|_| serde_json::json!({})),
        created_at: row.get(11)?,
    })
}

fn row_to_relation(row: &rusqlite::Row<'_>) -> rusqlite::Result<KnowledgeRelation> {
    let relation_type: String = row.get(4)?;
    let origin: String = row.get(6)?;
    let metadata: String = row.get(7)?;
    Ok(KnowledgeRelation {
        id: row.get(0)?,
        brain_id: row.get(1)?,
        source_id: row.get(2)?,
        target_id: row.get(3)?,
        relation_type: relation_type.parse().map_err(|error: String| {
            rusqlite::Error::InvalidColumnType(4, error, rusqlite::types::Type::Text)
        })?,
        confidence: row.get(5)?,
        origin: origin.parse().map_err(|error: String| {
            rusqlite::Error::InvalidColumnType(6, error, rusqlite::types::Type::Text)
        })?,
        metadata: serde_json::from_str(&metadata).unwrap_or_else(|_| serde_json::json!({})),
        created_at: row.get(8)?,
    })
}
