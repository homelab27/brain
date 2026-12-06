mod commits;
mod edges;
mod query;

use std::collections::HashMap;

use brain_core::{BrainError, CodeGraphStats, new_id};
use rusqlite::{Transaction, params};

use crate::{Storage, storage_err};

pub(crate) struct FileRow {
    pub id: String,
    pub path: String,
    pub language: Option<String>,
    pub module_id: Option<String>,
}

pub(crate) struct SymbolRow {
    pub id: String,
    pub file_id: String,
    pub name: String,
    pub kind: String,
    pub signature: Option<String>,
}

pub(crate) struct ChunkRow {
    pub file_id: String,
    pub content: String,
}

impl Storage {
    pub fn build_code_graph(&self, brain_key: &str) -> Result<CodeGraphStats, BrainError> {
        let brain_id = self.resolve_brain_id(brain_key)?;
        let repositories: Vec<(String, String)> = query_pairs(
            self,
            "SELECT id, name FROM repositories WHERE brain_id = ?1",
            &brain_id,
        )?;
        let modules: Vec<(String, String)> = query_pairs(
            self,
            "SELECT m.id, m.repository_id FROM code_modules m
             JOIN repositories r ON r.id = m.repository_id WHERE r.brain_id = ?1",
            &brain_id,
        )?;
        let files = self.files_for_brain(&brain_id)?;
        let symbols = self.symbols_for_brain(&brain_id)?;
        let chunks = self.chunks_for_brain(&brain_id)?;

        let tx = self
            .connection()
            .unchecked_transaction()
            .map_err(storage_err)?;
        tx.execute(
            "DELETE FROM graph_edges WHERE brain_id = ?1 AND graph = 'code'",
            params![brain_id],
        )
        .map_err(storage_err)?;
        tx.execute(
            "DELETE FROM graph_nodes WHERE brain_id = ?1 AND graph = 'code'",
            params![brain_id],
        )
        .map_err(storage_err)?;

        let mut nodes: HashMap<String, String> = HashMap::new();
        for (id, name) in &repositories {
            insert_node(&tx, &brain_id, "repository", id, name, &mut nodes)?;
        }
        for (id, path) in &modules {
            insert_node(&tx, &brain_id, "module", id, path, &mut nodes)?;
        }
        for file in &files {
            insert_node(&tx, &brain_id, "file", &file.id, &file.path, &mut nodes)?;
        }
        for symbol in &symbols {
            insert_node(
                &tx,
                &brain_id,
                &symbol.kind,
                &symbol.id,
                &symbol.name,
                &mut nodes,
            )?;
        }

        for (module_id, repository_id) in &modules {
            insert_edge(
                &tx,
                &brain_id,
                &nodes,
                repository_id,
                module_id,
                "CONTAINS",
                1.0,
            )?;
        }
        for file in &files {
            if let Some(module_id) = &file.module_id {
                insert_edge(&tx, &brain_id, &nodes, module_id, &file.id, "CONTAINS", 1.0)?;
            }
        }
        for symbol in &symbols {
            insert_edge(
                &tx,
                &brain_id,
                &nodes,
                &symbol.file_id,
                &symbol.id,
                "DECLARES",
                1.0,
            )?;
        }

        edges::add_imports(&tx, &brain_id, &files, &symbols, &nodes)?;
        edges::add_calls(&tx, &brain_id, &files, &symbols, &chunks, &nodes)?;
        edges::add_implements(&tx, &brain_id, &symbols, &nodes)?;
        edges::add_tests(&tx, &brain_id, &files, &nodes)?;

        tx.commit().map_err(storage_err)?;
        self.code_graph_stats(brain_key)
    }

    pub(crate) fn files_for_brain(&self, brain_id: &str) -> Result<Vec<FileRow>, BrainError> {
        let mut stmt = self
            .connection()
            .prepare(
                "SELECT f.id, f.path, f.language, f.module_id FROM code_files f
                 JOIN repositories r ON r.id = f.repository_id WHERE r.brain_id = ?1",
            )
            .map_err(storage_err)?;
        let mut rows = stmt.query(params![brain_id]).map_err(storage_err)?;
        let mut files = Vec::new();
        while let Some(row) = rows.next().map_err(storage_err)? {
            files.push(FileRow {
                id: row.get(0).map_err(storage_err)?,
                path: row.get(1).map_err(storage_err)?,
                language: row.get(2).map_err(storage_err)?,
                module_id: row.get(3).map_err(storage_err)?,
            });
        }
        Ok(files)
    }

