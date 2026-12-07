use brain_core::{BrainError, ItemStatus, KnowledgeType};
use rusqlite::{params_from_iter, types::Value};

use crate::{Storage, storage_err};

#[derive(Clone)]
pub struct SearchOptions {
    pub kind: Option<KnowledgeType>,
    pub status: Option<ItemStatus>,
    pub tags: Vec<String>,
    pub limit: usize,
}

impl Default for SearchOptions {
    fn default() -> Self {
        Self {
            kind: None,
            status: None,
            tags: Vec::new(),
            limit: 20,
        }
    }
}

pub struct SearchHit {
    pub id: String,
    pub kind: KnowledgeType,
    pub slug: String,
    pub title: String,
    pub summary: String,
    pub status: ItemStatus,
    pub score: f64,
    pub snippet: String,
    pub tags: Vec<String>,
}

impl Storage {
    pub fn search_items(
        &self,
        brain_key: &str,
        query: &str,
        options: SearchOptions,
    ) -> Result<Vec<SearchHit>, BrainError> {
        let brain_id = self.resolve_brain_id(brain_key)?;
        let fts = fts_query(query)?;
        let mut sql = String::from(
            "SELECT k.id, k.type, k.slug, k.title, k.summary, k.status,
                    bm25(knowledge_fts) AS score,
                    snippet(knowledge_fts, -1, '»', '«', '…', 16) AS snippet
             FROM knowledge_fts
             JOIN knowledge_items k ON k.rowid = knowledge_fts.rowid
             WHERE knowledge_fts MATCH ?1 AND k.brain_id = ?2 AND k.deleted_at IS NULL",
        );
        let mut values = vec![Value::Text(fts), Value::Text(brain_id)];
        if let Some(kind) = options.kind {
            sql.push_str(" AND k.type = ?");
            values.push(Value::Text(kind.as_str().into()));
        }
        if let Some(status) = options.status {
            sql.push_str(" AND k.status = ?");
            values.push(Value::Text(status.as_str().into()));
        } else {
            sql.push_str(" AND k.status <> 'archived'");
        }
        sql.push_str(" ORDER BY bm25(knowledge_fts) LIMIT ?");
        values.push(Value::Integer(options.limit as i64));

        let mut stmt = self.connection().prepare(&sql).map_err(storage_err)?;
        let mut rows = stmt.query(params_from_iter(values)).map_err(storage_err)?;
        let mut hits = Vec::new();
        while let Some(row) = rows.next().map_err(storage_err)? {
            let kind: String = row.get(1).map_err(storage_err)?;
            let status: String = row.get(5).map_err(storage_err)?;
            let snippet: Option<String> = row.get(7).map_err(storage_err)?;
            hits.push(SearchHit {
                id: row.get(0).map_err(storage_err)?,
                kind: kind.parse().map_err(BrainError::Storage)?,
                slug: row.get(2).map_err(storage_err)?,
                title: row.get(3).map_err(storage_err)?,
                summary: row.get(4).map_err(storage_err)?,
                status: status.parse().map_err(BrainError::Storage)?,
                score: row.get(6).map_err(storage_err)?,
                snippet: snippet.unwrap_or_default(),
                tags: Vec::new(),
            });
        }

        let wanted: Vec<String> = options
            .tags
            .iter()
            .map(|tag| tag.trim().to_lowercase())
            .filter(|tag| !tag.is_empty())
            .collect();
        let mut filtered = Vec::new();
        for mut hit in hits {
            hit.tags = self.item_tag_names(&hit.id)?;
            if wanted.is_empty()
                || wanted
                    .iter()
                    .all(|wanted| hit.tags.iter().any(|tag| tag.eq_ignore_ascii_case(wanted)))
            {
                filtered.push(hit);
            }
        }
        Ok(filtered)
    }
}

fn fts_query(query: &str) -> Result<String, BrainError> {
    let terms: Vec<String> = query
        .split(|ch: char| !ch.is_alphanumeric())
        .filter(|term| !term.is_empty())
        .map(|term| format!("\"{term}\""))
        .collect();
    if terms.is_empty() {
        return Err(BrainError::Invalid(
            "la consulta no contiene términos".into(),
        ));
    }
    Ok(terms.join(" OR "))
}
