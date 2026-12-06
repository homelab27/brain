use brain_core::{
    BrainError, ItemStatus, KnowledgeItem, KnowledgeType, ReviewRequest, ReviewStatus, new_id,
};
use rusqlite::{OptionalExtension, params};

use crate::{Storage, storage_err};

impl Storage {
    pub fn submit_review(
        &self,
        brain_key: &str,
        key: &str,
        requested_by: Option<&str>,
    ) -> Result<ReviewRequest, BrainError> {
        let item = self.get_item(brain_key, key)?;
        if !matches!(
            item.kind,
            KnowledgeType::Card
                | KnowledgeType::Wiki
                | KnowledgeType::Specification
                | KnowledgeType::Rule
        ) {
            return Err(BrainError::Invalid(
                "solo wiki, cards, especificaciones y reglas admiten revisión".into(),
            ));
        }
        if item.status == ItemStatus::Verified {
            return Err(BrainError::Conflict("el item ya está verificado".into()));
        }
        let pending: bool = self
            .connection()
            .query_row(
                "SELECT EXISTS(SELECT 1 FROM review_requests
                 WHERE brain_id = ?1 AND item_id = ?2 AND status = 'pending')",
                params![item.brain_id, item.id],
                |row| row.get(0),
            )
            .map_err(storage_err)?;
        if pending {
            return Err(BrainError::Conflict(
                "ya hay una revisión pendiente para este item".into(),
            ));
        }

        let review_id = new_id();
        let tx = self
            .connection()
            .unchecked_transaction()
            .map_err(storage_err)?;
        tx.execute(
            "INSERT INTO review_requests
             (id, brain_id, item_id, status, requested_by)
             VALUES (?1, ?2, ?3, 'pending', ?4)",
            params![review_id, item.brain_id, item.id, requested_by],
        )
        .map_err(storage_err)?;
        bump_status(&tx, &item, ItemStatus::PendingReview)?;
        tx.commit().map_err(storage_err)?;
        self.review_by_id(&review_id)
    }

    pub fn resolve_review(
        &self,
        brain_key: &str,
        key: &str,
        approve: bool,
        reviewer: Option<&str>,
        notes: &str,
    ) -> Result<KnowledgeItem, BrainError> {
        let item = self.get_item(brain_key, key)?;
        if item.status != ItemStatus::PendingReview {
            return Err(BrainError::Conflict("el item no está en revisión".into()));
        }
        let review_id: Option<String> = self
            .connection()
            .query_row(
                "SELECT id FROM review_requests
                 WHERE brain_id = ?1 AND item_id = ?2 AND status = 'pending'
                 ORDER BY created_at DESC LIMIT 1",
                params![item.brain_id, item.id],
                |row| row.get(0),
            )
            .optional()
            .map_err(storage_err)?;
        let Some(review_id) = review_id else {
            return Err(BrainError::Conflict(
                "no hay una revisión pendiente para este item".into(),
            ));
        };
        let status = if approve {
            ItemStatus::Verified
        } else {
            ItemStatus::Draft
        };
        let review_status = if approve {
            ReviewStatus::Approved
        } else {
            ReviewStatus::Rejected
        };
        let tx = self
            .connection()
            .unchecked_transaction()
            .map_err(storage_err)?;
        tx.execute(
            "UPDATE review_requests SET status = ?1, resolved_by = ?2,
             resolved_at = strftime('%Y-%m-%dT%H:%M:%fZ','now'), notes = ?3
             WHERE id = ?4",
            params![review_status.as_str(), reviewer, notes.trim(), review_id],
        )
        .map_err(storage_err)?;
        bump_status(&tx, &item, status)?;
        tx.commit().map_err(storage_err)?;
        self.get_item(brain_key, &item.id)
    }

    pub fn reviews(
        &self,
        brain_key: &str,
        status: Option<ReviewStatus>,
        limit: usize,
    ) -> Result<Vec<ReviewRequest>, BrainError> {
        let brain_id = self.resolve_brain_id(brain_key)?;
        let mut sql = String::from(
            "SELECT id, brain_id, item_id, status, requested_by, resolved_by, resolved_at,
                    notes, created_at
             FROM review_requests WHERE brain_id = ?1",
        );
        let mut values = vec![rusqlite::types::Value::Text(brain_id)];
        if let Some(status) = status {
            sql.push_str(" AND status = ?");
            values.push(rusqlite::types::Value::Text(status.as_str().into()));
        }
        sql.push_str(" ORDER BY created_at DESC LIMIT ?");
        values.push(rusqlite::types::Value::Integer(limit as i64));
        let mut stmt = self.connection().prepare(&sql).map_err(storage_err)?;
        let mut rows = stmt
            .query(rusqlite::params_from_iter(values))
            .map_err(storage_err)?;
        let mut reviews = Vec::new();
        while let Some(row) = rows.next().map_err(storage_err)? {
            reviews.push(row_to_review(row).map_err(storage_err)?);
        }
        Ok(reviews)
    }

    fn review_by_id(&self, id: &str) -> Result<ReviewRequest, BrainError> {
        self.connection()
            .query_row(
                "SELECT id, brain_id, item_id, status, requested_by, resolved_by, resolved_at,
                        notes, created_at FROM review_requests WHERE id = ?1",
                params![id],
                row_to_review,
            )
            .optional()
            .map_err(storage_err)?
            .ok_or_else(|| BrainError::NotFound(format!("revisión '{id}'")))
    }
}

fn bump_status(
    tx: &rusqlite::Transaction<'_>,
    item: &KnowledgeItem,
    status: ItemStatus,
) -> Result<(), BrainError> {
    let revision = item.revision + 1;
    tx.execute(
        "UPDATE knowledge_items SET status = ?1, revision = ?2,
         updated_at = strftime('%Y-%m-%dT%H:%M:%fZ','now') WHERE id = ?3",
        params![status.as_str(), revision, item.id],
    )
    .map_err(storage_err)?;
    tx.execute(
        "INSERT INTO knowledge_revisions
         (id, item_id, revision, title, summary, content, metadata, author)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8)",
        params![
            new_id(),
            item.id,
            revision,
            item.title,
            item.summary,
            item.content,
            item.metadata.to_string(),
            item.author
        ],
    )
    .map_err(storage_err)?;
    Ok(())
}

fn row_to_review(row: &rusqlite::Row<'_>) -> rusqlite::Result<ReviewRequest> {
    let status: String = row.get(3)?;
    Ok(ReviewRequest {
        id: row.get(0)?,
        brain_id: row.get(1)?,
        item_id: row.get(2)?,
        status: status.parse().map_err(|error: String| {
            rusqlite::Error::InvalidColumnType(3, error, rusqlite::types::Type::Text)
        })?,
        requested_by: row.get(4)?,
        resolved_by: row.get(5)?,
        resolved_at: row.get(6)?,
        notes: row.get(7)?,
        created_at: row.get(8)?,
    })
}