    pub(crate) fn symbols_for_brain(&self, brain_id: &str) -> Result<Vec<SymbolRow>, BrainError> {
        let mut stmt = self
            .connection()
            .prepare(
                "SELECT s.id, s.file_id, s.name, s.kind, s.signature FROM code_symbols s
                 JOIN code_files f ON f.id = s.file_id
                 JOIN repositories r ON r.id = f.repository_id WHERE r.brain_id = ?1",
            )
            .map_err(storage_err)?;
        let mut rows = stmt.query(params![brain_id]).map_err(storage_err)?;
        let mut symbols = Vec::new();
        while let Some(row) = rows.next().map_err(storage_err)? {
            symbols.push(SymbolRow {
                id: row.get(0).map_err(storage_err)?,
                file_id: row.get(1).map_err(storage_err)?,
                name: row.get(2).map_err(storage_err)?,
                kind: row.get(3).map_err(storage_err)?,
                signature: row.get(4).map_err(storage_err)?,
            });
        }
        Ok(symbols)
    }

    pub(crate) fn chunks_for_brain(&self, brain_id: &str) -> Result<Vec<ChunkRow>, BrainError> {
        let mut stmt = self
            .connection()
            .prepare(
                "SELECT c.file_id, c.content FROM code_chunks c
                 JOIN code_files f ON f.id = c.file_id
                 JOIN repositories r ON r.id = f.repository_id WHERE r.brain_id = ?1",
            )
            .map_err(storage_err)?;
        let mut rows = stmt.query(params![brain_id]).map_err(storage_err)?;
        let mut chunks = Vec::new();
        while let Some(row) = rows.next().map_err(storage_err)? {
            chunks.push(ChunkRow {
                file_id: row.get(0).map_err(storage_err)?,
                content: row.get(1).map_err(storage_err)?,
            });
        }
        Ok(chunks)
    }
}

pub(crate) fn insert_node(
    tx: &Transaction<'_>,
    brain_id: &str,
    kind: &str,
    ref_id: &str,
    label: &str,
    nodes: &mut HashMap<String, String>,
) -> Result<(), BrainError> {
    if nodes.contains_key(ref_id) {
        return Ok(());
    }
    let id = new_id();
    tx.execute(
        "INSERT INTO graph_nodes (id, brain_id, graph, kind, ref_id, label)
         VALUES (?1, ?2, 'code', ?3, ?4, ?5)",
        params![id, brain_id, kind, ref_id, label],
    )
    .map_err(storage_err)?;
    nodes.insert(ref_id.to_string(), id);
    Ok(())
}

pub(crate) fn insert_edge(
    tx: &Transaction<'_>,
    brain_id: &str,
    nodes: &HashMap<String, String>,
    source_ref: &str,
    target_ref: &str,
    relation: &str,
    confidence: f64,
) -> Result<(), BrainError> {
    let (Some(source), Some(target)) = (nodes.get(source_ref), nodes.get(target_ref)) else {
        return Ok(());
    };
    tx.execute(
        "INSERT OR IGNORE INTO graph_edges
         (id, brain_id, graph, source_node_id, target_node_id, relation, confidence,
          origin, metadata)
         VALUES (?1, ?2, 'code', ?3, ?4, ?5, ?6, 'scan', '{}')",
        params![new_id(), brain_id, source, target, relation, confidence],
    )
    .map_err(storage_err)?;
    Ok(())
}

fn query_pairs(
    storage: &Storage,
    sql: &str,
    brain_id: &str,
) -> Result<Vec<(String, String)>, BrainError> {
    let mut stmt = storage.connection().prepare(sql).map_err(storage_err)?;
    let mut rows = stmt.query(params![brain_id]).map_err(storage_err)?;
    let mut values = Vec::new();
    while let Some(row) = rows.next().map_err(storage_err)? {
        values.push((
            row.get(0).map_err(storage_err)?,
            row.get(1).map_err(storage_err)?,
        ));
    }
    Ok(values)
}
