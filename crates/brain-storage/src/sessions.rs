use brain_core::{
    BrainError, Session, SessionEvent, SessionStatus, SessionSummary, SessionSummaryInput, new_id,
};
use rusqlite::{OptionalExtension, params, params_from_iter, types::Value};

use crate::{Storage, storage_err};

impl Storage {
    pub fn start_session(
        &self,
        brain_key: &str,
        goal: &str,
        agent: Option<&str>,
        client: Option<&str>,
    ) -> Result<Session, BrainError> {
        let brain_id = self.resolve_brain_id(brain_key)?;
        let goal = goal.trim();
        if goal.is_empty() {
            return Err(BrainError::Invalid("la sesión necesita un objetivo".into()));
        }
        let id = new_id();
        self.connection()
            .execute(
                "INSERT INTO sessions (id, brain_id, goal, agent, client) VALUES (?1, ?2, ?3, ?4, ?5)",
                params![id, brain_id, goal, agent, client],
            )
            .map_err(storage_err)?;
        self.get_session(&id)
    }

    pub fn get_session(&self, id: &str) -> Result<Session, BrainError> {
        self.connection()
            .query_row(
                "SELECT id, brain_id, goal, agent, client, status, summary, started_at,
                        closed_at, metadata FROM sessions WHERE id = ?1",
                params![id],
                row_to_session,
            )
            .optional()
            .map_err(storage_err)?
            .ok_or_else(|| BrainError::NotFound(format!("sesión '{id}'")))
    }

    pub fn list_sessions(
        &self,
        brain_key: &str,
        status: Option<SessionStatus>,
        limit: usize,
    ) -> Result<Vec<Session>, BrainError> {
        self.list_sessions_page(brain_key, status, limit, 0)
    }

    pub fn list_sessions_page(
        &self,
        brain_key: &str,
        status: Option<SessionStatus>,
        limit: usize,
        offset: usize,
    ) -> Result<Vec<Session>, BrainError> {
        let brain_id = self.resolve_brain_id(brain_key)?;
        let mut sql = String::from(
            "SELECT id, brain_id, goal, agent, client, status, summary, started_at,
                    closed_at, metadata FROM sessions WHERE brain_id = ?1",
        );
        let mut values = vec![Value::Text(brain_id)];
        if let Some(status) = status {
            sql.push_str(" AND status = ?");
            values.push(Value::Text(status.as_str().into()));
        }
        sql.push_str(" ORDER BY started_at DESC LIMIT ? OFFSET ?");
        values.push(Value::Integer(limit as i64));
        values.push(Value::Integer(offset as i64));
        let mut stmt = self.connection().prepare(&sql).map_err(storage_err)?;
        let mut rows = stmt.query(params_from_iter(values)).map_err(storage_err)?;
        let mut sessions = Vec::new();
        while let Some(row) = rows.next().map_err(storage_err)? {
            sessions
                .push(row_to_session(row).map_err(|error| BrainError::Storage(error.to_string()))?);
        }
        Ok(sessions)
    }

    pub fn add_session_event(
        &self,
        session_id: &str,
        kind: &str,
        payload: serde_json::Value,
    ) -> Result<SessionEvent, BrainError> {
        self.get_session(session_id)?;
        let payload = serde_json::to_string(&payload)
            .map_err(|error| BrainError::Invalid(error.to_string()))?;
        let tx = self
            .connection()
            .unchecked_transaction()
            .map_err(storage_err)?;
        let seq: i64 = tx
            .query_row(
                "SELECT COALESCE(MAX(seq), 0) + 1 FROM session_events WHERE session_id = ?1",
                params![session_id],
                |row| row.get(0),
            )
            .map_err(storage_err)?;
        let id = new_id();
        tx.execute(
            "INSERT INTO session_events (id, session_id, seq, kind, payload)
             VALUES (?1, ?2, ?3, ?4, ?5)",
            params![id, session_id, seq, kind.trim(), payload],
        )
        .map_err(storage_err)?;
        tx.commit().map_err(storage_err)?;
        self.event_by_id(&id)
    }

    pub fn list_session_events(&self, session_id: &str) -> Result<Vec<SessionEvent>, BrainError> {
        self.get_session(session_id)?;
        let mut stmt = self
            .connection()
            .prepare(
                "SELECT id, session_id, seq, kind, payload, created_at
                 FROM session_events WHERE session_id = ?1 ORDER BY seq",
            )
            .map_err(storage_err)?;
        let mut rows = stmt.query(params![session_id]).map_err(storage_err)?;
        let mut events = Vec::new();
        while let Some(row) = rows.next().map_err(storage_err)? {
            let payload: String = row.get(4).map_err(storage_err)?;
            events.push(SessionEvent {
                id: row.get(0).map_err(storage_err)?,
                session_id: row.get(1).map_err(storage_err)?,
                seq: row.get(2).map_err(storage_err)?,
                kind: row.get(3).map_err(storage_err)?,
                payload: serde_json::from_str(&payload).unwrap_or_else(|_| serde_json::json!({})),
                created_at: row.get(5).map_err(storage_err)?,
            });
        }
        Ok(events)
    }

    pub fn close_session(
        &self,
        session_id: &str,
        input: SessionSummaryInput,
    ) -> Result<SessionSummary, BrainError> {
        self.record_session_summary(session_id, input, true)
    }

