use std::collections::{HashMap, HashSet};
use std::path::Path;

use brain_core::{
    BrainError, CodeFileInfo, Repository, ScanFile, ScanReport, ScanStats, SymbolHit, new_id,
};
use rusqlite::{OptionalExtension, params};
use sha2::{Digest, Sha256};

use crate::{Storage, storage_err};

#[derive(Debug, Clone, Copy, Default)]
pub struct ScanContext<'a> {
    pub branch: Option<&'a str>,
    pub commit: Option<&'a str>,
}

impl Storage {
    pub fn ensure_repository(
        &self,
        brain_key: &str,
        root: &Path,
        name: Option<&str>,
    ) -> Result<Repository, BrainError> {
        let brain_id = self.resolve_brain_id(brain_key)?;
        let canonical = root
            .canonicalize()
            .map_err(|error| BrainError::Invalid(format!("ruta inválida: {error}")))?;
        if !canonical.is_dir() {
            return Err(BrainError::Invalid(
                "la ruta del repositorio no es un directorio".into(),
            ));
        }
        let root_path = canonical.to_string_lossy().to_string();
        if let Some(repository) = self.find_repository_by_path(&brain_id, &root_path)? {
            return Ok(repository);
        }
        let id = new_id();
        let repository_name = name.map(str::to_string).unwrap_or_else(|| {
            canonical
                .file_name()
                .and_then(|part| part.to_str())
                .unwrap_or("repo")
                .to_string()
        });
        self.connection()
            .execute(
                "INSERT INTO repositories (id, brain_id, name, root_path)
                 VALUES (?1, ?2, ?3, ?4)",
                params![id, brain_id, repository_name, root_path],
            )
            .map_err(storage_err)?;
        self.repository_by_id(&id)
    }

    pub fn list_repositories(&self, brain_key: &str) -> Result<Vec<Repository>, BrainError> {
        let brain_id = self.resolve_brain_id(brain_key)?;
        let mut stmt = self
            .connection()
            .prepare(
                "SELECT id, brain_id, name, remote_url, root_path, default_branch,
                        created_at, updated_at
                 FROM repositories WHERE brain_id = ?1 ORDER BY name",
            )
            .map_err(storage_err)?;
        let mut rows = stmt.query(params![brain_id]).map_err(storage_err)?;
        let mut repositories = Vec::new();
        while let Some(row) = rows.next().map_err(storage_err)? {
            repositories.push(row_to_repository(row).map_err(storage_err)?);
        }
        Ok(repositories)
    }

    pub fn delete_repository(&self, brain_key: &str, id: &str) -> Result<(), BrainError> {
        let brain_id = self.resolve_brain_id(brain_key)?;
        let changed = self
            .connection()
            .execute(
                "DELETE FROM repositories WHERE id = ?1 AND brain_id = ?2",
                params![id, brain_id],
            )
            .map_err(storage_err)?;
        if changed == 0 {
            return Err(BrainError::NotFound(format!("repositorio '{id}'")));
        }
        Ok(())
    }

    pub fn file_hashes(&self, repository_id: &str) -> Result<HashMap<String, String>, BrainError> {
        let mut stmt = self
            .connection()
            .prepare("SELECT path, content_hash FROM code_files WHERE repository_id = ?1")
            .map_err(storage_err)?;
        let mut rows = stmt.query(params![repository_id]).map_err(storage_err)?;
        let mut hashes = HashMap::new();
        while let Some(row) = rows.next().map_err(storage_err)? {
            hashes.insert(
                row.get::<_, String>(0).map_err(storage_err)?,
                row.get::<_, String>(1).map_err(storage_err)?,
            );
        }
        Ok(hashes)
    }

    pub fn store_scan(
        &self,
        brain_key: &str,
        root: &Path,
        files: &[ScanFile],
        skipped_files: i64,
    ) -> Result<ScanReport, BrainError> {
        self.store_scan_with_context(
            brain_key,
            root,
            files,
            skipped_files,
            ScanContext::default(),
        )
    }

