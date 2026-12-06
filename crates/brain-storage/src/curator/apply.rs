use brain_core::{AuditEvent, BrainError, CuratorProposal, new_id};
use rusqlite::{OptionalExtension, Transaction, params};
use serde_json::{Value, json};

use crate::{Storage, storage_err};

impl Storage {
    pub fn apply_curator_proposal(
        &self,
        brain_key: &str,
        id: &str,
        actor: Option<&str>,
    ) -> Result<CuratorProposal, BrainError> {
        let brain_id = self.resolve_brain_id(brain_key)?;
        let proposal = self.get_curator_proposal(brain_key, id)?;
        if !matches!(proposal.status.as_str(), "proposed" | "approved") {
            return Err(BrainError::Conflict(format!(
                "la propuesta está en estado {}",
                proposal.status
            )));
        }
        let tx = self
            .connection()
            .unchecked_transaction()
            .map_err(storage_err)?;
        let impact = match proposal.kind.as_str() {
            "merge" => apply_merge(&tx, &brain_id, &proposal)?,
            "relate" => apply_relate(&tx, &brain_id, &proposal)?,
            "tag" => apply_tag(&tx, &brain_id, &proposal)?,
            other => {
                return Err(BrainError::Invalid(format!(
                    "tipo de propuesta no soportado: {other}"
                )));
            }
        };
        audit(
            &tx,
            &brain_id,
            actor,
            "curator.apply",
            "curator_proposal",
            id,
            &json!({"status": proposal.status}),
            &json!({"status": "applied", "impact": impact}),
        )?;
        tx.execute(
            "UPDATE curator_proposals SET status = 'applied',
             applied_at = strftime('%Y-%m-%dT%H:%M:%fZ','now'), impact = ?1
             WHERE id = ?2 AND brain_id = ?3",
            params![impact.to_string(), id, brain_id],
        )
        .map_err(storage_err)?;
        tx.commit().map_err(storage_err)?;
        let _ = self.sync_knowledge_graph(brain_key);
        self.get_curator_proposal(brain_key, id)
    }

    pub fn reject_curator_proposal(
        &self,
        brain_key: &str,
        id: &str,
        actor: Option<&str>,
        notes: &str,
    ) -> Result<CuratorProposal, BrainError> {
        let brain_id = self.resolve_brain_id(brain_key)?;
        let proposal = self.get_curator_proposal(brain_key, id)?;
        if !matches!(proposal.status.as_str(), "proposed" | "approved") {
            return Err(BrainError::Conflict(format!(
                "la propuesta está en estado {}",
                proposal.status
            )));
        }
        let tx = self
            .connection()
            .unchecked_transaction()
            .map_err(storage_err)?;
        tx.execute(
            "UPDATE curator_proposals SET status = 'rejected' WHERE id = ?1 AND brain_id = ?2",
            params![id, brain_id],
        )
        .map_err(storage_err)?;
        audit(
            &tx,
            &brain_id,
            actor,
            "curator.reject",
            "curator_proposal",
            id,
            &json!({"status": proposal.status}),
            &json!({"status": "rejected", "notes": notes}),
        )?;
        tx.commit().map_err(storage_err)?;
        self.get_curator_proposal(brain_key, id)
    }

    pub fn revert_curator_proposal(
        &self,
        brain_key: &str,
        id: &str,
        actor: Option<&str>,
    ) -> Result<CuratorProposal, BrainError> {
        let brain_id = self.resolve_brain_id(brain_key)?;
        let proposal = self.get_curator_proposal(brain_key, id)?;
        if proposal.status != "applied" {
            return Err(BrainError::Conflict(format!(
                "solo se revierte una propuesta aplicada (estado {})",
                proposal.status
            )));
        }
        let impact: Value = serde_json::from_str(&proposal.impact).unwrap_or(Value::Null);
        let tx = self
            .connection()
            .unchecked_transaction()
            .map_err(storage_err)?;
        match proposal.kind.as_str() {
            "merge" => revert_merge(&tx, &brain_id, &impact)?,
            "relate" => {
                if let Some(relation_id) = impact.get("relation_id").and_then(Value::as_str) {
                    tx.execute(
                        "DELETE FROM knowledge_relations WHERE id = ?1 AND brain_id = ?2",
                        params![relation_id, brain_id],
                    )
                    .map_err(storage_err)?;
                }
            }
            "tag" => {
                if let (Some(item_id), Some(tag_id)) = (
                    impact.get("item_id").and_then(Value::as_str),
                    impact.get("tag_id").and_then(Value::as_str),
                ) {
                    tx.execute(
                        "DELETE FROM item_tags WHERE item_id = ?1 AND tag_id = ?2",
                        params![item_id, tag_id],
                    )
                    .map_err(storage_err)?;
                }
            }
            _ => {}
        }
        tx.execute(
            "UPDATE curator_proposals SET status = 'reverted' WHERE id = ?1 AND brain_id = ?2",
            params![id, brain_id],
        )
        .map_err(storage_err)?;
        audit(
            &tx,
            &brain_id,
            actor,
            "curator.revert",
            "curator_proposal",
            id,
            &json!({"status": "applied"}),
            &json!({"status": "reverted"}),
        )?;
        tx.commit().map_err(storage_err)?;
        let _ = self.sync_knowledge_graph(brain_key);
        self.get_curator_proposal(brain_key, id)
    }

