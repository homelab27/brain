mod packs;

use std::collections::{HashMap, HashSet};
use std::time::Instant;

use brain_core::{
    BrainError, ContextExclusion, ContextItem, ContextPack, ContextRequest, KnowledgeItem,
    estimate_tokens, new_id,
};
use rusqlite::{OptionalExtension, params};

use crate::knowledge::{ITEM_COLS, row_to_item};
use crate::{SearchOptions, Storage, storage_err};

impl Storage {
    pub fn build_context_pack(
        &self,
        brain_key: &str,
        request: ContextRequest,
    ) -> Result<ContextPack, BrainError> {
        self.context_pack(brain_key, request, true)
    }

    /// Igual que `build_context_pack` pero sin registrar el pack ni la recuperación.
    pub fn preview_context_pack(
        &self,
        brain_key: &str,
        request: ContextRequest,
    ) -> Result<ContextPack, BrainError> {
        self.context_pack(brain_key, request, false)
    }

    fn context_pack(
        &self,
        brain_key: &str,
        request: ContextRequest,
        persist: bool,
    ) -> Result<ContextPack, BrainError> {
        let started = Instant::now();
        let brain = self.get_brain(brain_key)?;
        let task = request.task.trim();
        if task.is_empty() {
            return Err(BrainError::Invalid("la tarea no puede estar vacía".into()));
        }
        let budget = request.budget_tokens.clamp(200, 100_000);
        let branch = request.branch.as_deref();

        let constraints = self.constraints(&brain.id, branch)?;
        let constraint_ids: HashSet<String> =
            constraints.iter().map(|item| item.id.clone()).collect();
        let mut warnings = Vec::new();
        let mut excluded = Vec::new();
        let mut candidates: HashMap<String, (f64, ContextItem)> = HashMap::new();

        let hits = self.search_items(
            brain_key,
            task,
            SearchOptions {
                limit: request.max_candidates.max(1),
                ..SearchOptions::default()
            },
        )?;
        for (rank, hit) in hits.iter().enumerate() {
            if constraint_ids.contains(&hit.id)
                || !matches!(
                    hit.status.as_str(),
                    "active" | "accepted" | "verified" | "pending_review"
                )
            {
                continue;
            }
            if let Ok(item) = self.get_item(brain_key, &hit.id) {
                insert_candidate(&mut candidates, item, 1.0 / (60.0 + rank as f64), "bm25");
            }
        }

        let tokens = task_tokens(task);
        for token in tokens.iter().take(10) {
            if let Ok(Some(item)) = self.exact_item(&brain.id, token)
                && !constraint_ids.contains(&item.id)
            {
                insert_candidate(&mut candidates, item, 0.5, "exact");
            }
            if let Ok(ids) = self.items_with_tag(&brain.id, token) {
                for id in ids {
                    if constraint_ids.contains(&id) {
                        continue;
                    }
                    if let Ok(item) = self.get_item(brain_key, &id) {
                        insert_candidate(&mut candidates, item, 0.4, "tag");
                    }
                }
            }
        }

        let mut ranked_ids: Vec<(String, f64)> = candidates
            .iter()
            .map(|(id, (score, _))| (id.clone(), *score))
            .collect();
        ranked_ids.sort_by(|left, right| {
            right
                .1
                .partial_cmp(&left.1)
                .unwrap_or(std::cmp::Ordering::Equal)
        });
        for (id, _) in ranked_ids.into_iter().take(8) {
            let Ok(relations) = self.item_relations(brain_key, &id) else {
                continue;
            };
            for relation in relations {
                let neighbor = if relation.source_id == id {
                    &relation.target_id
                } else {
                    &relation.source_id
                };
                if constraint_ids.contains(neighbor) || candidates.contains_key(neighbor) {
                    continue;
                }
                if let Ok(item) = self.get_item(brain_key, neighbor) {
                    insert_candidate(&mut candidates, item, 0.2, "graph");
                }
            }
        }

        let mut code = Vec::new();
        if request.include_code {
            let mut seen = HashSet::new();
            for token in tokens.iter().take(8) {
                let Ok(symbols) = self.search_symbols(brain_key, token, 10) else {
                    continue;
                };
                for symbol in symbols {
                    if !seen.insert(symbol.id.clone()) {
                        continue;
                    }
                    code.push(ContextItem {
                        id: symbol.id,
                        kind: format!("symbol:{}", symbol.kind),
                        title: symbol.name,
                        summary: format!("{}:{}", symbol.path, symbol.start_line),
                        content: symbol.signature.unwrap_or_default(),
                        score: 0.2,
                        status: "code".into(),
                        tags: Vec::new(),
                        path: Some(symbol.path),
                        reason: "code".into(),
                    });
                }
            }
            code.sort_by(|left, right| {
                right
                    .score
                    .partial_cmp(&left.score)
                    .unwrap_or(std::cmp::Ordering::Equal)
            });
        }
        let candidate_count = candidates.len() + code.len() + constraints.len();

        let mut constraint_items = Vec::new();
        let mut constraint_tokens = 0;
        for item in &constraints {
            let context_item = to_context_item(item, 1.0, "constraint");
            constraint_tokens += item_tokens(&context_item);
            constraint_items.push(context_item);
        }
        let over_budget = constraint_tokens > budget;
        if over_budget {
            warnings.push(
                "las restricciones críticas superan el presupuesto; divide la tarea o aumenta el presupuesto"
                    .into(),
            );
        }
        let mut remaining = budget.saturating_sub(constraint_tokens.min(budget));

        let mut ranked: Vec<(f64, ContextItem)> = candidates.into_values().collect();
        ranked.sort_by(|left, right| {
            right
                .0
                .partial_cmp(&left.0)
                .unwrap_or(std::cmp::Ordering::Equal)
        });
        let mut knowledge = Vec::new();
        for (_, mut item) in ranked {
            let tokens = item_tokens(&item);
            if tokens <= remaining {
                remaining -= tokens;
                knowledge.push(item);
                continue;
            }
            let overhead = estimate_tokens(&item.title) + estimate_tokens(&item.summary) + 4;
            if remaining > overhead {
                let available_chars = ((remaining - overhead) as usize) * 4;
                if item.content.chars().count() > available_chars.saturating_sub(1) {
                    let mut content: String = item
                        .content
                        .chars()
                        .take(available_chars.saturating_sub(1))
                        .collect();
                    content.push('…');
                    item.content = content;
                    warnings.push(format!("'{}' truncado por presupuesto", item.title));
                }
                let tokens = item_tokens(&item);
                if tokens <= remaining {
                    remaining -= tokens;
                    knowledge.push(item);
                    continue;
                }
            }
            excluded.push(ContextExclusion {
                id: item.id,
                title: item.title,
                reason: "presupuesto".into(),
            });
        }

        let mut code_included = Vec::new();
        for item in code {
            let tokens = item_tokens(&item);
            if tokens <= remaining {
                remaining -= tokens;
                code_included.push(item);
            } else {
                excluded.push(ContextExclusion {
                    id: item.id,
                    title: item.title,
                    reason: "presupuesto".into(),
                });
            }
        }

        let pending = knowledge
            .iter()
            .filter(|item| item.status == "pending_review")
            .count();
        if pending > 0 {
            warnings.push(format!("{pending} elementos pendientes de revisión"));
        }
        if !excluded.is_empty() {
            warnings.push(format!(
                "{} elementos omitidos por presupuesto",
                excluded.len()
            ));
        }
        let knowledge_tokens: u32 = knowledge.iter().map(item_tokens).sum();
        let code_tokens: u32 = code_included.iter().map(item_tokens).sum();
        let estimated_tokens = constraint_tokens + knowledge_tokens + code_tokens;
        let created_at: String = self
            .connection()
            .query_row("SELECT strftime('%Y-%m-%dT%H:%M:%fZ','now')", [], |row| {
                row.get(0)
            })
            .map_err(storage_err)?;
        let id = new_id();
        let pack = ContextPack {
            id: id.clone(),
            brain: brain.slug.clone(),
            task: task.to_string(),
            branch: request.branch.clone(),
            commit: request.commit.clone(),
            budget_tokens: budget,
            estimated_tokens,
            over_budget,
            constraints: constraint_items,
            knowledge,
            code: code_included,
            excluded,
            warnings,
            created_at,
        };
        let payload =
            serde_json::to_string(&pack).map_err(|error| BrainError::Storage(error.to_string()))?;
        let config = serde_json::json!({
            "mode": "hybrid",
            "max_candidates": request.max_candidates,
            "include_code": request.include_code
        })
        .to_string();
        let included = pack.constraints.len() + pack.knowledge.len() + pack.code.len();
        let warnings_json = serde_json::to_string(&pack.warnings)
            .map_err(|error| BrainError::Storage(error.to_string()))?;
        if persist {
            self.connection()
                .execute(
                    "INSERT INTO context_packs
                     (id, brain_id, task, budget_tokens, estimated_tokens, branch, commit_hash,
                      config, payload)
                     VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9)",
                    params![
                        pack.id,
                        brain.id,
                        pack.task,
                        pack.budget_tokens,
                        pack.estimated_tokens,
                        pack.branch,
                        pack.commit,
                        config,
                        payload
                    ],
                )
                .map_err(storage_err)?;
            self.connection()
                .execute(
                    "INSERT INTO context_retrieval_logs
                     (id, context_pack_id, query, mode, candidates, included, tokens, latency_ms,
                      warnings)
                     VALUES (?1, ?2, ?3, 'hybrid', ?4, ?5, ?6, ?7, ?8)",
                    params![
                        new_id(),
                        pack.id,
                        pack.task,
                        candidate_count as i64,
                        included as i64,
                        pack.estimated_tokens as i64,
                        started.elapsed().as_millis() as i64,
                        warnings_json
                    ],
                )
                .map_err(storage_err)?;
        }
        Ok(pack)
    }

    fn constraints(
        &self,
        brain_id: &str,
        branch: Option<&str>,
    ) -> Result<Vec<KnowledgeItem>, BrainError> {
        let sql = format!(
            "SELECT {ITEM_COLS} FROM knowledge_items k
             WHERE k.brain_id = ?1 AND k.deleted_at IS NULL
               AND k.status IN ('verified','accepted')
               AND (k.priority = 'critical'
                    OR (k.type = 'card' AND k.card_type IN ('constraint','security')))
               AND (k.branch IS NULL OR ?2 IS NULL OR k.branch = ?2)
             ORDER BY k.priority, k.updated_at DESC LIMIT 50"
        );
        let mut stmt = self.connection().prepare(&sql).map_err(storage_err)?;
        let mut rows = stmt.query(params![brain_id, branch]).map_err(storage_err)?;
        let mut items = Vec::new();
        while let Some(row) = rows.next().map_err(storage_err)? {
            items.push(row_to_item(row)?);
        }
        Ok(items)
    }

    fn exact_item(&self, brain_id: &str, token: &str) -> Result<Option<KnowledgeItem>, BrainError> {
        let sql = format!(
            "SELECT {ITEM_COLS} FROM knowledge_items k
             WHERE k.brain_id = ?1 AND k.deleted_at IS NULL
               AND (lower(k.slug) = ?2 OR lower(k.title) = ?2)
             LIMIT 1"
        );
        let mut stmt = self.connection().prepare(&sql).map_err(storage_err)?;
        let mut rows = stmt.query(params![brain_id, token]).map_err(storage_err)?;
        match rows.next().map_err(storage_err)? {
            Some(row) => Ok(Some(row_to_item(row)?)),
            None => Ok(None),
        }
    }

    fn items_with_tag(&self, brain_id: &str, tag: &str) -> Result<Vec<String>, BrainError> {
        let mut stmt = self
            .connection()
            .prepare(
                "SELECT k.id FROM knowledge_items k
                 JOIN item_tags it ON it.item_id = k.id
                 JOIN tags t ON t.id = it.tag_id
                 WHERE k.brain_id = ?1 AND k.deleted_at IS NULL AND t.name = ?2
                 LIMIT 20",
            )
            .map_err(storage_err)?;
        let mut rows = stmt.query(params![brain_id, tag]).map_err(storage_err)?;
        let mut ids = Vec::new();
        while let Some(row) = rows.next().map_err(storage_err)? {
            ids.push(row.get(0).map_err(storage_err)?);
        }
        Ok(ids)
    }

    fn context_pack_by_id(&self, brain_id: &str, id: &str) -> Result<Option<String>, BrainError> {
        self.connection()
            .query_row(
                "SELECT payload FROM context_packs WHERE id = ?1 AND brain_id = ?2",
                params![id, brain_id],
                |row| row.get(0),
            )
            .optional()
            .map_err(storage_err)
    }
}