    pub fn record_session_summary(
        &self,
        session_id: &str,
        input: SessionSummaryInput,
        close: bool,
    ) -> Result<SessionSummary, BrainError> {
        let session = self.get_session(session_id)?;
        if session.status == SessionStatus::Closed {
            if close && let Some(summary) = self.session_summaries(session_id)?.into_iter().next() {
                return Ok(summary);
            }
            return Err(BrainError::Conflict("la sesión ya está cerrada".into()));
        }
        let goal = if input.goal.trim().is_empty() {
            session.goal.clone()
        } else {
            input.goal.trim().to_string()
        };
        let done = serde_json::to_string(&input.done).map_err(invalid_json)?;
        let discovered = serde_json::to_string(&input.discovered).map_err(invalid_json)?;
        let decided = serde_json::to_string(&input.decided).map_err(invalid_json)?;
        let pending = serde_json::to_string(&input.pending).map_err(invalid_json)?;
        let notes = input.notes.trim().to_string();
        let summary_text = if notes.is_empty() {
            goal.clone()
        } else {
            notes.clone()
        };
        let summary_id = new_id();
        let tx = self
            .connection()
            .unchecked_transaction()
            .map_err(storage_err)?;
        tx.execute(
            "INSERT INTO session_summaries
             (id, session_id, goal, done, discovered, decided, pending, notes)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8)",
            params![
                summary_id, session_id, goal, done, discovered, decided, pending, notes
            ],
        )
        .map_err(storage_err)?;
        if close {
            tx.execute(
                "UPDATE sessions SET status = 'closed', summary = ?1,
                 closed_at = strftime('%Y-%m-%dT%H:%M:%fZ','now') WHERE id = ?2",
                params![summary_text, session_id],
            )
            .map_err(storage_err)?;
        } else {
            tx.execute(
                "UPDATE sessions SET summary = ?1 WHERE id = ?2",
                params![summary_text, session_id],
            )
            .map_err(storage_err)?;
        }
        tx.commit().map_err(storage_err)?;
        self.summary_by_id(&summary_id)
    }

    pub fn session_summaries(&self, session_id: &str) -> Result<Vec<SessionSummary>, BrainError> {
        let mut stmt = self
            .connection()
            .prepare(
                "SELECT id, session_id, goal, done, discovered, decided, pending, notes,
                        created_at FROM session_summaries
                 WHERE session_id = ?1 ORDER BY created_at DESC, rowid DESC",
            )
            .map_err(storage_err)?;
        let mut rows = stmt.query(params![session_id]).map_err(storage_err)?;
        let mut summaries = Vec::new();
        while let Some(row) = rows.next().map_err(storage_err)? {
            summaries.push(row_to_summary(row).map_err(storage_err)?);
        }
        Ok(summaries)
    }

    fn event_by_id(&self, id: &str) -> Result<SessionEvent, BrainError> {
        self.connection()
            .query_row(
                "SELECT id, session_id, seq, kind, payload, created_at
                 FROM session_events WHERE id = ?1",
                params![id],
                |row| {
                    let payload: String = row.get(4)?;
                    Ok(SessionEvent {
                        id: row.get(0)?,
                        session_id: row.get(1)?,
                        seq: row.get(2)?,
                        kind: row.get(3)?,
                        payload: serde_json::from_str(&payload)
                            .unwrap_or_else(|_| serde_json::json!({})),
                        created_at: row.get(5)?,
                    })
                },
            )
            .optional()
            .map_err(storage_err)?
            .ok_or_else(|| BrainError::NotFound(format!("evento '{id}'")))
    }

    fn summary_by_id(&self, id: &str) -> Result<SessionSummary, BrainError> {
        self.connection()
            .query_row(
                "SELECT id, session_id, goal, done, discovered, decided, pending, notes,
                        created_at FROM session_summaries WHERE id = ?1",
                params![id],
                row_to_summary,
            )
            .optional()
            .map_err(storage_err)?
            .ok_or_else(|| BrainError::NotFound(format!("resumen '{id}'")))
    }
}

fn row_to_session(row: &rusqlite::Row<'_>) -> rusqlite::Result<Session> {
    let status: String = row.get(5)?;
    let metadata: String = row.get(9)?;
    Ok(Session {
        id: row.get(0)?,
        brain_id: row.get(1)?,
        goal: row.get(2)?,
        agent: row.get(3)?,
        client: row.get(4)?,
        status: status.parse().map_err(|error: String| {
            rusqlite::Error::InvalidColumnType(5, error, rusqlite::types::Type::Text)
        })?,
        summary: row.get(6)?,
        started_at: row.get(7)?,
        closed_at: row.get(8)?,
        metadata: serde_json::from_str(&metadata).unwrap_or_else(|_| serde_json::json!({})),
    })
}

fn row_to_summary(row: &rusqlite::Row<'_>) -> rusqlite::Result<SessionSummary> {
    let done: String = row.get(3)?;
    let discovered: String = row.get(4)?;
    let decided: String = row.get(5)?;
    let pending: String = row.get(6)?;
    Ok(SessionSummary {
        id: row.get(0)?,
        session_id: row.get(1)?,
        goal: row.get(2)?,
        done: parse_list(&done),
        discovered: parse_list(&discovered),
        decided: parse_list(&decided),
        pending: parse_list(&pending),
        notes: row.get(7)?,
        created_at: row.get(8)?,
    })
}

fn parse_list(value: &str) -> Vec<String> {
    serde_json::from_str(value).unwrap_or_default()
}

fn invalid_json(error: serde_json::Error) -> BrainError {
    BrainError::Invalid(error.to_string())
}
