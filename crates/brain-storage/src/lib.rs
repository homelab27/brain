//! Almacenamiento SQLite: apertura, PRAGMAs y migraciones.

use std::fs;
use std::path::{Path, PathBuf};
use std::time::Duration;

use brain_core::{BrainError, SCHEMA_VERSION};
use rusqlite::{Connection, OpenFlags, params};

mod auto_relate;
mod backup;
mod brains;
mod code;
mod code_graph;
mod context;
mod curator;
mod doctor;
mod embeddings;
mod generation;
mod graph;
mod knowledge;
mod review;
mod sessions;
mod sync;

pub use auto_relate::{AutoRelateBackfill, AutoRelateOptions, AutoRelateOutcome};
pub use backup::verify_integrity;
pub use brains::NewBrain;
pub use code::ScanContext;
pub use embeddings::EmbeddingSource;
pub use knowledge::{
    ItemDetails, ItemSummary, NewItem, NewSource, SearchHit, SearchOptions, UpdateDetails,
    UpdateItem,
};

const MIN_SCHEMA_VERSION: u32 = 1;

const DOWN_MIGRATIONS: &[(u32, &str)] = &[
    (
        2,
        include_str!("../../../migrations/0002_knowledge_memory.down.sql"),
    ),
    (
        3,
        include_str!("../../../migrations/0003_cards_and_reviews.down.sql"),
    ),
    (
        4,
        include_str!("../../../migrations/0004_code_indexes.down.sql"),
    ),
    (
        5,
        include_str!("../../../migrations/0005_embeddings_index.down.sql"),
    ),
    (
        6,
        include_str!("../../../migrations/0006_embedding_ann.down.sql"),
    ),
];

const MIGRATIONS: &[(u32, &str)] = &[
    (1, include_str!("../../../migrations/0001_initial.sql")),
    (
        2,
        include_str!("../../../migrations/0002_knowledge_memory.sql"),
    ),
    (
        3,
        include_str!("../../../migrations/0003_cards_and_reviews.sql"),
    ),
    (4, include_str!("../../../migrations/0004_code_indexes.sql")),
    (
        5,
        include_str!("../../../migrations/0005_embeddings_index.sql"),
    ),
    (
        6,
        include_str!("../../../migrations/0006_embedding_ann.sql"),
    ),
];

pub struct Storage {
    conn: Connection,
    path: Option<PathBuf>,
}