    pub fn store_scan_with_context(
        &self,
        brain_key: &str,
        root: &Path,
        files: &[ScanFile],
        skipped_files: i64,
        context: ScanContext<'_>,
    ) -> Result<ScanReport, BrainError> {
        let repository = self.ensure_repository(brain_key, root, None)?;
        let snapshot_id = new_id();
        let working_tree_hash = tree_hash(files);
        let tx = self
            .connection()
            .unchecked_transaction()
            .map_err(storage_err)?;
        tx.execute(
            "INSERT INTO scan_snapshots
             (id, repository_id, branch, commit_hash, working_tree_hash, status, stats)
             VALUES (?1, ?2, ?3, ?4, ?5, 'running', '{}')",
            params![
                snapshot_id,
                repository.id,
                context.branch.unwrap_or(&repository.default_branch),
                context.commit,
                working_tree_hash
            ],
        )
        .map_err(storage_err)?;

        let mut stats = ScanStats {
            skipped_files,
            ..ScanStats::default()
        };
        let mut seen = HashSet::new();
        let mut modules: HashMap<String, String> = HashMap::new();

        for file in files {
            seen.insert(file.path.clone());
            stats.files += 1;
            *stats.languages.entry(file.language.clone()).or_default() += 1;
            if file.unchanged {
                stats.unchanged_files += 1;
                continue;
            }
            let module_path = file
                .path
                .split_once('/')
                .map(|(head, _)| head.to_string())
                .unwrap_or_else(|| "__root__".to_string());
            let module_id = if let Some(id) = modules.get(&module_path) {
                id.clone()
            } else {
                let id = ensure_module(&tx, &repository.id, &module_path, &file.language)?;
                modules.insert(module_path, id.clone());
                id
            };
            let existing: Option<String> = tx
                .query_row(
                    "SELECT id FROM code_files WHERE repository_id = ?1 AND path = ?2",
                    params![repository.id, file.path],
                    |row| row.get(0),
                )
                .optional()
                .map_err(storage_err)?;
            let file_id = existing.clone().unwrap_or_else(new_id);
            if existing.is_some() {
                tx.execute(
                    "UPDATE code_files SET module_id = ?1, language = ?2, content_hash = ?3,
                     size_bytes = ?4, updated_at = strftime('%Y-%m-%dT%H:%M:%fZ','now')
                     WHERE id = ?5",
                    params![
                        module_id,
                        file.language,
                        file.content_hash,
                        file.size_bytes,
                        file_id
                    ],
                )
                .map_err(storage_err)?;
            } else {
                tx.execute(
                    "INSERT INTO code_files
                     (id, repository_id, module_id, path, language, content_hash, size_bytes)
                     VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)",
                    params![
                        file_id,
                        repository.id,
                        module_id,
                        file.path,
                        file.language,
                        file.content_hash,
                        file.size_bytes
                    ],
                )
                .map_err(storage_err)?;
            }
            tx.execute(
                "DELETE FROM code_chunks WHERE file_id = ?1",
                params![file_id],
            )
            .map_err(storage_err)?;
            tx.execute(
                "DELETE FROM code_symbols WHERE file_id = ?1",
                params![file_id],
            )
            .map_err(storage_err)?;

            for chunk in &file.chunks {
                tx.execute(
                    "INSERT INTO code_chunks
                     (id, file_id, start_line, end_line, kind, content, content_hash)
                     VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)",
                    params![
                        new_id(),
                        file_id,
                        chunk.start_line,
                        chunk.end_line,
                        chunk.kind,
                        chunk.content,
                        chunk.content_hash
                    ],
                )
                .map_err(storage_err)?;
                stats.chunks += 1;
            }

