use std::collections::HashMap;
use std::sync::OnceLock;

use brain_core::{BrainError, EmbeddingProfileInfo, EmbeddingStats, HybridHit, new_id};
use rusqlite::{Connection, OptionalExtension, params};

use crate::{SearchOptions, Storage, storage_err};

static VEC_EXTENSION: OnceLock<Result<(), String>> = OnceLock::new();

/// Registra sqlite-vec como auto-extensión antes de abrir conexiones.
/// Si el registro falla, se guarda el motivo y se informa al indexar.
pub(crate) fn ensure_vec_extension() -> Result<(), BrainError> {
    VEC_EXTENSION.get_or_init(|| unsafe {
        rusqlite::auto_extension::register_auto_extension(sqlite3_vec_init)
            .map_err(|error| error.to_string())
    });
    match VEC_EXTENSION.get() {
        Some(Ok(())) => Ok(()),
        Some(Err(error)) => Err(BrainError::Storage(format!(
            "no se pudo registrar sqlite-vec: {error}"
        ))),
        None => unreachable!("la extensión se inicializa en get_or_init"),
    }
}

#[link(name = "sqlite_vec0", kind = "static")]
unsafe extern "C" {
    fn sqlite3_vec_init(
        db: *mut rusqlite::ffi::sqlite3,
        err_msg: *mut *mut std::ffi::c_char,
        api: *const rusqlite::ffi::sqlite3_api_routines,
    ) -> std::ffi::c_int;
}

pub struct EmbeddingSource {
    pub id: String,
    pub content_hash: String,
    pub text: String,
}

impl Storage {
    pub fn ensure_embedding_profile(
        &self,
        brain_key: &str,
        provider: &str,
        model: &str,
        dimensions: u32,
        config: serde_json::Value,
    ) -> Result<EmbeddingProfileInfo, BrainError> {
        if dimensions == 0 {
            return Err(BrainError::Invalid(
                "las dimensiones del embedding deben ser mayores que cero".into(),
            ));
        }
        let brain_id = self.resolve_brain_id(brain_key)?;
        let existing: Option<String> = self
            .connection()
            .query_row(
                "SELECT id FROM embedding_profiles
                 WHERE brain_id = ?1 AND provider = ?2 AND model = ?3 AND dimensions = ?4",
                params![brain_id, provider, model, dimensions],
                |row| row.get(0),
            )
            .optional()
            .map_err(storage_err)?;
        if let Some(id) = existing {
            return self.embedding_profile_by_id(&id);
        }
        let id = new_id();
        self.connection()
            .execute(
                "INSERT INTO embedding_profiles
                 (id, brain_id, provider, model, dimensions, metric, normalized, config)
                 VALUES (?1, ?2, ?3, ?4, ?5, 'cosine', 1, ?6)",
                params![
                    id,
                    brain_id,
                    provider,
                    model,
                    dimensions,
                    config.to_string()
                ],
            )
            .map_err(storage_err)?;
        self.embedding_profile_by_id(&id)
    }

    pub fn latest_embedding_profile(
        &self,
        brain_key: &str,
    ) -> Result<Option<EmbeddingProfileInfo>, BrainError> {
        let brain_id = self.resolve_brain_id(brain_key)?;
        let id: Option<String> = self
            .connection()
            .query_row(
                "SELECT id FROM embedding_profiles WHERE brain_id = ?1
                 ORDER BY created_at DESC LIMIT 1",
                params![brain_id],
                |row| row.get(0),
            )
            .optional()
            .map_err(storage_err)?;
        match id {
            Some(id) => Ok(Some(self.embedding_profile_by_id(&id)?)),
            None => Ok(None),
        }
    }

