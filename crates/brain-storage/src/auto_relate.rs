use std::collections::HashSet;
use std::time::Duration;

use brain_core::{
    BrainError, CuratorProposal, KnowledgeItem, KnowledgeRelation, RelationOrigin, RelationType,
    new_id,
};
use rusqlite::params;
use serde_json::json;

use crate::embeddings::decode_vector;
use crate::{Storage, storage_err};

const TAG_RELATION_CONFIDENCE: f64 = 0.6;
// Best-effort: acota la latencia del save si el proveedor de embeddings tarda.
const EMBED_TIMEOUT: Duration = Duration::from_secs(10);

#[derive(Clone)]
pub struct AutoRelateOptions {
    /// `None` degrada a relaciones por etiqueta compartida.
    pub embeddings: Option<brain_embeddings::EmbeddingConfig>,
    pub direct_threshold: f64,
    pub propose_threshold: f64,
    pub max_links: usize,
}

impl AutoRelateOptions {
    pub fn new(
        embeddings: Option<brain_embeddings::EmbeddingConfig>,
        direct_threshold: f64,
        propose_threshold: f64,
        max_links: usize,
    ) -> Result<Self, BrainError> {
        if !(0.0..=1.0).contains(&direct_threshold) || !(0.0..=1.0).contains(&propose_threshold) {
            return Err(BrainError::Invalid(
                "los umbrales de auto-relación deben estar entre 0 y 1".into(),
            ));
        }
        if propose_threshold > direct_threshold {
            return Err(BrainError::Invalid(
                "propose_threshold no puede superar a direct_threshold".into(),
            ));
        }
        if max_links == 0 {
            return Err(BrainError::Invalid(
                "max_links debe ser mayor que cero".into(),
            ));
        }
        Ok(Self {
            embeddings,
            direct_threshold,
            propose_threshold,
            max_links,
        })
    }
}

#[derive(Debug, Default)]
pub struct AutoRelateOutcome {
    pub relations: Vec<KnowledgeRelation>,
    pub proposals: Vec<CuratorProposal>,
}

#[derive(Debug, Default)]
pub struct AutoRelateBackfill {
    pub items: usize,
    pub relations: usize,
    pub proposals: usize,
}

impl Storage {
    pub fn auto_relate_new_item(
        &self,
        brain_key: &str,
        item_key: &str,
        options: &AutoRelateOptions,
    ) -> Result<AutoRelateOutcome, BrainError> {
        let brain_id = self.resolve_brain_id(brain_key)?;
        let item = self.get_item(brain_key, item_key)?;
        let mut similarity_hits = Vec::new();
        if let Some(embeddings) = options.embeddings.as_ref()
            && let Ok(Some(profile)) = self.latest_embedding_profile(brain_key)
        {
            let text: String = format!("{}\n{}\n{}", item.title, item.summary, item.content)
                .chars()
                .take(4000)
                .collect();
            if let Ok(mut vectors) =
                brain_embeddings::embed_texts_with_timeout(embeddings, &[text], EMBED_TIMEOUT)
                && let Some(vector) = vectors.pop()
                && vector.len() as u32 == profile.dimensions
            {
                // Shortcut: store_embeddings reconstruye el índice ANN en cada save;
                // cambiar a upsert incremental si el cerebro crece mucho.
                if let Ok(stats) = self.embedding_stats(brain_key, &profile.id) {
                    let _ = self.store_embeddings(
                        brain_key,
                        &profile.id,
                        &[(item.id.clone(), item.content_hash.clone(), vector.clone())],
                        stats.total_items,
                    );
                }
                if let Ok(hits) = self.vector_search(
                    brain_key,
                    &profile.id,
                    &vector,
                    options.max_links.max(5) + 1,
                ) {
                    similarity_hits = hits.into_iter().filter(|(id, _)| id != &item.id).collect();
                }
            }
        }
        self.apply_auto_relate_candidates(brain_key, &brain_id, &item, similarity_hits, options)
    }

