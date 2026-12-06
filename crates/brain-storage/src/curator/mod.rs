mod apply;

use brain_core::{BrainError, CuratorProposal, new_id};
use rusqlite::{OptionalExtension, params};
use serde_json::{Value, json};

use crate::{Storage, storage_err};

type DuplicateGroup = (String, String, Vec<String>, Vec<String>);

impl Storage {
    pub fn run_curator(&self, brain_key: &str) -> Result<Vec<CuratorProposal>, BrainError> {
        let brain_id = self.resolve_brain_id(brain_key)?;
        let mut created = Vec::new();
        let groups = self.duplicate_groups(&brain_id)?;
        for (kind, hash, ids, slugs) in groups {
            let Some(primary) = ids.first().cloned() else {
                continue;
            };
            let exists: bool = self
                .connection()
                .query_row(
                    "SELECT EXISTS(SELECT 1 FROM curator_proposals
                     WHERE brain_id = ?1 AND kind = 'merge' AND item_id = ?2
                       AND status IN ('proposed','approved'))",
                    params![brain_id, primary],
                    |row| row.get(0),
                )
                .map_err(storage_err)?;
            if exists {
                continue;
            }
            let revision = self.item_revision(&primary)?.unwrap_or(1);
            let proposal_id = new_id();
            self.connection()
                .execute(
                    "INSERT INTO curator_proposals
                     (id, brain_id, kind, status, item_id, diff, reason, evidence, impact,
                      author, base_revision)
                     VALUES (?1, ?2, 'merge', 'proposed', ?3, ?4, ?5, ?6, ?7, 'curator', ?8)",
                    params![
                        proposal_id,
                        brain_id,
                        primary,
                        format!("merge {} duplicados", ids.len()),
                        format!("Los items {kind} comparten contenido pero tienen slugs distintos"),
                        json!({
                            "duplicates": ids,
                            "slugs": slugs,
                            "content_hash": hash
                        })
                        .to_string(),
                        "archivar duplicados y crear relaciones SUPERSEDES",
                        revision
                    ],
                )
                .map_err(storage_err)?;
            created.push(self.get_curator_proposal(brain_key, &proposal_id)?);
        }

