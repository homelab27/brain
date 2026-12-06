use brain_core::{Brain, BrainError, BrainKind, new_id, slugify, validate_slug};
use rusqlite::{Row, params};

use crate::{Storage, storage_err};

const COLS: &str = "id, slug, name, description, kind, status, settings, created_at, updated_at";

pub struct NewBrain<'a> {
    pub name: &'a str,
    pub description: &'a str,
    pub kind: BrainKind,
    pub slug: Option<&'a str>,
}

impl<'a> NewBrain<'a> {
    pub fn new(name: &'a str) -> Self {
        Self {
            name,
            description: "",
            kind: BrainKind::Project,
            slug: None,
        }
    }
}

impl Storage {
    pub fn create_brain(&self, input: NewBrain<'_>) -> Result<Brain, BrainError> {
        let name = input.name.trim();
        if name.is_empty() {
            return Err(BrainError::Invalid("el nombre no puede estar vacío".into()));
        }
        if name.chars().count() > 120 {
            return Err(BrainError::Invalid(
                "el nombre supera los 120 caracteres".into(),
            ));
        }
        let slug = match input.slug {
            Some(slug) => {
                let slug = slug.trim();
                validate_slug(slug)?;
                slug.to_string()
            }
            None => slugify(name)?,
        };
        let exists: bool = self
            .connection()
            .query_row(
                "SELECT EXISTS(SELECT 1 FROM brains WHERE slug = ?1)",
                params![slug],
                |row| row.get(0),
            )
            .map_err(storage_err)?;
        if exists {
            return Err(BrainError::Conflict(format!(
                "ya existe un brain con slug '{slug}'"
            )));
        }
        let id = new_id();
        self.connection()
            .execute(
                "INSERT INTO brains (id, slug, name, description, kind) VALUES (?1, ?2, ?3, ?4, ?5)",
                params![id, slug, name, input.description.trim(), input.kind.as_str()],
            )
            .map_err(storage_err)?;
        self.get_brain(&id)
    }

    pub fn get_brain(&self, key: &str) -> Result<Brain, BrainError> {
        let sql = format!("SELECT {COLS} FROM brains WHERE id = ?1 OR slug = ?1");
        let mut stmt = self.connection().prepare(&sql).map_err(storage_err)?;
        let mut rows = stmt.query(params![key]).map_err(storage_err)?;
        match rows.next().map_err(storage_err)? {
            Some(row) => row_to_brain(row),
            None => Err(BrainError::NotFound(format!("brain '{key}'"))),
        }
    }

    pub fn list_brains(&self, include_archived: bool) -> Result<Vec<Brain>, BrainError> {
        let sql = if include_archived {
            format!("SELECT {COLS} FROM brains ORDER BY name COLLATE NOCASE, slug")
        } else {
            format!(
                "SELECT {COLS} FROM brains WHERE status = 'active' ORDER BY name COLLATE NOCASE, slug"
            )
        };
        let mut stmt = self.connection().prepare(&sql).map_err(storage_err)?;
        let mut rows = stmt.query([]).map_err(storage_err)?;
        let mut brains = Vec::new();
        while let Some(row) = rows.next().map_err(storage_err)? {
            brains.push(row_to_brain(row)?);
        }
        Ok(brains)
    }

    pub fn rename_brain(&self, key: &str, new_name: &str) -> Result<Brain, BrainError> {
        let name = new_name.trim();
        if name.is_empty() {
            return Err(BrainError::Invalid("el nombre no puede estar vacío".into()));
        }
        let changed = self
            .connection()
            .execute(
                "UPDATE brains SET name = ?1, updated_at = strftime('%Y-%m-%dT%H:%M:%fZ','now')
                 WHERE id = ?2 OR slug = ?2",
                params![name, key],
            )
            .map_err(storage_err)?;
        if changed == 0 {
            return Err(BrainError::NotFound(format!("brain '{key}'")));
        }
        self.get_brain(key)
    }

    pub fn archive_brain(&self, key: &str) -> Result<Brain, BrainError> {
        let changed = self
            .connection()
            .execute(
                "UPDATE brains SET status = 'archived', updated_at = strftime('%Y-%m-%dT%H:%M:%fZ','now')
                 WHERE id = ?1 OR slug = ?1",
                params![key],
            )
            .map_err(storage_err)?;
        if changed == 0 {
            return Err(BrainError::NotFound(format!("brain '{key}'")));
        }
        self.get_brain(key)
    }

    pub fn delete_brain(&self, key: &str) -> Result<(), BrainError> {
        let changed = self
            .connection()
            .execute(
                "DELETE FROM brains WHERE id = ?1 OR slug = ?1",
                params![key],
            )
            .map_err(storage_err)?;
        if changed == 0 {
            return Err(BrainError::NotFound(format!("brain '{key}'")));
        }
        Ok(())
    }

    /// Devuelve (total, activos).
    pub fn brain_counts(&self) -> Result<(i64, i64), BrainError> {
        self.connection()
            .query_row(
                "SELECT COUNT(*), COALESCE(SUM(status = 'active'), 0) FROM brains",
                [],
                |row| Ok((row.get(0)?, row.get(1)?)),
            )
            .map_err(storage_err)
    }
}

fn row_to_brain(row: &Row<'_>) -> Result<Brain, BrainError> {
    let kind: String = row.get(4).map_err(storage_err)?;
    let status: String = row.get(5).map_err(storage_err)?;
    let settings: String = row.get(6).map_err(storage_err)?;
    Ok(Brain {
        id: row.get(0).map_err(storage_err)?,
        slug: row.get(1).map_err(storage_err)?,
        name: row.get(2).map_err(storage_err)?,
        description: row.get(3).map_err(storage_err)?,
        kind: kind.parse().map_err(BrainError::Storage)?,
        status: status.parse().map_err(BrainError::Storage)?,
        settings: serde_json::from_str(&settings)
            .map_err(|error| BrainError::Storage(error.to_string()))?,
        created_at: row.get(7).map_err(storage_err)?,
        updated_at: row.get(8).map_err(storage_err)?,
    })
}