    pub fn list_audit_events(
        &self,
        brain_key: &str,
        limit: usize,
    ) -> Result<Vec<AuditEvent>, BrainError> {
        let brain_id = self.resolve_brain_id(brain_key)?;
        let mut stmt = self
            .connection()
            .prepare(
                "SELECT id, actor, action, object_type, object_id, before_state, after_state,
                        origin, created_at
                 FROM audit_events WHERE brain_id = ?1
                 ORDER BY created_at DESC LIMIT ?2",
            )
            .map_err(storage_err)?;
        let mut rows = stmt
            .query(params![brain_id, limit as i64])
            .map_err(storage_err)?;
        let mut events = Vec::new();
        while let Some(row) = rows.next().map_err(storage_err)? {
            let before: String = row.get(5).map_err(storage_err)?;
            let after: String = row.get(6).map_err(storage_err)?;
            events.push(AuditEvent {
                id: row.get(0).map_err(storage_err)?,
                actor: row.get(1).map_err(storage_err)?,
                action: row.get(2).map_err(storage_err)?,
                object_type: row.get(3).map_err(storage_err)?,
                object_id: row.get(4).map_err(storage_err)?,
                before_state: serde_json::from_str(&before).unwrap_or(Value::Null),
                after_state: serde_json::from_str(&after).unwrap_or(Value::Null),
                origin: row.get(7).map_err(storage_err)?,
                created_at: row.get(8).map_err(storage_err)?,
            });
        }
        Ok(events)
    }
}

fn apply_merge(
    tx: &Transaction<'_>,
    brain_id: &str,
    proposal: &CuratorProposal,
) -> Result<Value, BrainError> {
    let duplicates: Vec<String> = proposal
        .evidence
        .get("duplicates")
        .and_then(Value::as_array)
        .map(|items| {
            items
                .iter()
                .filter_map(|item| item.as_str().map(str::to_string))
                .collect()
        })
        .unwrap_or_default();
    let primary = proposal
        .item_id
        .clone()
        .or_else(|| duplicates.first().cloned())
        .ok_or_else(|| BrainError::Invalid("propuesta merge sin item primario".into()))?;
    check_revision(tx, &primary, proposal.base_revision)?;
    let mut previous = Vec::new();
    let mut relations = Vec::new();
    for duplicate in duplicates.iter().filter(|duplicate| **duplicate != primary) {
        let status: Option<String> = tx
            .query_row(
                "SELECT status FROM knowledge_items WHERE id = ?1 AND deleted_at IS NULL",
                params![duplicate],
                |row| row.get(0),
            )
            .optional()
            .map_err(storage_err)?;
        let Some(status) = status else {
            continue;
        };
        tx.execute(
            "UPDATE knowledge_items SET status = 'archived',
             updated_at = strftime('%Y-%m-%dT%H:%M:%fZ','now') WHERE id = ?1",
            params![duplicate],
        )
        .map_err(storage_err)?;
        previous.push(json!({"id": duplicate, "status": status}));
        let exists: bool = tx
            .query_row(
                "SELECT EXISTS(SELECT 1 FROM knowledge_relations
                 WHERE brain_id = ?1 AND source_id = ?2 AND target_id = ?3
                   AND relation_type = 'supersedes')",
                params![brain_id, primary, duplicate],
                |row| row.get(0),
            )
            .map_err(storage_err)?;
        if !exists {
            let relation_id = new_id();
            tx.execute(
                "INSERT INTO knowledge_relations
                 (id, brain_id, source_id, target_id, relation_type, origin)
                 VALUES (?1, ?2, ?3, ?4, 'supersedes', 'curator')",
                params![relation_id, brain_id, primary, duplicate],
            )
            .map_err(storage_err)?;
            relations.push(relation_id);
        }
    }
    Ok(json!({"previous": previous, "relations": relations}))
}