            let mut symbol_ids = Vec::with_capacity(file.symbols.len());
            for symbol in &file.symbols {
                let symbol_id = new_id();
                tx.execute(
                    "INSERT INTO code_symbols
                     (id, file_id, name, kind, start_line, end_line, signature, parent_id)
                     VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, NULL)",
                    params![
                        symbol_id,
                        file_id,
                        symbol.name,
                        symbol.kind,
                        symbol.start_line,
                        symbol.end_line,
                        symbol.signature
                    ],
                )
                .map_err(storage_err)?;
                symbol_ids.push(symbol_id);
                stats.symbols += 1;
            }
            for (index, symbol) in file.symbols.iter().enumerate() {
                if let Some(parent) = symbol.parent_index
                    && let Some(parent_id) = symbol_ids.get(parent)
                {
                    tx.execute(
                        "UPDATE code_symbols SET parent_id = ?1 WHERE id = ?2",
                        params![parent_id, symbol_ids[index]],
                    )
                    .map_err(storage_err)?;
                }
            }
        }

        let existing_paths: Vec<String> = {
            let mut stmt = tx
                .prepare("SELECT path FROM code_files WHERE repository_id = ?1")
                .map_err(storage_err)?;
            let mut rows = stmt.query(params![repository.id]).map_err(storage_err)?;
            let mut paths = Vec::new();
            while let Some(row) = rows.next().map_err(storage_err)? {
                paths.push(row.get::<_, String>(0).map_err(storage_err)?);
            }
            paths
        };
        for path in existing_paths {
            if !seen.contains(&path) {
                tx.execute(
                    "DELETE FROM code_files WHERE repository_id = ?1 AND path = ?2",
                    params![repository.id, path],
                )
                .map_err(storage_err)?;
            }
        }

        let stats_json = serde_json::to_string(&stats)
            .map_err(|error| BrainError::Storage(error.to_string()))?;
        tx.execute(
            "UPDATE scan_snapshots SET status = 'indexed', stats = ?1,
             finished_at = strftime('%Y-%m-%dT%H:%M:%fZ','now') WHERE id = ?2",
            params![stats_json, snapshot_id],
        )
        .map_err(storage_err)?;
        tx.commit().map_err(storage_err)?;
        Ok(ScanReport { snapshot_id, stats })
    }

    pub fn search_symbols(
        &self,
        brain_key: &str,
        query: &str,
        limit: usize,
    ) -> Result<Vec<SymbolHit>, BrainError> {
        let brain_id = self.resolve_brain_id(brain_key)?;
        let pattern = format!("%{}%", escape_like(query.trim()));
        let mut stmt = self
            .connection()
            .prepare(
                "SELECT s.id, s.name, s.kind, f.path, s.start_line, s.end_line, s.signature
                 FROM code_symbols s
                 JOIN code_files f ON f.id = s.file_id
                 JOIN repositories r ON r.id = f.repository_id
                 WHERE r.brain_id = ?1 AND s.name LIKE ?2 ESCAPE '\\'
                 ORDER BY s.name, f.path LIMIT ?3",
            )
            .map_err(storage_err)?;
        let mut rows = stmt
            .query(params![brain_id, pattern, limit as i64])
            .map_err(storage_err)?;
        let mut hits = Vec::new();
        while let Some(row) = rows.next().map_err(storage_err)? {
            hits.push(SymbolHit {
                id: row.get(0).map_err(storage_err)?,
                name: row.get(1).map_err(storage_err)?,
                kind: row.get(2).map_err(storage_err)?,
                path: row.get(3).map_err(storage_err)?,
                start_line: row.get(4).map_err(storage_err)?,
                end_line: row.get(5).map_err(storage_err)?,
                signature: row.get(6).map_err(storage_err)?,
            });
        }
        Ok(hits)
    }

    pub fn list_code_files(
        &self,
        brain_key: &str,
        limit: usize,
    ) -> Result<Vec<CodeFileInfo>, BrainError> {
        let brain_id = self.resolve_brain_id(brain_key)?;
        let mut stmt = self
            .connection()
            .prepare(
                "SELECT f.id, f.repository_id, f.path, f.language, f.size_bytes,
                        f.content_hash, f.updated_at
                 FROM code_files f
                 JOIN repositories r ON r.id = f.repository_id
                 WHERE r.brain_id = ?1 ORDER BY f.path LIMIT ?2",
            )
            .map_err(storage_err)?;
        let mut rows = stmt
            .query(params![brain_id, limit as i64])
            .map_err(storage_err)?;
        let mut files = Vec::new();
        while let Some(row) = rows.next().map_err(storage_err)? {
            files.push(CodeFileInfo {
                id: row.get(0).map_err(storage_err)?,
                repository_id: row.get(1).map_err(storage_err)?,
                path: row.get(2).map_err(storage_err)?,
                language: row.get(3).map_err(storage_err)?,
                size_bytes: row.get(4).map_err(storage_err)?,
                content_hash: row.get(5).map_err(storage_err)?,
                updated_at: row.get(6).map_err(storage_err)?,
            });
        }
        Ok(files)
    }

    fn find_repository_by_path(
        &self,
        brain_id: &str,
        root_path: &str,
    ) -> Result<Option<Repository>, BrainError> {
        self.connection()
            .query_row(
                "SELECT id, brain_id, name, remote_url, root_path, default_branch,
                        created_at, updated_at
                 FROM repositories WHERE brain_id = ?1 AND root_path = ?2",
                params![brain_id, root_path],
                row_to_repository,
            )
            .optional()
            .map_err(storage_err)
    }

    fn repository_by_id(&self, id: &str) -> Result<Repository, BrainError> {
        self.connection()
            .query_row(
                "SELECT id, brain_id, name, remote_url, root_path, default_branch,
                        created_at, updated_at
                 FROM repositories WHERE id = ?1",
                params![id],
                row_to_repository,
            )
            .optional()
            .map_err(storage_err)?
            .ok_or_else(|| BrainError::NotFound(format!("repositorio '{id}'")))
    }
}