    pub fn embedding_sources(
        &self,
        brain_key: &str,
        limit: usize,
    ) -> Result<Vec<EmbeddingSource>, BrainError> {
        let brain_id = self.resolve_brain_id(brain_key)?;
        let mut stmt = self
            .connection()
            .prepare(
                "SELECT id, content_hash, title, summary, content FROM knowledge_items
                 WHERE brain_id = ?1 AND deleted_at IS NULL
                   AND status IN ('active','accepted','verified','pending_review')
                 ORDER BY updated_at DESC LIMIT ?2",
            )
            .map_err(storage_err)?;
        let mut rows = stmt
            .query(params![brain_id, limit as i64])
            .map_err(storage_err)?;
        let mut sources = Vec::new();
        while let Some(row) = rows.next().map_err(storage_err)? {
            let title: String = row.get(2).map_err(storage_err)?;
            let summary: String = row.get(3).map_err(storage_err)?;
            let content: String = row.get(4).map_err(storage_err)?;
            let text: String = format!("{title}\n{summary}\n{content}")
                .chars()
                .take(4000)
                .collect();
            sources.push(EmbeddingSource {
                id: row.get(0).map_err(storage_err)?,
                content_hash: row.get(1).map_err(storage_err)?,
                text,
            });
        }
        Ok(sources)
    }

    pub fn store_embeddings(
        &self,
        brain_key: &str,
        profile_id: &str,
        entries: &[(String, String, Vec<f32>)],
        total_items: i64,
    ) -> Result<usize, BrainError> {
        ensure_vec_extension()?;
        let brain_id = self.resolve_brain_id(brain_key)?;
        let profile = self.embedding_profile_by_id(profile_id)?;
        let dimensions = profile.dimensions;
        let tx = self
            .connection()
            .unchecked_transaction()
            .map_err(storage_err)?;
        for (item_id, content_hash, vector) in entries {
            if vector.len() as u32 != dimensions {
                return Err(BrainError::Invalid(format!(
                    "el vector de '{item_id}' tiene {} dimensiones y el perfil {dimensions}",
                    vector.len()
                )));
            }
            tx.execute(
                "DELETE FROM embedding_records
                 WHERE profile_id = ?1 AND item_type = 'knowledge' AND item_id = ?2",
                params![profile_id, item_id],
            )
            .map_err(storage_err)?;
            tx.execute(
                "INSERT INTO embedding_records
                 (id, profile_id, item_type, item_id, content_hash, dimensions, vector)
                 VALUES (?1, ?2, 'knowledge', ?3, ?4, ?5, ?6)",
                params![
                    new_id(),
                    profile_id,
                    item_id,
                    content_hash,
                    dimensions,
                    encode_vector(vector)
                ],
            )
            .map_err(storage_err)?;
        }
        let indexed: i64 = tx
            .query_row(
                "SELECT COUNT(*) FROM embedding_records
                 WHERE profile_id = ?1 AND item_type = 'knowledge'",
                params![profile_id],
                |row| row.get(0),
            )
            .map_err(storage_err)?;
        // El índice ANN es opcional: si sqlite-vec o el DDL fallan, se borra
        // su metadato y la búsqueda vectorial usa el escaneo completo.
        if rebuild_ann_index(&tx, profile_id, dimensions).is_err() {
            tx.execute(
                "DELETE FROM embedding_ann_indexes WHERE profile_id = ?1",
                params![profile_id],
            )
            .map_err(storage_err)?;
        }
        tx.execute(
            "INSERT INTO index_states
             (id, brain_id, index_kind, profile_id, status, indexed_items, total_items)
             VALUES (?1, ?2, 'vector', ?3, 'fresh', ?4, ?5)
             ON CONFLICT(brain_id, index_kind, profile_id) DO UPDATE SET
               status = 'fresh',
               indexed_items = excluded.indexed_items,
               total_items = excluded.total_items,
               updated_at = strftime('%Y-%m-%dT%H:%M:%fZ','now')",
            params![new_id(), brain_id, profile_id, indexed, total_items],
        )
        .map_err(storage_err)?;
        tx.commit().map_err(storage_err)?;
        Ok(entries.len())
    }