fn apply_relate(
    tx: &Transaction<'_>,
    brain_id: &str,
    proposal: &CuratorProposal,
) -> Result<Value, BrainError> {
    let source = proposal
        .evidence
        .get("source_id")
        .and_then(Value::as_str)
        .ok_or_else(|| BrainError::Invalid("propuesta relate sin source_id".into()))?;
    let target = proposal
        .evidence
        .get("target_id")
        .and_then(Value::as_str)
        .ok_or_else(|| BrainError::Invalid("propuesta relate sin target_id".into()))?;
    let relation_type = proposal
        .evidence
        .get("relation_type")
        .and_then(Value::as_str)
        .unwrap_or("related_to");
    check_revision(tx, source, proposal.base_revision)?;
    let exists: bool = tx
        .query_row(
            "SELECT EXISTS(SELECT 1 FROM knowledge_relations
             WHERE brain_id = ?1 AND ((source_id = ?2 AND target_id = ?3)
               OR (source_id = ?3 AND target_id = ?2)))",
            params![brain_id, source, target],
            |row| row.get(0),
        )
        .map_err(storage_err)?;
    if exists {
        return Err(BrainError::Conflict("la relación ya existe".into()));
    }
    let relation_id = new_id();
    tx.execute(
        "INSERT INTO knowledge_relations
         (id, brain_id, source_id, target_id, relation_type, confidence, origin)
         VALUES (?1, ?2, ?3, ?4, ?5, 0.6, 'curator')",
        params![relation_id, brain_id, source, target, relation_type],
    )
    .map_err(storage_err)?;
    Ok(json!({"relation_id": relation_id}))
}

fn apply_tag(
    tx: &Transaction<'_>,
    brain_id: &str,
    proposal: &CuratorProposal,
) -> Result<Value, BrainError> {
    let item_id = proposal
        .evidence
        .get("item_id")
        .and_then(Value::as_str)
        .ok_or_else(|| BrainError::Invalid("propuesta tag sin item_id".into()))?;
    let name = proposal
        .evidence
        .get("tag")
        .and_then(Value::as_str)
        .ok_or_else(|| BrainError::Invalid("propuesta tag sin etiqueta".into()))?;
    check_revision(tx, item_id, proposal.base_revision)?;
    let tag_id: Option<String> = tx
        .query_row(
            "SELECT id FROM tags WHERE brain_id = ?1 AND name = ?2",
            params![brain_id, name],
            |row| row.get(0),
        )
        .optional()
        .map_err(storage_err)?;
    let tag_id = if let Some(tag_id) = tag_id {
        tag_id
    } else {
        let tag_id = new_id();
        tx.execute(
            "INSERT INTO tags (id, brain_id, name) VALUES (?1, ?2, ?3)",
            params![tag_id, brain_id, name],
        )
        .map_err(storage_err)?;
        tag_id
    };
    tx.execute(
        "INSERT OR IGNORE INTO item_tags (item_id, tag_id) VALUES (?1, ?2)",
        params![item_id, tag_id],
    )
    .map_err(storage_err)?;
    Ok(json!({"item_id": item_id, "tag_id": tag_id}))
}

fn revert_merge(tx: &Transaction<'_>, brain_id: &str, impact: &Value) -> Result<(), BrainError> {
    if let Some(previous) = impact.get("previous").and_then(Value::as_array) {
        for entry in previous {
            let (Some(id), Some(status)) = (
                entry.get("id").and_then(Value::as_str),
                entry.get("status").and_then(Value::as_str),
            ) else {
                continue;
            };
            tx.execute(
                "UPDATE knowledge_items SET status = ?1,
                 updated_at = strftime('%Y-%m-%dT%H:%M:%fZ','now')
                 WHERE id = ?2 AND brain_id = ?3",
                params![status, id, brain_id],
            )
            .map_err(storage_err)?;
        }
    }
    if let Some(relations) = impact.get("relations").and_then(Value::as_array) {
        for relation in relations {
            if let Some(id) = relation.as_str() {
                tx.execute(
                    "DELETE FROM knowledge_relations WHERE id = ?1 AND brain_id = ?2",
                    params![id, brain_id],
                )
                .map_err(storage_err)?;
            }
        }
    }
    Ok(())
}

fn check_revision(
    tx: &Transaction<'_>,
    item_id: &str,
    base_revision: Option<u32>,
) -> Result<(), BrainError> {
    let Some(base_revision) = base_revision else {
        return Ok(());
    };
    let revision: Option<i64> = tx
        .query_row(
            "SELECT revision FROM knowledge_items WHERE id = ?1",
            params![item_id],
            |row| row.get(0),
        )
        .optional()
        .map_err(storage_err)?;
    let Some(revision) = revision else {
        return Err(BrainError::NotFound(format!("item '{item_id}'")));
    };
    if revision as u32 != base_revision {
        return Err(BrainError::Conflict(
            "el item cambió desde que se creó la propuesta".into(),
        ));
    }
    Ok(())
}

#[allow(clippy::too_many_arguments)]
fn audit(
    tx: &Transaction<'_>,
    brain_id: &str,
    actor: Option<&str>,
    action: &str,
    object_type: &str,
    object_id: &str,
    before: &Value,
    after: &Value,
) -> Result<(), BrainError> {
    tx.execute(
        "INSERT INTO audit_events
         (id, brain_id, actor, action, object_type, object_id, before_state, after_state, origin)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, 'curator')",
        params![
            new_id(),
            brain_id,
            actor,
            action,
            object_type,
            object_id,
            before.to_string(),
            after.to_string()
        ],
    )
    .map_err(storage_err)?;
    Ok(())
}