    pub fn backfill_auto_relations(
        &self,
        brain_key: &str,
        options: &AutoRelateOptions,
    ) -> Result<AutoRelateBackfill, BrainError> {
        let brain_id = self.resolve_brain_id(brain_key)?;
        let vectors = match self.latest_embedding_profile(brain_key)? {
            Some(profile) => {
                let mut stmt = self
                    .connection()
                    .prepare(
                        "SELECT r.item_id, r.vector FROM embedding_records r
                         JOIN knowledge_items k ON k.id = r.item_id
                         WHERE r.profile_id = ?1 AND r.item_type = 'knowledge'
                           AND k.brain_id = ?2 AND k.deleted_at IS NULL
                           AND k.status IN ('active','accepted','verified','pending_review')
                           AND r.content_hash = k.content_hash
                         ORDER BY k.created_at ASC, k.id ASC",
                    )
                    .map_err(storage_err)?;
                let rows = stmt
                    .query_map(params![profile.id, brain_id], |row| {
                        Ok((row.get::<_, String>(0)?, row.get::<_, Vec<u8>>(1)?))
                    })
                    .map_err(storage_err)?;
                let mut vectors = Vec::new();
                for row in rows {
                    let (id, blob) = row.map_err(storage_err)?;
                    vectors.push((id, decode_vector(&blob)));
                }
                vectors
            }
            None => Vec::new(),
        };
        let item_ids = {
            let mut stmt = self
                .connection()
                .prepare(
                    "SELECT id FROM knowledge_items
                     WHERE brain_id = ?1 AND deleted_at IS NULL
                       AND status IN ('active','accepted','verified','pending_review')
                     ORDER BY created_at ASC, id ASC",
                )
                .map_err(storage_err)?;
            let rows = stmt
                .query_map(params![brain_id], |row| row.get::<_, String>(0))
                .map_err(storage_err)?;
            let mut ids = Vec::new();
            for row in rows {
                ids.push(row.map_err(storage_err)?);
            }
            ids
        };
        let mut result = AutoRelateBackfill::default();
        for item_id in item_ids {
            let item = self.get_item(brain_key, &item_id)?;
            let mut similarity_hits = Vec::new();
            if let Some((_, vector)) = vectors.iter().find(|(id, _)| id == &item.id) {
                similarity_hits = vectors
                    .iter()
                    .filter(|(other_id, _)| other_id != &item.id)
                    .map(|(other_id, other_vector)| {
                        (
                            other_id.clone(),
                            f64::from(brain_embeddings::cosine(vector, other_vector)),
                        )
                    })
                    .filter(|(_, score)| *score >= options.propose_threshold)
                    .collect();
                similarity_hits.sort_by(|left, right| {
                    right
                        .1
                        .partial_cmp(&left.1)
                        .unwrap_or(std::cmp::Ordering::Equal)
                });
            }
            let outcome = self.apply_auto_relate_candidates(
                brain_key,
                &brain_id,
                &item,
                similarity_hits,
                options,
            )?;
            result.items += 1;
            result.relations += outcome.relations.len();
            result.proposals += outcome.proposals.len();
        }
        Ok(result)
    }

    fn apply_auto_relate_candidates(
        &self,
        brain_key: &str,
        brain_id: &str,
        item: &KnowledgeItem,
        similarity_hits: Vec<(String, f64)>,
        options: &AutoRelateOptions,
    ) -> Result<AutoRelateOutcome, BrainError> {
        let mut outcome = AutoRelateOutcome::default();
        let mut linked = self.linked_item_ids(brain_id, &item.id)?;

        for (target, score) in &similarity_hits {
            if outcome.relations.len() >= options.max_links {
                break;
            }
            if *score < options.direct_threshold || linked.contains(target) {
                continue;
            }
            if let Some(relation) = self.create_auto_relation(
                brain_key,
                &item.id,
                target,
                score.clamp(0.0, 1.0),
                &mut linked,
            )? {
                outcome.relations.push(relation);
            }
        }

        if !item.tags.is_empty() && outcome.relations.len() < options.max_links {
            let tag_candidates =
                self.tag_related_candidates(brain_id, &item.id, (options.max_links * 3).max(10))?;
            for target in tag_candidates {
                if outcome.relations.len() >= options.max_links {
                    break;
                }
                if linked.contains(&target) {
                    continue;
                }
                if let Some(relation) = self.create_auto_relation(
                    brain_key,
                    &item.id,
                    &target,
                    TAG_RELATION_CONFIDENCE,
                    &mut linked,
                )? {
                    outcome.relations.push(relation);
                }
            }
        }

        for (target, score) in &similarity_hits {
            if outcome.proposals.len() >= options.max_links {
                break;
            }
            if *score < options.propose_threshold
                || *score >= options.direct_threshold
                || linked.contains(target)
            {
                continue;
            }
            if let Some(proposal) = self.create_auto_relate_proposal(
                brain_key,
                brain_id,
                &item.id,
                target,
                *score,
                item.revision,
            )? {
                linked.insert(target.clone());
                outcome.proposals.push(proposal);
            }
        }

        Ok(outcome)
    }

