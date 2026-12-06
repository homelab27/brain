use brain_core::{BrainError, ContextPack, ContextPackInfo};
use rusqlite::params;

use crate::{Storage, storage_err};

impl Storage {
    pub fn list_context_packs(
        &self,
        brain_key: &str,
        limit: usize,
    ) -> Result<Vec<ContextPackInfo>, BrainError> {
        let brain_id = self.resolve_brain_id(brain_key)?;
        let mut stmt = self
            .connection()
            .prepare(
                "SELECT id, task, budget_tokens, estimated_tokens, created_at
                 FROM context_packs WHERE brain_id = ?1
                 ORDER BY created_at DESC LIMIT ?2",
            )
            .map_err(storage_err)?;
        let mut rows = stmt
            .query(params![brain_id, limit as i64])
            .map_err(storage_err)?;
        let mut packs = Vec::new();
        while let Some(row) = rows.next().map_err(storage_err)? {
            packs.push(ContextPackInfo {
                id: row.get(0).map_err(storage_err)?,
                task: row.get(1).map_err(storage_err)?,
                budget_tokens: row.get(2).map_err(storage_err)?,
                estimated_tokens: row.get(3).map_err(storage_err)?,
                created_at: row.get(4).map_err(storage_err)?,
            });
        }
        Ok(packs)
    }

    pub fn get_context_pack(&self, brain_key: &str, id: &str) -> Result<ContextPack, BrainError> {
        let brain_id = self.resolve_brain_id(brain_key)?;
        let payload = self
            .context_pack_by_id(&brain_id, id)?
            .ok_or_else(|| BrainError::NotFound(format!("context pack '{id}'")))?;
        serde_json::from_str(&payload).map_err(|error| BrainError::Storage(error.to_string()))
    }

    pub fn delete_context_pack(&self, brain_key: &str, id: &str) -> Result<(), BrainError> {
        let brain_id = self.resolve_brain_id(brain_key)?;
        let changed = self
            .connection()
            .execute(
                "DELETE FROM context_packs WHERE id = ?1 AND brain_id = ?2",
                params![id, brain_id],
            )
            .map_err(storage_err)?;
        if changed == 0 {
            return Err(BrainError::NotFound(format!("context pack '{id}'")));
        }
        Ok(())
    }
}
