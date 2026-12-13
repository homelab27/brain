use std::str::FromStr;

use brain_core::{
    BrainError, ContextPack, ContextRequest, GeneratedItem, GenerationJob, ItemStatus,
    KnowledgeType, Priority, new_id, slugify,
};
use rusqlite::{OptionalExtension, params};
use serde_json::{Value, json};

use crate::{Storage, storage_err};

impl Storage {
    pub fn prepare_generation(
        &self,
        brain_key: &str,
        kind: &str,
        task: &str,
        budget_tokens: u32,
        include_code: bool,
    ) -> Result<(GenerationJob, ContextPack), BrainError> {
        if !matches!(kind, "wiki" | "card") {
            return Err(BrainError::Invalid(format!(
                "tipo de generación no soportado: {kind}"
            )));
        }
        let brain_id = self.resolve_brain_id(brain_key)?;
        let context = self.build_context_pack(
            brain_key,
            ContextRequest {
                task: task.to_string(),
                budget_tokens,
                include_code,
                ..ContextRequest::default()
            },
        )?;
        let id = new_id();
        let payload = json!({
            "generation_kind": kind,
            "task": task,
            "budget_tokens": budget_tokens,
            "include_code": include_code,
            "context_pack_id": context.id
        });
        self.connection()
            .execute(
                "INSERT INTO jobs (id, brain_id, kind, status, payload)
                 VALUES (?1, ?2, 'generation', 'awaiting_agent', ?3)",
                params![id, brain_id, payload.to_string()],
            )
            .map_err(storage_err)?;
        Ok((self.get_generation_job(brain_key, &id)?, context))
    }

    pub fn get_generation_job(
        &self,
        brain_key: &str,
        id: &str,
    ) -> Result<GenerationJob, BrainError> {
        let brain_id = self.resolve_brain_id(brain_key)?;
        self.connection()
            .query_row(
                "SELECT id, kind, status, payload, result, error, created_at FROM jobs
                 WHERE id = ?1 AND brain_id = ?2",
                params![id, brain_id],
                row_to_generation_job,
            )
            .optional()
            .map_err(storage_err)?
            .ok_or_else(|| BrainError::NotFound(format!("job '{id}'")))
    }

    pub fn list_generation_jobs(
        &self,
        brain_key: &str,
        limit: usize,
    ) -> Result<Vec<GenerationJob>, BrainError> {
        let brain_id = self.resolve_brain_id(brain_key)?;
        let mut stmt = self
            .connection()
            .prepare(
                "SELECT id, kind, status, payload, result, error, created_at FROM jobs
                 WHERE brain_id = ?1 AND kind = 'generation'
                 ORDER BY created_at DESC LIMIT ?2",
            )
            .map_err(storage_err)?;
        let mut rows = stmt
            .query(params![brain_id, limit as i64])
            .map_err(storage_err)?;
        let mut jobs = Vec::new();
        while let Some(row) = rows.next().map_err(storage_err)? {
            jobs.push(row_to_generation_job(row).map_err(storage_err)?);
        }
        Ok(jobs)
    }