    pub fn embedding_stats(
        &self,
        brain_key: &str,
        profile_id: &str,
    ) -> Result<EmbeddingStats, BrainError> {
        let brain_id = self.resolve_brain_id(brain_key)?;
        let profile = self.embedding_profile_by_id(profile_id)?;
        let indexed_items: i64 = self
            .connection()
            .query_row(
                "SELECT COUNT(*) FROM embedding_records
                 WHERE profile_id = ?1 AND item_type = 'knowledge'",
                params![profile_id],
                |row| row.get(0),
            )
            .map_err(storage_err)?;
        let total_items: i64 = self
            .connection()
            .query_row(
                "SELECT COUNT(*) FROM knowledge_items
                 WHERE brain_id = ?1 AND deleted_at IS NULL
                   AND status IN ('active','accepted','verified','pending_review')",
                params![brain_id],
                |row| row.get(0),
            )
            .map_err(storage_err)?;
        let stale_items: i64 = self
            .connection()
            .query_row(
                "SELECT COUNT(*) FROM embedding_records r
                 JOIN knowledge_items k ON k.id = r.item_id
                 WHERE r.profile_id = ?1 AND r.item_type = 'knowledge'
                   AND (k.deleted_at IS NOT NULL OR k.status = 'archived'
                        OR k.content_hash <> r.content_hash)",
                params![profile_id],
                |row| row.get(0),
            )
            .map_err(storage_err)?;
        let ann_available = vec_available(self.connection());
        let ann_entries: i64 = self
            .connection()
            .query_row(
                "SELECT coalesce(sum(entries), 0) FROM embedding_ann_indexes
                 WHERE profile_id = ?1",
                params![profile_id],
                |row| row.get(0),
            )
            .unwrap_or(0);
        Ok(EmbeddingStats {
            profile,
            indexed_items,
            total_items,
            stale_items,
            ann_available,
            ann_entries,
        })
    }

    pub fn vector_search(
        &self,
        brain_key: &str,
        profile_id: &str,
        query: &[f32],
        limit: usize,
    ) -> Result<Vec<(String, f64)>, BrainError> {
        let brain_id = self.resolve_brain_id(brain_key)?;
        let profile = self.embedding_profile_by_id(profile_id)?;
        if query.len() as u32 != profile.dimensions {
            return Err(BrainError::Invalid(format!(
                "la consulta tiene {} dimensiones y el perfil {}",
                query.len(),
                profile.dimensions
            )));
        }
        if let Some(hits) = ann_vector_search(
            self.connection(),
            &brain_id,
            profile_id,
            profile.dimensions,
            query,
            limit,
        ) {
            return Ok(hits);
        }
        let mut stmt = self
            .connection()
            .prepare(
                "SELECT r.item_id, r.vector, r.content_hash, k.content_hash
                 FROM embedding_records r
                 JOIN knowledge_items k ON k.id = r.item_id
                 WHERE r.profile_id = ?1 AND r.item_type = 'knowledge'
                   AND k.brain_id = ?2 AND k.deleted_at IS NULL
                   AND k.status <> 'archived'",
            )
            .map_err(storage_err)?;
        let mut rows = stmt
            .query(params![profile_id, brain_id])
            .map_err(storage_err)?;
        let mut hits = Vec::new();
        while let Some(row) = rows.next().map_err(storage_err)? {
            let item_id: String = row.get(0).map_err(storage_err)?;
            let blob: Vec<u8> = row.get(1).map_err(storage_err)?;
            let stored_hash: String = row.get(2).map_err(storage_err)?;
            let current_hash: String = row.get(3).map_err(storage_err)?;
            if stored_hash != current_hash {
                continue;
            }
            let score = f64::from(brain_embeddings::cosine(query, &decode_vector(&blob)));
            hits.push((item_id, score));
        }
        hits.sort_by(|left, right| {
            right
                .1
                .partial_cmp(&left.1)
                .unwrap_or(std::cmp::Ordering::Equal)
        });
        hits.truncate(limit);
        Ok(hits)
    }

    pub fn item_matches_options(
        &self,
        brain_key: &str,
        item_id: &str,
        options: &SearchOptions,
    ) -> Result<bool, BrainError> {
        let item = self.get_item(brain_key, item_id)?;
        if let Some(kind) = options.kind.as_ref()
            && item.kind.as_str() != kind.as_str()
        {
            return Ok(false);
        }
        match options.status.as_ref() {
            Some(status) if item.status.as_str() != status.as_str() => return Ok(false),
            None if item.status.as_str() == "archived" => return Ok(false),
            _ => {}
        }
        let wanted: Vec<String> = options
            .tags
            .iter()
            .map(|tag| tag.trim().to_lowercase())
            .filter(|tag| !tag.is_empty())
            .collect();
        if wanted.is_empty() {
            return Ok(true);
        }
        let tags = self.item_tag_names(item_id)?;
        Ok(wanted
            .iter()
            .all(|wanted| tags.iter().any(|tag| tag.eq_ignore_ascii_case(wanted))))
    }

