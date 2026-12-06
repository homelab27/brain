//! Almacenamiento SQLite: apertura, PRAGMAs y migraciones.

use std::fs;
use std::path::{Path, PathBuf};
use std::time::Duration;

use brain_core::{BrainError, SCHEMA_VERSION};
use rusqlite::{Connection, params};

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

pub use backup::verify_integrity;
pub use brains::NewBrain;
pub use code::ScanContext;
pub use embeddings::EmbeddingSource;
pub use knowledge::{ItemDetails, NewItem, NewSource, SearchHit, SearchOptions, UpdateItem};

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
        let conn = Connection::open(path).map_err(storage_err)?;
        let storage = Self::from_conn(conn, Some(path.to_path_buf()))?;
        restrict_database_files(path);
        Ok(storage)
    }

    pub fn open_in_memory() -> Result<Self, BrainError> {
        let conn = Connection::open_in_memory().map_err(storage_err)?;
        Self::from_conn(conn, None)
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

pub(crate) fn storage_err(error: rusqlite::Error) -> BrainError {
    BrainError::Storage(error.to_string())
}