impl Storage {
    pub fn open(path: &Path) -> Result<Self, BrainError> {
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent)?;
        }
        let _ = embeddings::ensure_vec_extension();
        let conn = Connection::open(path).map_err(storage_err)?;
        let storage = Self::from_conn(conn, Some(path.to_path_buf()))?;
        restrict_database_files(path);
        Ok(storage)
    }

    pub fn open_in_memory() -> Result<Self, BrainError> {
        let _ = embeddings::ensure_vec_extension();
        let conn = Connection::open_in_memory().map_err(storage_err)?;
        Self::from_conn(conn, None)
    }

    pub fn open_read_only(path: &Path) -> Result<Self, BrainError> {
        let _ = embeddings::ensure_vec_extension();
        let conn = Connection::open_with_flags(path, OpenFlags::SQLITE_OPEN_READ_ONLY)
            .map_err(storage_err)?;
        conn.busy_timeout(Duration::from_secs(5))
            .map_err(storage_err)?;
        Ok(Self {
            conn,
            path: Some(path.to_path_buf()),
        })
    }

    fn from_conn(conn: Connection, path: Option<PathBuf>) -> Result<Self, BrainError> {
        let mut storage = Self { conn, path };
        storage.configure()?;
        storage.migrate()?;
        Ok(storage)
    }

    fn configure(&self) -> Result<(), BrainError> {
        self.conn
            .busy_timeout(Duration::from_secs(5))
            .map_err(storage_err)?;
        self.conn
            .execute_batch(
                "PRAGMA foreign_keys = ON; PRAGMA journal_mode = WAL; PRAGMA synchronous = NORMAL;",
            )
            .map_err(storage_err)
    }

    fn migrate(&mut self) -> Result<u32, BrainError> {
        self.conn
            .execute_batch(
                "CREATE TABLE IF NOT EXISTS schema_migrations (
                    version INTEGER PRIMARY KEY,
                    applied_at TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%fZ','now'))
                );",
            )
            .map_err(storage_err)?;
        let applied: Option<u32> = self
            .conn
            .query_row("SELECT MAX(version) FROM schema_migrations", [], |row| {
                row.get(0)
            })
            .map_err(storage_err)?;
        let applied = applied.unwrap_or(0);
        for (version, sql) in MIGRATIONS {
            if *version <= applied {
                continue;
            }
            let tx = self.conn.transaction().map_err(storage_err)?;
            tx.execute_batch(sql).map_err(storage_err)?;
            tx.execute(
                "INSERT INTO schema_migrations (version) VALUES (?1)",
                params![version],
            )
            .map_err(storage_err)?;
            tx.commit().map_err(storage_err)?;
        }
        let version = self.schema_version()?;
        if version != SCHEMA_VERSION {
            return Err(BrainError::Storage(format!(
                "esquema v{version}, se esperaba v{SCHEMA_VERSION}"
            )));
        }
        Ok(version)
    }

    pub fn migration_status(&self) -> Result<(u32, Vec<u32>, Vec<u32>), BrainError> {
        let mut stmt = self
            .conn
            .prepare("SELECT version FROM schema_migrations ORDER BY version")
            .map_err(storage_err)?;
        let mut rows = stmt.query([]).map_err(storage_err)?;
        let mut applied = Vec::new();
        while let Some(row) = rows.next().map_err(storage_err)? {
            applied.push(row.get::<_, u32>(0).map_err(storage_err)?);
        }
        let current = applied.last().copied().unwrap_or(0);
        let pending = MIGRATIONS
            .iter()
            .map(|(version, _)| *version)
            .filter(|version| *version > current)
            .collect();
        Ok((current, applied, pending))
    }

    /// Revierte migraciones hasta `target` en una sola transacción.
    /// El llamador debe crear un backup verificable antes de invocar.
    pub fn rollback_to(&self, target: u32) -> Result<Vec<u32>, BrainError> {
        if target < MIN_SCHEMA_VERSION {
            return Err(BrainError::Invalid(format!(
                "no se puede revertir por debajo de v{MIN_SCHEMA_VERSION}"
            )));
        }
        let current = self.schema_version()?;
        if target > current {
            return Err(BrainError::Invalid(format!(
                "la versión objetivo v{target} es mayor que la actual v{current}"
            )));
        }
        if target == current {
            return Ok(Vec::new());
        }
        let mut steps = Vec::new();
        for (version, sql) in DOWN_MIGRATIONS.iter().rev() {
            if *version > target && *version <= current {
                steps.push((*version, *sql));
            }
        }
        let missing: Vec<u32> = ((target + 1)..=current)
            .filter(|version| !steps.iter().any(|(step, _)| step == version))
            .collect();
        if !missing.is_empty() {
            return Err(BrainError::Invalid(format!(
                "faltan migraciones down para: {missing:?}"
            )));
        }
        let tx = self.conn.unchecked_transaction().map_err(storage_err)?;
        for (version, sql) in &steps {
            if *version == 6 {
                drop_ann_tables(&tx)?;
            }
            tx.execute_batch(sql).map_err(storage_err)?;
            tx.execute(
                "DELETE FROM schema_migrations WHERE version = ?1",
                params![version],
            )
            .map_err(storage_err)?;
        }
        tx.commit().map_err(storage_err)?;
        Ok(steps.iter().map(|(version, _)| *version).collect())
    }

    pub fn schema_version(&self) -> Result<u32, BrainError> {
        let version: Option<u32> = self
            .conn
            .query_row("SELECT MAX(version) FROM schema_migrations", [], |row| {
                row.get(0)
            })
            .map_err(storage_err)?;
        Ok(version.unwrap_or(0))
    }

    pub fn brain_count(&self) -> Result<i64, BrainError> {
        self.conn
            .query_row("SELECT COUNT(*) FROM brains", [], |row| row.get(0))
            .map_err(storage_err)
    }

    pub fn path(&self) -> Option<&Path> {
        self.path.as_deref()
    }

    pub fn connection(&self) -> &Connection {
        &self.conn
    }
}

#[cfg(unix)]
fn restrict_database_files(path: &Path) {
    use std::os::unix::fs::PermissionsExt;

    for suffix in ["", "-wal", "-shm"] {
        let target = PathBuf::from(format!("{}{suffix}", path.display()));
        if let Ok(metadata) = fs::metadata(&target) {
            let mut permissions = metadata.permissions();
            permissions.set_mode(0o600);
            let _ = fs::set_permissions(&target, permissions);
        }
    }
}

#[cfg(not(unix))]
fn restrict_database_files(_path: &Path) {}

fn drop_ann_tables(conn: &Connection) -> Result<(), BrainError> {
    let mut stmt = conn
        .prepare(
            "SELECT name FROM sqlite_master
             WHERE type = 'table' AND name LIKE 'embedding_vec_%'",
        )
        .map_err(storage_err)?;
    let mut rows = stmt.query([]).map_err(storage_err)?;
    let mut names = Vec::new();
    while let Some(row) = rows.next().map_err(storage_err)? {
        names.push(row.get::<_, String>(0).map_err(storage_err)?);
    }
    for name in names {
        if name
            .chars()
            .all(|ch| ch.is_ascii_alphanumeric() || ch == '_')
        {
            conn.execute(&format!("DROP TABLE IF EXISTS {name}"), [])
                .map_err(storage_err)?;
        }
    }
    Ok(())
}

pub(crate) fn storage_err(error: rusqlite::Error) -> BrainError {
    BrainError::Storage(error.to_string())
}
