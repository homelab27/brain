use brain_core::{
    BrainError, CorrectionDetail, DecisionDetail, DiscoveryDetail, ItemSource, ItemStatus,
    KnowledgeItem, KnowledgeRevision, KnowledgeType, Priority, Scope, new_id, slugify,
    validate_slug,
};
use rusqlite::{Connection, OptionalExtension, params, params_from_iter, types::Value};

use super::{
    ITEM_COLS, content_hash, ensure_tag, normalize_card_type, row_to_item, upsert_graph_node,
};
use crate::{Storage, storage_err};

pub enum ItemDetails<'a> {
    None,
    Decision {
        rationale: &'a str,
        alternatives: &'a [String],
        consequences: &'a str,
    },
    Discovery {
        evidence: &'a str,
        confidence: f64,
    },
    Correction {
        context: &'a str,
        solution: &'a str,
        prevents: &'a str,
    },
}

pub struct ItemSummary {
    pub id: String,
    pub kind: String,
    pub slug: String,
    pub title: String,
    pub summary: String,
    pub status: String,
}

pub struct NewItem<'a> {
    pub id: Option<&'a str>,
    pub kind: KnowledgeType,
    pub card_type: Option<&'a str>,
    pub title: &'a str,
    pub summary: &'a str,
    pub content: &'a str,
    pub slug: Option<&'a str>,
    pub status: Option<ItemStatus>,
    pub priority: Option<Priority>,
    pub scope: Option<Scope>,
    pub author: Option<&'a str>,
    pub source: ItemSource,
    pub tags: Vec<String>,
    pub metadata: serde_json::Value,
    pub details: ItemDetails<'a>,
    pub allow_duplicate: bool,
}

impl<'a> NewItem<'a> {
    pub fn new(kind: KnowledgeType, title: &'a str, content: &'a str) -> Self {
        Self {
            id: None,
            kind,
            card_type: None,
            title,
            summary: "",
            content,
            slug: None,
            status: None,
            priority: None,
            scope: None,
            author: None,
            source: ItemSource::Manual,
            tags: Vec::new(),
            metadata: serde_json::json!({}),
            details: ItemDetails::None,
            allow_duplicate: false,
        }
    }
}

#[derive(Default)]
pub struct UpdateDetails<'a> {
    pub rationale: Option<&'a str>,
    pub alternatives: Option<&'a [String]>,
    pub consequences: Option<&'a str>,
    pub context: Option<&'a str>,
    pub solution: Option<&'a str>,
    pub prevents: Option<&'a str>,
}

#[derive(Default)]
pub struct UpdateItem<'a> {
    pub title: Option<&'a str>,
    pub summary: Option<&'a str>,
    pub content: Option<&'a str>,
    pub status: Option<ItemStatus>,
    pub priority: Option<Priority>,
    pub expected_revision: Option<u32>,
    pub details: UpdateDetails<'a>,
}

impl Storage {
    pub fn create_item(
        &self,
        brain_key: &str,
        input: NewItem<'_>,
    ) -> Result<KnowledgeItem, BrainError> {
        let brain_id = self.resolve_brain_id(brain_key)?;
        let id =
            self.with_immediate_transaction(|conn| self.create_item_in(conn, &brain_id, input))?;
        self.get_item(brain_key, &id)
    }

    fn with_immediate_transaction<T>(
        &self,
        f: impl FnOnce(&Connection) -> Result<T, BrainError>,
    ) -> Result<T, BrainError> {
        self.connection()
            .execute_batch("BEGIN IMMEDIATE")
            .map_err(storage_err)?;
        match f(self.connection()) {
            Ok(value) => {
                self.connection()
                    .execute_batch("COMMIT")
                    .map_err(storage_err)?;
                Ok(value)
            }
            Err(error) => {
                let _ = self.connection().execute_batch("ROLLBACK");
                Err(error)
            }
        }
    }