    pub fn vector_search_filtered(
        &self,
        brain_key: &str,
        profile_id: &str,
        query: &[f32],
        options: &SearchOptions,
    ) -> Result<Vec<(String, f64)>, BrainError> {
        if options.limit == 0 {
            return Ok(Vec::new());
        }
        let fetch = options.limit.saturating_mul(4).max(10);
        let hits = self.vector_search(brain_key, profile_id, query, fetch)?;
        let mut filtered = Vec::new();
        for (id, score) in hits {
            if self
                .item_matches_options(brain_key, &id, options)
                .unwrap_or(false)
            {
                filtered.push((id, score));
                if filtered.len() >= options.limit {
                    break;
                }
            }
        }
        Ok(filtered)
    }

    pub fn hybrid_search(
        &self,
        brain_key: &str,
        query: &str,
        query_vector: Option<&[f32]>,
        profile_id: Option<&str>,
        options: SearchOptions,
        include_graph: bool,
    ) -> Result<Vec<HybridHit>, BrainError> {
        let lexical = self.search_items(
            brain_key,
            query,
            SearchOptions {
                limit: options.limit.saturating_mul(2).max(10),
                ..options.clone()
            },
        )?;
        let vector = match (query_vector, profile_id) {
            (Some(vector), Some(profile)) => {
                let mut vector_options = options.clone();
                vector_options.limit = options.limit.saturating_mul(2).max(10);
                self.vector_search_filtered(brain_key, profile, vector, &vector_options)?
            }
            _ => Vec::new(),
        };
        let snippets: HashMap<&str, &str> = lexical
            .iter()
            .map(|hit| (hit.id.as_str(), hit.snippet.as_str()))
            .collect();
        let mut lexical_rank: HashMap<&str, (usize, f64)> = HashMap::new();
        for (rank, hit) in lexical.iter().enumerate() {
            lexical_rank.insert(hit.id.as_str(), (rank, 1.0 / (60.0 + rank as f64)));
        }
        let mut vector_rank: HashMap<&str, (usize, f64)> = HashMap::new();
        for (rank, (id, score)) in vector.iter().enumerate() {
            let _ = score;
            vector_rank.insert(id.as_str(), (rank, 1.0 / (60.0 + rank as f64)));
        }
        let mut ids: Vec<String> = lexical_rank
            .keys()
            .chain(vector_rank.keys())
            .map(|id| id.to_string())
            .collect();
        ids.sort();
        ids.dedup();
        let mut hits: HashMap<String, HybridHit> = HashMap::new();
        for id in ids {
            let Ok(item) = self.get_item(brain_key, &id) else {
                continue;
            };
            let lexical_score = lexical_rank
                .get(id.as_str())
                .map(|(_, score)| *score)
                .unwrap_or(0.0);
            let vector_score = vector_rank
                .get(id.as_str())
                .map(|(_, score)| *score)
                .unwrap_or(0.0);
            let reason = if lexical_score > 0.0 && vector_score > 0.0 {
                "hybrid"
            } else if vector_score > 0.0 {
                "vector"
            } else {
                "lexical"
            };
            hits.insert(
                id.clone(),
                HybridHit {
                    id: id.clone(),
                    kind: item.kind.as_str().to_string(),
                    slug: item.slug,
                    title: item.title,
                    summary: item.summary,
                    status: item.status.as_str().to_string(),
                    tags: item.tags,
                    snippet: snippets
                        .get(id.as_str())
                        .copied()
                        .unwrap_or_default()
                        .to_string(),
                    score: lexical_score + vector_score,
                    lexical_score,
                    vector_score,
                    graph: false,
                    reason: reason.to_string(),
                },
            );
        }
        if include_graph {
            let mut top: Vec<(String, f64)> = hits
                .iter()
                .map(|(id, hit)| (id.clone(), hit.score))
                .collect();
            top.sort_by(|left, right| {
                right
                    .1
                    .partial_cmp(&left.1)
                    .unwrap_or(std::cmp::Ordering::Equal)
            });
            for (id, _) in top.into_iter().take(5) {
                let Ok(relations) = self.item_relations(brain_key, &id) else {
                    continue;
                };
                for relation in relations {
                    let neighbor = if relation.source_id == id {
                        &relation.target_id
                    } else {
                        &relation.source_id
                    };
                    if hits.contains_key(neighbor) {
                        continue;
                    }
                    let Ok(item) = self.get_item(brain_key, neighbor) else {
                        continue;
                    };
                    if !self
                        .item_matches_options(brain_key, neighbor, &options)
                        .unwrap_or(false)
                    {
                        continue;
                    }
                    hits.insert(
                        neighbor.clone(),
                        HybridHit {
                            id: neighbor.clone(),
                            kind: item.kind.as_str().to_string(),
                            slug: item.slug,
                            title: item.title,
                            summary: item.summary,
                            status: item.status.as_str().to_string(),
                            tags: item.tags,
                            snippet: String::new(),
                            score: 0.05,
                            lexical_score: 0.0,
                            vector_score: 0.0,
                            graph: true,
                            reason: "graph".into(),
                        },
                    );
                }
            }
        }
        let mut hits: Vec<HybridHit> = hits.into_values().collect();
        hits.sort_by(|left, right| {
            right
                .score
                .partial_cmp(&left.score)
                .unwrap_or(std::cmp::Ordering::Equal)
        });
        hits.truncate(options.limit);
        Ok(hits)
    }

