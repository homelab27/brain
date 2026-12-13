mod items;
mod relations;
mod search;

pub use items::{ItemDetails, ItemSummary, NewItem, UpdateDetails, UpdateItem};
pub use relations::NewSource;
pub use search::{SearchHit, SearchOptions};

use brain_core::{BrainError, KnowledgeItem, new_id};
use rusqlite::{Connection, OptionalExtension, Row, params};
use sha2::{Digest, Sha256};

use crate::{Storage, storage_err};

pub(crate) const ITEM_COLS: &str = "k.id, k.brain_id, k.type, k.slug, k.title, k.summary, k.content, k.status, k.priority, k.scope, k.language, k.branch, k.commit_hash, k.revision, k.author, k.source, k.metadata, k.content_hash, k.created_at, k.updated_at, k.deleted_at, COALESCE((SELECT group_concat(t.name, '|') FROM item_tags it JOIN tags t ON t.id = it.tag_id WHERE it.item_id = k.id), '') AS tags, k.card_type";

pub(crate) fn content_hash(title: &str, content: &str) -> String {
    let body = content.trim();
    let seed = if body.is_empty() {
        title.trim().to_lowercase()
    } else {
        body.to_string()
    };
    let mut hasher = Sha256::new();
    hasher.update(seed.as_bytes());
    hasher
        .finalize()
        .iter()
        .map(|byte| format!("{byte:02x}"))
        .collect()
}

pub(crate) fn row_to_item(row: &Row<'_>) -> Result<KnowledgeItem, BrainError> {
    let kind: String = row.get(2).map_err(storage_err)?;
    let status: String = row.get(7).map_err(storage_err)?;
    let priority: String = row.get(8).map_err(storage_err)?;
    let scope: String = row.get(9).map_err(storage_err)?;
    let source: String = row.get(15).map_err(storage_err)?;
    let metadata: String = row.get(16).map_err(storage_err)?;
    let tags: String = row.get(21).map_err(storage_err)?;
    Ok(KnowledgeItem {
        id: row.get(0).map_err(storage_err)?,
        brain_id: row.get(1).map_err(storage_err)?,
        kind: kind.parse().map_err(BrainError::Storage)?,
        card_type: row.get(22).map_err(storage_err)?,
        slug: row.get(3).map_err(storage_err)?,
        title: row.get(4).map_err(storage_err)?,
        summary: row.get(5).map_err(storage_err)?,
        content: row.get(6).map_err(storage_err)?,
        status: status.parse().map_err(BrainError::Storage)?,
        priority: priority.parse().map_err(BrainError::Storage)?,
        scope: scope.parse().map_err(BrainError::Storage)?,
        language: row.get(10).map_err(storage_err)?,
        branch: row.get(11).map_err(storage_err)?,
        commit_hash: row.get(12).map_err(storage_err)?,
        revision: row.get::<_, i64>(13).map_err(storage_err)? as u32,
        author: row.get(14).map_err(storage_err)?,
        source: source.parse().map_err(BrainError::Storage)?,
        metadata: serde_json::from_str(&metadata)
            .map_err(|error| BrainError::Storage(error.to_string()))?,
        content_hash: row.get(17).map_err(storage_err)?,
        created_at: row.get(18).map_err(storage_err)?,
        updated_at: row.get(19).map_err(storage_err)?,
        deleted_at: row.get(20).map_err(storage_err)?,
        tags: tags
            .split('|')
            .filter(|tag| !tag.is_empty())
            .map(str::to_string)
            .collect(),
    })
}

pub(crate) fn ensure_tag(
    tx: &Connection,
    brain_id: &str,
    name: &str,
) -> Result<String, BrainError> {
    let name = name.trim().to_lowercase();
    if name.is_empty() || name.chars().count() > 40 {
        return Err(BrainError::Invalid(
            "la etiqueta debe tener entre 1 y 40 caracteres".into(),
        ));
    }
    if let Some(id) = tx
        .query_row(
            "SELECT id FROM tags WHERE brain_id = ?1 AND name = ?2",
            params![brain_id, name],
            |row| row.get(0),
        )
        .optional()
        .map_err(storage_err)?
    {
        return Ok(id);
    }
    let id = new_id();
    tx.execute(
        "INSERT INTO tags (id, brain_id, name) VALUES (?1, ?2, ?3)",
        params![id, brain_id, name],
    )
    .map_err(storage_err)?;
    Ok(id)
}

pub(crate) fn normalize_card_type(value: &str) -> Result<String, BrainError> {
    let value = value.trim().to_lowercase().replace([' ', '-'], "_");
    if value.is_empty()
        || value.len() > 40
        || !value
            .chars()
            .all(|ch| ch.is_ascii_alphanumeric() || ch == '_')
    {
        return Err(BrainError::Invalid(
            "card_type inválido: usa minúsculas, dígitos y '_'".into(),
        ));
    }
    Ok(value)
}

pub(crate) fn upsert_graph_node(
    tx: &Connection,
    brain_id: &str,
    item_id: &str,
    kind: brain_core::KnowledgeType,
    label: &str,
) -> Result<(), BrainError> {
    tx.execute(
        "INSERT INTO graph_nodes (id, brain_id, graph, kind, ref_id, label)
         VALUES (?1, ?2, 'knowledge', ?3, ?4, ?5)
         ON CONFLICT(brain_id, graph, ref_id)
         DO UPDATE SET kind = excluded.kind, label = excluded.label",
        params![new_id(), brain_id, kind.as_str(), item_id, label],
    )
    .map_err(storage_err)?;
    Ok(())
}

impl Storage {
    pub(crate) fn resolve_brain_id(&self, key: &str) -> Result<String, BrainError> {
        Ok(self.get_brain(key)?.id)
    }

    pub(crate) fn item_tag_names(&self, item_id: &str) -> Result<Vec<String>, BrainError> {
        let mut stmt = self
            .connection()
            .prepare(
                "SELECT t.name FROM item_tags it JOIN tags t ON t.id = it.tag_id
                 WHERE it.item_id = ?1 ORDER BY t.name",
            )
            .map_err(storage_err)?;
        let mut rows = stmt.query(params![item_id]).map_err(storage_err)?;
        let mut names = Vec::new();
        while let Some(row) = rows.next().map_err(storage_err)? {
            names.push(row.get(0).map_err(storage_err)?);
        }
        Ok(names)
    }
}
