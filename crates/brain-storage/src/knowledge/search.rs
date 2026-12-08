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

#[derive(Default)]
struct ParsedSearchQuery {
    terms: Vec<String>,
    phrases: Vec<String>,
    exclusions: Vec<String>,
    exclusion_phrases: Vec<String>,
}

fn parse_search_query(query: &str) -> ParsedSearchQuery {
    let mut parsed = ParsedSearchQuery::default();
    let mut chars = query.chars().peekable();
    loop {
        while chars.peek().is_some_and(|ch| ch.is_whitespace()) {
            chars.next();
        }
        let Some(&first) = chars.peek() else {
            break;
        };
        let negative = first == '-';
        if negative {
            chars.next();
            if chars.peek().is_none_or(|ch| ch.is_whitespace()) {
                continue;
            }
        }
        if chars.peek() == Some(&'"') {
            chars.next();
            let mut text = String::new();
            for ch in chars.by_ref() {
                if ch == '"' {
                    break;
                }
                text.push(ch);
            }
            let target = match (negative, text.trim().is_empty()) {
                (_, true) => None,
                (true, false) => Some(&mut parsed.exclusion_phrases),
                (false, false) => Some(&mut parsed.phrases),
            };
            if let Some(target) = target {
                target.push(text.trim().to_string());
            }
            continue;
        }
        let mut token = String::new();
        while let Some(&ch) = chars.peek() {
            if ch.is_whitespace() {
                break;
            }
            chars.next();
            token.push(ch);
        }
        for part in token
            .split(|ch: char| !ch.is_alphanumeric())
            .filter(|part| !part.is_empty())
        {
            if negative {
                parsed.exclusions.push(part.to_string());
            } else {
                parsed.terms.push(part.to_string());
            }
        }
    }
    dedupe(&mut parsed.terms);
    dedupe(&mut parsed.phrases);
    dedupe(&mut parsed.exclusions);
    dedupe(&mut parsed.exclusion_phrases);
    parsed
}

fn dedupe(values: &mut Vec<String>) {
    let mut seen = std::collections::HashSet::new();
    values.retain(|value| seen.insert(value.to_lowercase()));
}

fn fts_literal(value: &str) -> String {
    format!("\"{}\"", value.replace('"', "\"\""))
}

fn fts_query(query: &str) -> Result<String, BrainError> {
    let parsed = parse_search_query(query);
    let positives: Vec<String> = parsed
        .terms
        .iter()
        .chain(parsed.phrases.iter())
        .map(|value| fts_literal(value))
        .collect();
    if positives.is_empty() {
        return Err(BrainError::Invalid(
            "la consulta no contiene términos positivos".into(),
        ));
    }
    let mut expression = if positives.len() == 1 {
        positives[0].clone()
    } else {
        format!("({})", positives.join(" OR "))
    };
    let negatives: Vec<String> = parsed
        .exclusions
        .iter()
        .chain(parsed.exclusion_phrases.iter())
        .map(|value| fts_literal(value))
        .collect();
    if !negatives.is_empty() {
        expression.push_str(&format!(" NOT ({})", negatives.join(" OR ")));
    }
    Ok(expression)
}

#[cfg(test)]
mod tests {
    use super::fts_query;

    #[test]
    fn keeps_plain_queries_unchanged() {
        assert_eq!(
            fts_query("rust sqlite").unwrap(),
            "(\"rust\" OR \"sqlite\")"
        );
    }

    #[test]
    fn builds_phrases_and_exclusions() {
        assert_eq!(
            fts_query("\"cambio de configuración\" -403").unwrap(),
            "\"cambio de configuración\" NOT (\"403\")"
        );
        assert_eq!(
            fts_query("caddy -\"falso positivo\"").unwrap(),
            "\"caddy\" NOT (\"falso positivo\")"
        );
    }

    #[test]
    fn rejects_queries_without_positive_terms() {
        assert!(fts_query("-caddy").is_err());
        assert!(fts_query("  ").is_err());
    }

    #[test]
    fn escapes_quotes() {
        assert_eq!(super::fts_literal("dice \"hola\""), "\"dice \"\"hola\"\"\"");
    }
}