        let tags = self.tag_groups(&brain_id)?;
        for (tag, ids) in tags {
            if created.len() >= 15 {
                break;
            }
            let Some(source) = ids.first().cloned() else {
                continue;
            };
            for target in ids.iter().skip(1) {
                let exists: bool = self
                    .connection()
                    .query_row(
                        "SELECT EXISTS(SELECT 1 FROM knowledge_relations
                         WHERE brain_id = ?1 AND ((source_id = ?2 AND target_id = ?3)
                           OR (source_id = ?3 AND target_id = ?2)))",
                        params![brain_id, source, target],
                        |row| row.get(0),
                    )
                    .map_err(storage_err)?;
                if exists {
                    continue;
                }
                let already: bool = self
                    .connection()
                    .query_row(
                        "SELECT EXISTS(SELECT 1 FROM curator_proposals
                         WHERE brain_id = ?1 AND kind = 'relate' AND status IN ('proposed','approved')
                           AND item_id = ?2 AND evidence LIKE ?3)",
                        params![
                            brain_id,
                            source,
                            format!("%\"target_id\":\"{target}\"%")
                        ],
                        |row| row.get(0),
                    )
                    .map_err(storage_err)?;
                if already {
                    continue;
                }
                let revision = self.item_revision(&source)?.unwrap_or(1);
                let proposal_id = new_id();
                self.connection()
                    .execute(
                        "INSERT INTO curator_proposals
                         (id, brain_id, kind, status, item_id, diff, reason, evidence, impact,
                          author, base_revision)
                         VALUES (?1, ?2, 'relate', 'proposed', ?3, ?4, ?5, ?6, ?7, 'curator', ?8)",
                        params![
                            proposal_id,
                            brain_id,
                            source,
                            format!("relacionar {source} con {target}"),
                            format!("comparten la etiqueta '{tag}' sin relación explícita"),
                            json!({
                                "source_id": source,
                                "target_id": target,
                                "relation_type": "related_to",
                                "tag": tag
                            })
                            .to_string(),
                            "crear relación related_to",
                            revision
                        ],
                    )
                    .map_err(storage_err)?;
                created.push(self.get_curator_proposal(brain_key, &proposal_id)?);
            }
        }
        Ok(created)
    }

    pub fn list_curator_proposals(
        &self,
        brain_key: &str,
        status: Option<&str>,
        limit: usize,
    ) -> Result<Vec<CuratorProposal>, BrainError> {
        let brain_id = self.resolve_brain_id(brain_key)?;
        let mut sql = String::from(
            "SELECT id, kind, status, item_id, diff, reason, evidence, impact, author,
                    base_revision, created_at, applied_at
             FROM curator_proposals WHERE brain_id = ?1",
        );
        let mut values = vec![rusqlite::types::Value::Text(brain_id)];
        if let Some(status) = status {
            sql.push_str(" AND status = ?");
            values.push(rusqlite::types::Value::Text(status.to_string()));
        }
        sql.push_str(" ORDER BY created_at DESC LIMIT ?");
        values.push(rusqlite::types::Value::Integer(limit as i64));
        let mut stmt = self.connection().prepare(&sql).map_err(storage_err)?;
        let mut rows = stmt
            .query(rusqlite::params_from_iter(values))
            .map_err(storage_err)?;
        let mut proposals = Vec::new();
        while let Some(row) = rows.next().map_err(storage_err)? {
            proposals.push(row_to_proposal(row).map_err(storage_err)?);
        }
        Ok(proposals)
    }

    pub fn get_curator_proposal(
        &self,
        brain_key: &str,
        id: &str,
    ) -> Result<CuratorProposal, BrainError> {
        let brain_id = self.resolve_brain_id(brain_key)?;
        self.connection()
            .query_row(
                "SELECT id, kind, status, item_id, diff, reason, evidence, impact, author,
                        base_revision, created_at, applied_at
                 FROM curator_proposals WHERE id = ?1 AND brain_id = ?2",
                params![id, brain_id],
                row_to_proposal,
            )
            .optional()
            .map_err(storage_err)?
            .ok_or_else(|| BrainError::NotFound(format!("propuesta '{id}'")))
    }

    fn item_revision(&self, item_id: &str) -> Result<Option<u32>, BrainError> {
        self.connection()
            .query_row(
                "SELECT revision FROM knowledge_items WHERE id = ?1",
                params![item_id],
                |row| row.get::<_, i64>(0),
            )
            .optional()
            .map(|value| value.map(|revision| revision as u32))
            .map_err(storage_err)
    }

    fn duplicate_groups(&self, brain_id: &str) -> Result<Vec<DuplicateGroup>, BrainError> {
        let mut stmt = self
            .connection()
            .prepare(
                "SELECT type, content_hash, group_concat(id, '|'), group_concat(slug, '|')
                 FROM knowledge_items
                 WHERE brain_id = ?1 AND deleted_at IS NULL AND content_hash <> ''
                 GROUP BY type, content_hash HAVING COUNT(*) > 1 LIMIT 10",
            )
            .map_err(storage_err)?;
        let mut rows = stmt.query(params![brain_id]).map_err(storage_err)?;
        let mut groups = Vec::new();
        while let Some(row) = rows.next().map_err(storage_err)? {
            groups.push((
                row.get(0).map_err(storage_err)?,
                row.get(1).map_err(storage_err)?,
                row.get::<_, String>(2)
                    .map_err(storage_err)?
                    .split('|')
                    .map(str::to_string)
                    .collect(),
                row.get::<_, String>(3)
                    .map_err(storage_err)?
                    .split('|')
                    .map(str::to_string)
                    .collect(),
            ));
        }
        Ok(groups)
    }

    fn tag_groups(&self, brain_id: &str) -> Result<Vec<(String, Vec<String>)>, BrainError> {
        let mut stmt = self
            .connection()
            .prepare(
                "SELECT t.name, group_concat(it.item_id, '|') FROM tags t
                 JOIN item_tags it ON it.tag_id = t.id
                 JOIN knowledge_items k ON k.id = it.item_id
                 WHERE k.brain_id = ?1 AND k.deleted_at IS NULL
                 GROUP BY t.id HAVING COUNT(*) BETWEEN 2 AND 5 LIMIT 10",
            )
            .map_err(storage_err)?;
        let mut rows = stmt.query(params![brain_id]).map_err(storage_err)?;
        let mut groups = Vec::new();
        while let Some(row) = rows.next().map_err(storage_err)? {
            groups.push((
                row.get(0).map_err(storage_err)?,
                row.get::<_, String>(1)
                    .map_err(storage_err)?
                    .split('|')
                    .map(str::to_string)
                    .collect(),
            ));
        }
        Ok(groups)
    }
}

pub(crate) fn row_to_proposal(row: &rusqlite::Row<'_>) -> rusqlite::Result<CuratorProposal> {
    let evidence: String = row.get(6)?;
    Ok(CuratorProposal {
        id: row.get(0)?,
        kind: row.get(1)?,
        status: row.get(2)?,
        item_id: row.get(3)?,
        diff: row.get(4)?,
        reason: row.get(5)?,
        evidence: serde_json::from_str(&evidence).unwrap_or(Value::Null),
        impact: row.get(7)?,
        author: row.get(8)?,
        base_revision: row
            .get::<_, Option<i64>>(9)?
            .map(|revision| revision as u32),
        created_at: row.get(10)?,
        applied_at: row.get(11)?,
    })
}