    pub(crate) fn create_item_in(
        &self,
        tx: &Connection,
        brain_id: &str,
        input: NewItem<'_>,
    ) -> Result<String, BrainError> {
        let title = input.title.trim();
        if title.is_empty() {
            return Err(BrainError::Invalid("el título no puede estar vacío".into()));
        }
        if title.chars().count() > 200 {
            return Err(BrainError::Invalid(
                "el título supera los 200 caracteres".into(),
            ));
        }
        let slug = match input.slug {
            Some(slug) => {
                let slug = slug.trim();
                validate_slug(slug)?;
                slug.to_string()
            }
            None => slugify(title)?,
        };
        let status = input.status.unwrap_or_else(|| input.kind.default_status());
        let priority = input.priority.unwrap_or_default();
        let scope = input.scope.unwrap_or_default();
        let card_type = input.card_type.map(normalize_card_type).transpose()?;
        let hash = content_hash(title, input.content);
        let metadata = serde_json::to_string(&input.metadata)
            .map_err(|error| BrainError::Invalid(error.to_string()))?;

        let slug_taken: bool = tx
            .query_row(
                "SELECT EXISTS(SELECT 1 FROM knowledge_items
                 WHERE brain_id = ?1 AND type = ?2 AND slug = ?3)",
                params![brain_id, input.kind.as_str(), slug],
                |row| row.get(0),
            )
            .map_err(storage_err)?;
        if slug_taken {
            return Err(BrainError::Conflict(format!(
                "ya existe '{slug}' de tipo {}",
                input.kind
            )));
        }

        if !input.allow_duplicate {
            let duplicate: Option<(String, String)> = tx
                .query_row(
                    "SELECT id, slug FROM knowledge_items
                     WHERE brain_id = ?1 AND type = ?2 AND content_hash = ?3
                       AND deleted_at IS NULL LIMIT 1",
                    params![brain_id, input.kind.as_str(), hash],
                    |row| Ok((row.get(0)?, row.get(1)?)),
                )
                .optional()
                .map_err(storage_err)?;
            if let Some((id, slug)) = duplicate {
                return Err(BrainError::Conflict(format!(
                    "contenido duplicado: {slug} ({id})"
                )));
            }
        }