    pub fn delete_embedding_profile(
        &self,
        brain_key: &str,
        profile_id: &str,
    ) -> Result<(), BrainError> {
        let brain_id = self.resolve_brain_id(brain_key)?;
        let table = ann_table_name(profile_id);
        let _ = self
            .connection()
            .execute_batch(&format!("DROP TABLE IF EXISTS {table}"));
        let changed = self
            .connection()
            .execute(
                "DELETE FROM embedding_profiles WHERE id = ?1 AND brain_id = ?2",
                params![profile_id, brain_id],
            )
            .map_err(storage_err)?;
        if changed == 0 {
            return Err(BrainError::NotFound(format!("perfil '{profile_id}'")));
        }
        Ok(())
    }

    fn embedding_profile_by_id(&self, id: &str) -> Result<EmbeddingProfileInfo, BrainError> {
        self.connection()
            .query_row(
                "SELECT id, provider, model, dimensions, metric, normalized, created_at
                 FROM embedding_profiles WHERE id = ?1",
                params![id],
                |row| {
                    Ok(EmbeddingProfileInfo {
                        id: row.get(0)?,
                        provider: row.get(1)?,
                        model: row.get(2)?,
                        dimensions: row.get(3)?,
                        metric: row.get(4)?,
                        normalized: row.get::<_, i64>(5)? != 0,
                        created_at: row.get(6)?,
                    })
                },
            )
            .optional()
            .map_err(storage_err)?
            .ok_or_else(|| BrainError::NotFound(format!("perfil '{id}'")))
    }
}

fn ann_table_name(profile_id: &str) -> String {
    let mut name = String::from("embedding_vec_");
    for ch in profile_id.chars() {
        if ch.is_ascii_alphanumeric() {
            name.push(ch);
        } else {
            name.push('_');
        }
    }
    name
}

fn vec_available(conn: &Connection) -> bool {
    conn.query_row("SELECT vec_version()", [], |row| row.get::<_, String>(0))
        .is_ok()
}

fn ann_index_ready(conn: &Connection, profile_id: &str, dimensions: u32) -> Option<String> {
    if !vec_available(conn) {
        return None;
    }
    let row: Option<(String, u32, i64)> = conn
        .query_row(
            "SELECT table_name, dimensions, entries FROM embedding_ann_indexes
             WHERE profile_id = ?1",
            params![profile_id],
            |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?)),
        )
        .optional()
        .ok()
        .flatten();
    let (table, stored_dimensions, entries) = row?;
    if stored_dimensions != dimensions {
        return None;
    }
    if !table
        .chars()
        .all(|ch| ch.is_ascii_alphanumeric() || ch == '_')
    {
        return None;
    }
    let indexed: i64 = conn
        .query_row(
            "SELECT COUNT(*) FROM embedding_records
             WHERE profile_id = ?1 AND item_type = 'knowledge'",
            params![profile_id],
            |row| row.get(0),
        )
        .ok()?;
    if indexed == 0 || indexed != entries {
        return None;
    }
    let exists: i64 = conn
        .query_row(
            "SELECT COUNT(*) FROM sqlite_master WHERE type = 'table' AND name = ?1",
            params![table],
            |row| row.get(0),
        )
        .ok()?;
    if exists == 0 {
        return None;
    }
    Some(table)
}