    pub fn submit_generation(
        &self,
        brain_key: &str,
        job_id: &str,
        items: &[GeneratedItem],
    ) -> Result<GenerationJob, BrainError> {
        let job = self.get_generation_job(brain_key, job_id)?;
        if job.status != "awaiting_agent" {
            return Err(BrainError::Conflict(format!(
                "el job está en estado {}",
                job.status
            )));
        }
        let expected_kind = job
            .payload
            .get("generation_kind")
            .and_then(Value::as_str)
            .unwrap_or("wiki");
        if items.is_empty() {
            return Err(BrainError::Invalid("no hay items generados".into()));
        }
        if items.len() > 50 {
            return Err(BrainError::Invalid(
                "demasiados items generados (máximo 50)".into(),
            ));
        }
        let task = job
            .payload
            .get("task")
            .and_then(Value::as_str)
            .unwrap_or_default();
        let brain_id = self.resolve_brain_id(brain_key)?;
        let tx = self
            .connection()
            .unchecked_transaction()
            .map_err(storage_err)?;
        let mut created = Vec::new();
        for item in items {
            let kind = KnowledgeType::from_str(item.kind.trim())
                .map_err(|error| BrainError::Invalid(format!("item generado inválido: {error}")))?;
            if !matches!(kind, KnowledgeType::Wiki | KnowledgeType::Card)
                || kind.as_str() != expected_kind
            {
                return Err(BrainError::Invalid(format!(
                    "el item '{}' no coincide con el tipo {expected_kind}",
                    item.title
                )));
            }
            let title = item.title.trim();
            if title.is_empty() {
                return Err(BrainError::Invalid("item generado sin título".into()));
            }
            let base_slug = item
                .slug
                .as_deref()
                .map(str::trim)
                .filter(|slug| !slug.is_empty())
                .map(str::to_string)
                .unwrap_or(slugify(title)?);
            let slug = self.unique_generated_slug(&brain_id, kind, &base_slug)?;
            let priority = item
                .priority
                .as_deref()
                .map(Priority::from_str)
                .transpose()
                .map_err(BrainError::Invalid)?;
            let mut input = brain_storage_item(kind, title, &item.content);
            input.slug = Some(&slug);
            input.summary = &item.summary;
            input.tags = item.tags.clone();
            input.status = Some(ItemStatus::PendingReview);
            input.priority = priority;
            input.card_type = item.card_type.as_deref();
            input.allow_duplicate = true;
            input.metadata = json!({
                "generated": true,
                "job_id": job_id,
                "generation_kind": expected_kind,
                "task": task
            });
            let created_item = self.create_item_in(&tx, &brain_id, input)?;
            created.push(created_item);
        }
        let result = json!({"items": created, "count": created.len()});
        self.finish_job(job_id, true, Some(&result), None)?;
        tx.commit().map_err(storage_err)?;
        self.get_generation_job(brain_key, job_id)
    }

    pub fn cancel_generation(
        &self,
        brain_key: &str,
        job_id: &str,
    ) -> Result<GenerationJob, BrainError> {
        let job = self.get_generation_job(brain_key, job_id)?;
        if job.status != "awaiting_agent" {
            return Err(BrainError::Conflict(format!(
                "el job está en estado {}",
                job.status
            )));
        }
        self.connection()
            .execute(
                "UPDATE jobs SET status = 'cancelled',
                 finished_at = strftime('%Y-%m-%dT%H:%M:%fZ','now'),
                 updated_at = strftime('%Y-%m-%dT%H:%M:%fZ','now')
                 WHERE id = ?1",
                params![job_id],
            )
            .map_err(storage_err)?;
        self.get_generation_job(brain_key, job_id)
    }

    pub fn fail_generation(
        &self,
        brain_key: &str,
        job_id: &str,
        error: &str,
    ) -> Result<(), BrainError> {
        self.get_generation_job(brain_key, job_id)?;
        self.finish_job(job_id, false, None, Some(error))
    }

    fn unique_generated_slug(
        &self,
        brain_id: &str,
        kind: KnowledgeType,
        base: &str,
    ) -> Result<String, BrainError> {
        for attempt in 0..20 {
            let candidate = if attempt == 0 {
                base.to_string()
            } else {
                format!("{base}-gen{attempt}")
            };
            let exists: bool = self
                .connection()
                .query_row(
                    "SELECT EXISTS(SELECT 1 FROM knowledge_items
                     WHERE brain_id = ?1 AND type = ?2 AND slug = ?3)",
                    params![brain_id, kind.as_str(), candidate],
                    |row| row.get(0),
                )
                .map_err(storage_err)?;
            if !exists {
                return Ok(candidate);
            }
        }
        Err(BrainError::Conflict(format!(
            "no se encontró un slug libre para '{base}'"
        )))
    }
}

fn brain_storage_item<'a>(
    kind: KnowledgeType,
    title: &'a str,
    content: &'a str,
) -> crate::NewItem<'a> {
    crate::NewItem::new(kind, title, content)
}

fn row_to_generation_job(row: &rusqlite::Row<'_>) -> rusqlite::Result<GenerationJob> {
    let payload: String = row.get(3)?;
    let result: Option<String> = row.get(4)?;
    Ok(GenerationJob {
        id: row.get(0)?,
        kind: row.get(1)?,
        status: row.get(2)?,
        payload: serde_json::from_str(&payload).unwrap_or(Value::Null),
        result: result.and_then(|value| serde_json::from_str(&value).ok()),
        error: row.get(5)?,
        created_at: row.get(6)?,
    })
}