fn ensure_module(
    tx: &rusqlite::Transaction<'_>,
    repository_id: &str,
    path: &str,
    language: &str,
) -> Result<String, BrainError> {
    if let Some(id) = tx
        .query_row(
            "SELECT id FROM code_modules WHERE repository_id = ?1 AND path = ?2",
            params![repository_id, path],
            |row| row.get(0),
        )
        .optional()
        .map_err(storage_err)?
    {
        return Ok(id);
    }
    let id = new_id();
    tx.execute(
        "INSERT INTO code_modules (id, repository_id, path, name, language)
         VALUES (?1, ?2, ?3, ?4, ?5)",
        params![id, repository_id, path, path, language],
    )
    .map_err(storage_err)?;
    Ok(id)
}

fn tree_hash(files: &[ScanFile]) -> String {
    let mut entries: Vec<String> = files
        .iter()
        .map(|file| format!("{}:{}", file.path, file.content_hash))
        .collect();
    entries.sort();
    let mut hasher = Sha256::new();
    for entry in entries {
        hasher.update(entry.as_bytes());
        hasher.update(b"\n");
    }
    hasher
        .finalize()
        .iter()
        .map(|byte| format!("{byte:02x}"))
        .collect()
}

fn escape_like(value: &str) -> String {
    value
        .replace('\\', "\\\\")
        .replace('%', "\\%")
        .replace('_', "\\_")
}

fn row_to_repository(row: &rusqlite::Row<'_>) -> rusqlite::Result<Repository> {
    Ok(Repository {
        id: row.get(0)?,
        brain_id: row.get(1)?,
        name: row.get(2)?,
        remote_url: row.get(3)?,
        root_path: row.get(4)?,
        default_branch: row.get(5)?,
        created_at: row.get(6)?,
        updated_at: row.get(7)?,
    })
}