        let id = match input.id {
            Some(id) => {
                let id = id.trim();
                if id.is_empty() {
                    return Err(BrainError::Invalid("el id no puede estar vacío".into()));
                }
                let taken: bool = tx
                    .query_row(
                        "SELECT EXISTS(SELECT 1 FROM knowledge_items WHERE id = ?1)",
                        params![id],
                        |row| row.get(0),
                    )
                    .map_err(storage_err)?;
                if taken {
                    return Err(BrainError::Conflict(format!("el id '{id}' ya existe")));
                }
                id.to_string()
            }
            None => new_id(),
        };
        tx.execute(
            "INSERT INTO knowledge_items
             (id, brain_id, type, slug, title, summary, content, status, priority, scope,
              author, source, metadata, content_hash, card_type, revision)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14, ?15, 1)",
            params![
                id,
                brain_id,
                input.kind.as_str(),
                slug,
                title,
                input.summary.trim(),
                input.content,
                status.as_str(),
                priority.as_str(),
                scope.as_str(),
                input.author,
                input.source.as_str(),
                metadata,
                hash,
                card_type
            ],
        )
        .map_err(storage_err)?;
        upsert_graph_node(tx, brain_id, &id, input.kind, title)?;
        tx.execute(
            "INSERT INTO knowledge_revisions
             (id, item_id, revision, title, summary, content, metadata, author)
             VALUES (?1, ?2, 1, ?3, ?4, ?5, ?6, ?7)",
            params![
                new_id(),
                id,
                title,
                input.summary.trim(),
                input.content,
                metadata,
                input.author
            ],
        )
        .map_err(storage_err)?;
        for tag in &input.tags {
            let tag_id = ensure_tag(tx, brain_id, tag)?;
            tx.execute(
                "INSERT OR IGNORE INTO item_tags (item_id, tag_id) VALUES (?1, ?2)",
                params![id, tag_id],
            )
            .map_err(storage_err)?;
        }
        insert_details(tx, &id, &input.details)?;
        Ok(id)
    }

    pub fn get_item(&self, brain_key: &str, key: &str) -> Result<KnowledgeItem, BrainError> {
        let brain_id = self.resolve_brain_id(brain_key)?;
        self.find_item(&brain_id, key)
    }

    pub(crate) fn find_item(&self, brain_id: &str, key: &str) -> Result<KnowledgeItem, BrainError> {
        let sql = format!(
            "SELECT {ITEM_COLS} FROM knowledge_items k
             WHERE k.brain_id = ?1 AND k.deleted_at IS NULL AND (k.id = ?2 OR k.slug = ?2)"
        );
        let mut stmt = self.connection().prepare(&sql).map_err(storage_err)?;
        let mut rows = stmt.query(params![brain_id, key]).map_err(storage_err)?;
        let mut found = Vec::new();
        while let Some(row) = rows.next().map_err(storage_err)? {
            found.push(row_to_item(row)?);
        }
        match found.len() {
            0 => Err(BrainError::NotFound(format!("item '{key}'"))),
            1 => Ok(found.pop().expect("un item")),
            _ => Err(BrainError::Conflict(format!(
                "'{key}' coincide con varios items; usa el id"
            ))),
        }
    }

    pub fn list_items(
        &self,
        brain_key: &str,
        kind: Option<KnowledgeType>,
        status: Option<ItemStatus>,
        include_archived: bool,
        limit: usize,
    ) -> Result<Vec<KnowledgeItem>, BrainError> {
        let brain_id = self.resolve_brain_id(brain_key)?;
        let mut sql = format!(
            "SELECT {ITEM_COLS} FROM knowledge_items k
             WHERE k.brain_id = ?1 AND k.deleted_at IS NULL"
        );
        let mut values = vec![Value::Text(brain_id)];
        if let Some(kind) = kind {
            sql.push_str(" AND k.type = ?");
            values.push(Value::Text(kind.as_str().into()));
        }
        if let Some(status) = status {
            sql.push_str(" AND k.status = ?");
            values.push(Value::Text(status.as_str().into()));
        } else if !include_archived {
            sql.push_str(" AND k.status <> 'archived'");
        }
        sql.push_str(" ORDER BY k.updated_at DESC, k.id LIMIT ?");
        values.push(Value::Integer(limit as i64));
        let mut stmt = self.connection().prepare(&sql).map_err(storage_err)?;
        let mut rows = stmt.query(params_from_iter(values)).map_err(storage_err)?;
        let mut items = Vec::new();
        while let Some(row) = rows.next().map_err(storage_err)? {
            items.push(row_to_item(row)?);
        }
        Ok(items)
    }

    pub fn list_item_summaries(
        &self,
        brain_key: &str,
        kind: Option<KnowledgeType>,
    ) -> Result<Vec<ItemSummary>, BrainError> {
        let brain_id = self.resolve_brain_id(brain_key)?;
        let mut stmt = self
            .connection()
            .prepare(
                "SELECT id, type, slug, title, summary, status
             FROM knowledge_items
             WHERE brain_id = ?1 AND deleted_at IS NULL AND (?2 IS NULL OR type = ?2)
             ORDER BY title COLLATE NOCASE, id",
            )
            .map_err(storage_err)?;
        let rows = stmt
            .query_map(params![brain_id, kind.map(KnowledgeType::as_str)], |row| {
                Ok(ItemSummary {
                    id: row.get(0)?,
                    kind: row.get(1)?,
                    slug: row.get(2)?,
                    title: row.get(3)?,
                    summary: row.get(4)?,
                    status: row.get(5)?,
                })
            })
            .map_err(storage_err)?;
        rows.collect::<Result<_, _>>().map_err(storage_err)
    }

    pub fn update_item(
        &self,
        brain_key: &str,
        key: &str,
        input: UpdateItem<'_>,
    ) -> Result<KnowledgeItem, BrainError> {
        let item = self.get_item(brain_key, key)?;
        if let Some(expected) = input.expected_revision
            && expected != item.revision
        {
            return Err(BrainError::Conflict(format!(
                "revisión desactualizada: se esperaba {expected} y la actual es {}",
                item.revision
            )));
        }
        let title = input.title.map(str::trim).unwrap_or(item.title.as_str());
        if title.is_empty() {
            return Err(BrainError::Invalid("el título no puede estar vacío".into()));
        }
        let summary = input.summary.unwrap_or(item.summary.as_str());
        let content = input.content.unwrap_or(item.content.as_str());
        let status = input.status.unwrap_or(item.status);
        let priority = input.priority.unwrap_or(item.priority);
        if item.status == ItemStatus::Archived && status != ItemStatus::Archived {
            return Err(BrainError::Invalid(
                "un item archivado no puede cambiar de estado".into(),
            ));
        }
        if status == ItemStatus::Superseded && item.kind != KnowledgeType::Decision {
            return Err(BrainError::Invalid(
                "solo una decisión puede quedar superseded".into(),
            ));
        }
        let hash = content_hash(title, content);
        let duplicate: Option<String> = self
            .connection()
            .query_row(
                "SELECT slug FROM knowledge_items
                 WHERE brain_id = ?1 AND type = ?2 AND content_hash = ?3
                   AND id <> ?4 AND deleted_at IS NULL LIMIT 1",
                params![item.brain_id, item.kind.as_str(), hash, item.id],
                |row| row.get(0),
            )
            .optional()
            .map_err(storage_err)?;
        if let Some(slug) = duplicate {
            return Err(BrainError::Conflict(format!(
                "contenido duplicado de '{slug}'"
            )));
        }
        let revision = item.revision + 1;
        let metadata = item.metadata.to_string();
        let tx = self
            .connection()
            .unchecked_transaction()
            .map_err(storage_err)?;
        let changed = tx
            .execute(
                "UPDATE knowledge_items SET title = ?1, summary = ?2, content = ?3, status = ?4,
             priority = ?5, content_hash = ?6, revision = ?7,
             updated_at = strftime('%Y-%m-%dT%H:%M:%fZ','now') WHERE id = ?8 AND revision = ?9",
                params![
                    title,
                    summary,
                    content,
                    status.as_str(),
                    priority.as_str(),
                    hash,
                    revision,
                    item.id,
                    item.revision
                ],
            )
            .map_err(storage_err)?;
        if changed == 0 {
            return Err(BrainError::Conflict(format!(
                "revisión desactualizada: la actual ya no es {}",
                item.revision
            )));
        }
        upsert_graph_node(&tx, &item.brain_id, &item.id, item.kind, title)?;
        tx.execute(
            "INSERT INTO knowledge_revisions
             (id, item_id, revision, title, summary, content, metadata, author)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8)",
            params![
                new_id(),
                item.id,
                revision,
                title,
                summary,
                content,
                metadata,
                item.author
            ],
        )
        .map_err(storage_err)?;
        let details = &input.details;
        if item.kind == KnowledgeType::Decision
            && (details.rationale.is_some()
                || details.alternatives.is_some()
                || details.consequences.is_some())
        {
            let existing: Option<(String, String, String)> = tx
                .query_row(
                    "SELECT rationale, alternatives, consequences
                     FROM decision_details WHERE item_id = ?1",
                    params![item.id],
                    |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?)),
                )
                .optional()
                .map_err(storage_err)?;
            let (old_rationale, old_alternatives, old_consequences) = existing.unwrap_or_default();
            let rationale = details.rationale.unwrap_or(&old_rationale);
            let alternatives = match details.alternatives {
                Some(values) => serde_json::to_string(values)
                    .map_err(|error| BrainError::Invalid(error.to_string()))?,
                None => old_alternatives,
            };
            let consequences = details.consequences.unwrap_or(&old_consequences);
            tx.execute(
                "INSERT INTO decision_details
                 (item_id, rationale, alternatives, consequences)
                 VALUES (?1, ?2, ?3, ?4)
                 ON CONFLICT(item_id) DO UPDATE SET
                   rationale = excluded.rationale,
                   alternatives = excluded.alternatives,
                   consequences = excluded.consequences",
                params![item.id, rationale, alternatives, consequences],
            )
            .map_err(storage_err)?;
        }
        if item.kind == KnowledgeType::Correction
            && (details.context.is_some()
                || details.solution.is_some()
                || details.prevents.is_some())
        {
            let existing: Option<(String, String, String)> = tx
                .query_row(
                    "SELECT context, solution, prevents
                     FROM correction_details WHERE item_id = ?1",
                    params![item.id],
                    |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?)),
                )
                .optional()
                .map_err(storage_err)?;
            let (old_context, old_solution, old_prevents) = existing.unwrap_or_default();
            let context = details.context.unwrap_or(&old_context);
            let solution = details.solution.unwrap_or(&old_solution);
            let prevents = details.prevents.unwrap_or(&old_prevents);
            tx.execute(
                "INSERT INTO correction_details (item_id, context, solution, prevents)
                 VALUES (?1, ?2, ?3, ?4)
                 ON CONFLICT(item_id) DO UPDATE SET
                   context = excluded.context,
                   solution = excluded.solution,
                   prevents = excluded.prevents",
                params![item.id, context, solution, prevents],
            )
            .map_err(storage_err)?;
        }
        tx.commit().map_err(storage_err)?;
        self.get_item(brain_key, &item.id)
    }

    pub fn archive_item(&self, brain_key: &str, key: &str) -> Result<KnowledgeItem, BrainError> {
        let item = self.get_item(brain_key, key)?;
        self.connection()
            .execute(
                "UPDATE knowledge_items SET status = 'archived',
                 updated_at = strftime('%Y-%m-%dT%H:%M:%fZ','now') WHERE id = ?1",
                params![item.id],
            )
            .map_err(storage_err)?;
        self.get_item(brain_key, &item.id)
    }

    pub fn delete_item(&self, brain_key: &str, key: &str) -> Result<(), BrainError> {
        let item = self.get_item(brain_key, key)?;
        let changed = self
            .connection()
            .execute(
                "UPDATE knowledge_items SET deleted_at = strftime('%Y-%m-%dT%H:%M:%fZ','now'),
                 updated_at = strftime('%Y-%m-%dT%H:%M:%fZ','now')
                 WHERE id = ?1 AND deleted_at IS NULL",
                params![item.id],
            )
            .map_err(storage_err)?;
        if changed == 0 {
            return Err(BrainError::NotFound(format!("item '{key}'")));
        }
        self.connection()
            .execute(
                "DELETE FROM graph_nodes
                 WHERE brain_id = ?1 AND graph = 'knowledge' AND ref_id = ?2",
                params![item.brain_id, item.id],
            )
            .map_err(storage_err)?;
        Ok(())
    }

    pub fn item_revisions(
        &self,
        brain_key: &str,
        key: &str,
    ) -> Result<Vec<KnowledgeRevision>, BrainError> {
        let item = self.get_item(brain_key, key)?;
        let mut stmt = self
            .connection()
            .prepare(
                "SELECT id, item_id, revision, title, summary, content, metadata, author, created_at
                 FROM knowledge_revisions WHERE item_id = ?1 ORDER BY revision DESC",
            )
            .map_err(storage_err)?;
        let mut rows = stmt.query(params![item.id]).map_err(storage_err)?;
        let mut revisions = Vec::new();
        while let Some(row) = rows.next().map_err(storage_err)? {
            let metadata: String = row.get(6).map_err(storage_err)?;
            revisions.push(KnowledgeRevision {
                id: row.get(0).map_err(storage_err)?,
                item_id: row.get(1).map_err(storage_err)?,
                revision: row.get::<_, i64>(2).map_err(storage_err)? as u32,
                title: row.get(3).map_err(storage_err)?,
                summary: row.get(4).map_err(storage_err)?,
                content: row.get(5).map_err(storage_err)?,
                metadata: serde_json::from_str(&metadata)
                    .map_err(|error| BrainError::Storage(error.to_string()))?,
                author: row.get(7).map_err(storage_err)?,
                created_at: row.get(8).map_err(storage_err)?,
            });
        }
        Ok(revisions)
    }

    pub fn decision_detail(&self, item_id: &str) -> Result<DecisionDetail, BrainError> {
        let row = self
            .connection()
            .query_row(
                "SELECT item_id, rationale, alternatives, consequences, superseded_by
                 FROM decision_details WHERE item_id = ?1",
                params![item_id],
                |row| {
                    Ok((
                        row.get::<_, String>(0)?,
                        row.get::<_, String>(1)?,
                        row.get::<_, String>(2)?,
                        row.get::<_, String>(3)?,
                        row.get::<_, Option<String>>(4)?,
                    ))
                },
            )
            .optional()
            .map_err(storage_err)?;
        let (item_id, rationale, alternatives, consequences, superseded_by) =
            row.ok_or_else(|| BrainError::NotFound(format!("detalle de decisión '{item_id}'")))?;
        Ok(DecisionDetail {
            item_id,
            rationale,
            alternatives: serde_json::from_str(&alternatives)
                .unwrap_or_else(|_| serde_json::json!([])),
            consequences,
            superseded_by,
        })
    }

    pub fn correction_detail(&self, item_id: &str) -> Result<CorrectionDetail, BrainError> {
        let row = self
            .connection()
            .query_row(
                "SELECT item_id, context, solution, prevents FROM correction_details WHERE item_id = ?1",
                params![item_id],
                |row| {
                    Ok((
                        row.get::<_, String>(0)?,
                        row.get::<_, String>(1)?,
                        row.get::<_, String>(2)?,
                        row.get::<_, String>(3)?,
                    ))
                },
            )
            .optional()
            .map_err(storage_err)?;
        let (item_id, context, solution, prevents) =
            row.ok_or_else(|| BrainError::NotFound(format!("detalle de corrección '{item_id}'")))?;
        Ok(CorrectionDetail {
            item_id,
            context,
            solution,
            prevents,
        })
    }

    pub fn discovery_detail(&self, item_id: &str) -> Result<DiscoveryDetail, BrainError> {
        let row = self
            .connection()
            .query_row(
                "SELECT item_id, evidence, confidence FROM discovery_details WHERE item_id = ?1",
                params![item_id],
                |row| {
                    Ok((
                        row.get::<_, String>(0)?,
                        row.get::<_, String>(1)?,
                        row.get::<_, f64>(2)?,
                    ))
                },
            )
            .optional()
            .map_err(storage_err)?;
        let (item_id, evidence, confidence) = row.ok_or_else(|| {
            BrainError::NotFound(format!("detalle de descubrimiento '{item_id}'"))
        })?;
        Ok(DiscoveryDetail {
            item_id,
            evidence,
            confidence,
        })
    }
}