    fn linked_item_ids(
        &self,
        brain_id: &str,
        item_id: &str,
    ) -> Result<HashSet<String>, BrainError> {
        let mut stmt = self
            .connection()
            .prepare(
                "SELECT CASE WHEN source_id = ?2 THEN target_id ELSE source_id END
                 FROM knowledge_relations
                 WHERE brain_id = ?1 AND (source_id = ?2 OR target_id = ?2)",
            )
            .map_err(storage_err)?;
        let rows = stmt
            .query_map(params![brain_id, item_id], |row| row.get::<_, String>(0))
            .map_err(storage_err)?;
        let mut ids = HashSet::new();
        for row in rows {
            ids.insert(row.map_err(storage_err)?);
        }
        Ok(ids)
    }

    fn tag_related_candidates(
        &self,
        brain_id: &str,
        item_id: &str,
        limit: usize,
    ) -> Result<Vec<String>, BrainError> {
        let mut stmt = self
            .connection()
            .prepare(
                "SELECT k.id, COUNT(*) AS shared
                 FROM item_tags mine
                 JOIN item_tags other ON other.tag_id = mine.tag_id
                   AND other.item_id <> mine.item_id
                 JOIN knowledge_items k ON k.id = other.item_id
                 WHERE mine.item_id = ?1 AND k.brain_id = ?2
                   AND k.deleted_at IS NULL AND k.status <> 'archived'
                 GROUP BY k.id ORDER BY shared DESC, k.updated_at DESC LIMIT ?3",
            )
            .map_err(storage_err)?;
        let rows = stmt
            .query_map(params![item_id, brain_id, limit as i64], |row| {
                row.get::<_, String>(0)
            })
            .map_err(storage_err)?;
        let mut ids = Vec::new();
        for row in rows {
            ids.push(row.map_err(storage_err)?);
        }
        Ok(ids)
    }

    fn create_auto_relation(
        &self,
        brain_key: &str,
        source: &str,
        target: &str,
        confidence: f64,
        linked: &mut HashSet<String>,
    ) -> Result<Option<KnowledgeRelation>, BrainError> {
        match self.add_relation(
            brain_key,
            source,
            target,
            RelationType::RelatedTo,
            confidence,
            RelationOrigin::Curator,
        ) {
            Ok(relation) => {
                linked.insert(target.to_string());
                Ok(Some(relation))
            }
            Err(BrainError::Conflict(_)) => Ok(None),
            Err(error) => Err(error),
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn create_auto_relate_proposal(
        &self,
        brain_key: &str,
        brain_id: &str,
        source: &str,
        target: &str,
        score: f64,
        base_revision: u32,
    ) -> Result<Option<CuratorProposal>, BrainError> {
        let target_pattern = format!("%\"target_id\":\"{target}\"%");
        let source_pattern = format!("%\"target_id\":\"{source}\"%");
        let already: bool = self
            .connection()
            .query_row(
                "SELECT EXISTS(SELECT 1 FROM curator_proposals
                 WHERE brain_id = ?1 AND kind = 'relate' AND status IN ('proposed','approved')
                   AND ((item_id = ?2 AND evidence LIKE ?3)
                     OR (item_id = ?4 AND evidence LIKE ?5)))",
                params![brain_id, source, target_pattern, target, source_pattern],
                |row| row.get(0),
            )
            .map_err(storage_err)?;
        if already {
            return Ok(None);
        }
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
                    format!("similitud semántica {score:.2} sin relación explícita"),
                    json!({
                        "source_id": source,
                        "target_id": target,
                        "relation_type": "related_to",
                        "similarity": score
                    })
                    .to_string(),
                    "crear relación related_to",
                    base_revision
                ],
            )
            .map_err(storage_err)?;
        Ok(Some(self.get_curator_proposal(brain_key, &proposal_id)?))
    }
}
