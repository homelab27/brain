use std::fs;
use std::path::Path;
use std::time::Duration;

use brain_core::BrainError;
use rusqlite::Connection;
use rusqlite::backup::Backup;

use crate::{Storage, storage_err};

impl Storage {
    pub fn backup_to(&self, path: &Path) -> Result<(), BrainError> {
        if path.exists() {
            fs::remove_file(path)?;
        }
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent)?;
        }
        let mut destination = Connection::open(path).map_err(storage_err)?;
        {
            let backup = Backup::new(&self.conn, &mut destination).map_err(storage_err)?;
            backup
                .run_to_completion(100, Duration::from_millis(10), None)
                .map_err(storage_err)?;
        }
        drop(destination);
        verify_integrity(path)
    }

    pub fn restore_from(&mut self, path: &Path) -> Result<(), BrainError> {
        verify_integrity(path)?;
        let source = Connection::open(path).map_err(storage_err)?;
        {
            let backup = Backup::new(&source, &mut self.conn).map_err(storage_err)?;
            backup
                .run_to_completion(100, Duration::from_millis(10), None)
                .map_err(storage_err)?;
        }
        drop(source);
        self.migrate()?;
        Ok(())
    }
}

pub fn verify_integrity(path: &Path) -> Result<(), BrainError> {
    let connection = Connection::open(path).map_err(storage_err)?;
    let result: String = connection
        .query_row("PRAGMA integrity_check", [], |row| row.get(0))
        .map_err(storage_err)?;
    if result != "ok" {
        return Err(BrainError::Storage(format!(
            "backup corrupto ({path:?}): {result}"
        )));
    }
    Ok(())
}