fn insert_details(
    tx: &Connection,
    item_id: &str,
    details: &ItemDetails<'_>,
) -> Result<(), BrainError> {
    match details {
        ItemDetails::None => Ok(()),
        ItemDetails::Decision {
            rationale,
            alternatives,
            consequences,
        } => {
            let alternatives = serde_json::to_string(alternatives)
                .map_err(|error| BrainError::Invalid(error.to_string()))?;
            tx.execute(
                "INSERT INTO decision_details (item_id, rationale, alternatives, consequences)
                 VALUES (?1, ?2, ?3, ?4)",
                params![item_id, rationale, alternatives, consequences],
            )
            .map_err(storage_err)?;
            Ok(())
        }
        ItemDetails::Discovery {
            evidence,
            confidence,
        } => {
            if !(0.0..=1.0).contains(confidence) {
                return Err(BrainError::Invalid(
                    "la confianza debe estar entre 0 y 1".into(),
                ));
            }
            tx.execute(
                "INSERT INTO discovery_details (item_id, evidence, confidence)
                 VALUES (?1, ?2, ?3)",
                params![item_id, evidence, confidence],
            )
            .map_err(storage_err)?;
            Ok(())
        }
        ItemDetails::Correction {
            context,
            solution,
            prevents,
        } => {
            tx.execute(
                "INSERT INTO correction_details (item_id, context, solution, prevents)
                 VALUES (?1, ?2, ?3, ?4)",
                params![item_id, context, solution, prevents],
            )
            .map_err(storage_err)?;
            Ok(())
        }
    }
}