fn rebuild_ann_index(
    conn: &Connection,
    profile_id: &str,
    dimensions: u32,
) -> rusqlite::Result<i64> {
    conn.query_row("SELECT vec_version()", [], |row| row.get::<_, String>(0))?;
    let table = ann_table_name(profile_id);
    conn.execute_batch(&format!(
        "CREATE VIRTUAL TABLE IF NOT EXISTS {table}
         USING vec0(embedding float[{dimensions}] distance_metric=cosine)"
    ))?;
    conn.execute(&format!("DELETE FROM {table}"), [])?;
    conn.execute(
        &format!(
            "INSERT INTO {table} (rowid, embedding)
             SELECT rowid, vector FROM embedding_records
             WHERE profile_id = ?1 AND item_type = 'knowledge'"
        ),
        params![profile_id],
    )?;
    let entries: i64 = conn.query_row(&format!("SELECT COUNT(*) FROM {table}"), [], |row| {
        row.get(0)
    })?;
    conn.execute(
        "INSERT INTO embedding_ann_indexes (profile_id, table_name, dimensions, entries)
         VALUES (?1, ?2, ?3, ?4)
         ON CONFLICT(profile_id) DO UPDATE SET
           table_name = excluded.table_name,
           dimensions = excluded.dimensions,
           entries = excluded.entries,
           updated_at = strftime('%Y-%m-%dT%H:%M:%fZ','now')",
        params![profile_id, table, dimensions, entries],
    )?;
    Ok(entries)
}

fn ann_vector_search(
    conn: &Connection,
    brain_id: &str,
    profile_id: &str,
    dimensions: u32,
    query: &[f32],
    limit: usize,
) -> Option<Vec<(String, f64)>> {
    let table = ann_index_ready(conn, profile_id, dimensions)?;
    let fetch = limit.saturating_mul(4).max(10) as i64;
    let mut stmt = conn
        .prepare(&format!(
            "SELECT rowid, distance FROM {table}
             WHERE embedding MATCH ?1 AND k = ?2"
        ))
        .ok()?;
    let mut rows = stmt.query(params![encode_vector(query), fetch]).ok()?;
    let mut hits = Vec::new();
    loop {
        let row = match rows.next() {
            Ok(Some(row)) => row,
            Ok(None) => break,
            Err(_) => return None,
        };
        let rowid: i64 = row.get(0).ok()?;
        let distance: f64 = row.get(1).ok()?;
        let record: Option<(String, String, String)> = conn
            .query_row(
                "SELECT r.item_id, r.content_hash, k.content_hash
                 FROM embedding_records r
                 JOIN knowledge_items k ON k.id = r.item_id
                 WHERE r.rowid = ?1 AND r.profile_id = ?2
                   AND r.item_type = 'knowledge'
                   AND k.brain_id = ?3 AND k.deleted_at IS NULL
                   AND k.status <> 'archived'",
                params![rowid, profile_id, brain_id],
                |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?)),
            )
            .optional()
            .ok()?;
        let Some((item_id, stored_hash, current_hash)) = record else {
            continue;
        };
        if stored_hash != current_hash {
            continue;
        }
        hits.push((item_id, 1.0 - distance));
    }
    hits.sort_by(|left, right| {
        right
            .1
            .partial_cmp(&left.1)
            .unwrap_or(std::cmp::Ordering::Equal)
    });
    hits.truncate(limit);
    Some(hits)
}

fn encode_vector(vector: &[f32]) -> Vec<u8> {
    let mut bytes = Vec::with_capacity(vector.len() * 4);
    for value in vector {
        bytes.extend_from_slice(&value.to_le_bytes());
    }
    bytes
}

pub(crate) fn decode_vector(bytes: &[u8]) -> Vec<f32> {
    bytes
        .as_chunks::<4>()
        .0
        .iter()
        .map(|chunk| f32::from_le_bytes(*chunk))
        .collect()
}