fn insert_candidate(
    candidates: &mut HashMap<String, (f64, ContextItem)>,
    item: KnowledgeItem,
    score: f64,
    reason: &str,
) {
    match candidates.get_mut(&item.id) {
        Some((best, context_item)) => {
            if score > *best {
                *best = score;
                context_item.score = score;
                context_item.reason = reason.to_string();
            }
        }
        None => {
            candidates.insert(
                item.id.clone(),
                (score, to_context_item(&item, score, reason)),
            );
        }
    }
}

fn to_context_item(item: &KnowledgeItem, score: f64, reason: &str) -> ContextItem {
    let kind = item
        .card_type
        .as_ref()
        .map(|card_type| format!("{}:{}", item.kind, card_type))
        .unwrap_or_else(|| item.kind.as_str().to_string());
    ContextItem {
        id: item.id.clone(),
        kind,
        title: item.title.clone(),
        summary: item.summary.clone(),
        content: item.content.clone(),
        score,
        status: item.status.as_str().to_string(),
        tags: item.tags.clone(),
        path: None,
        reason: reason.to_string(),
    }
}

fn item_tokens(item: &ContextItem) -> u32 {
    estimate_tokens(&item.title)
        + estimate_tokens(&item.summary)
        + estimate_tokens(&item.content)
        + 4
}

fn task_tokens(task: &str) -> Vec<String> {
    let mut seen = HashSet::new();
    let mut tokens = Vec::new();
    for token in task
        .split(|ch: char| !ch.is_alphanumeric())
        .filter(|token| token.chars().count() > 2)
    {
        let token = token.to_lowercase();
        if seen.insert(token.clone()) {
            tokens.push(token);
        }
    }
    tokens
}
