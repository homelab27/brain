use std::collections::HashMap;

use brain_core::BrainError;
use rusqlite::params;
use serde_json::json;

use super::DraftFinding;
use crate::{Storage, storage_err};

pub(crate) fn collect(storage: &Storage, brain_id: &str) -> Result<Vec<DraftFinding>, BrainError> {
    let mut findings = Vec::new();
    integrity(storage, brain_id, &mut findings)?;
    duplicates(storage, brain_id, &mut findings)?;
    missing_sources(storage, brain_id, &mut findings)?;
    unverified_critical(storage, brain_id, &mut findings)?;
    empty_tags(storage, brain_id, &mut findings)?;
    stale_knowledge(storage, brain_id, &mut findings)?;
    missing_symbols(storage, brain_id, &mut findings)?;
    circular_relations(storage, brain_id, &mut findings)?;
    orphan_graph_nodes(storage, brain_id, &mut findings)?;
    stuck_jobs(storage, brain_id, &mut findings)?;
    Ok(findings)
}

fn integrity(
    storage: &Storage,
    _brain_id: &str,
    findings: &mut Vec<DraftFinding>,
) -> Result<(), BrainError> {
    match storage
        .connection()
        .query_row("PRAGMA integrity_check", [], |row| row.get::<_, String>(0))
    {
        Ok(result) if result == "ok" => {}
        Ok(result) => findings.push(DraftFinding::new(
            "DB_INTEGRITY",
            "critical",
            format!("integrity_check devolvió: {result}"),
            json!({"result": result}),
        )),
        Err(error) => findings.push(DraftFinding::new(
            "DB_INTEGRITY",
            "critical",
            format!("no se pudo ejecutar integrity_check: {error}"),
            json!({}),
        )),
    }

    let mut stmt = storage
        .connection()
        .prepare("PRAGMA foreign_key_check")
        .map_err(storage_err)?;
    let mut rows = stmt.query([]).map_err(storage_err)?;
    let mut violations = Vec::new();
    while let Some(row) = rows.next().map_err(storage_err)? {
        violations.push(json!({
            "table": row.get::<_, String>(0).unwrap_or_default(),
            "rowid": row.get::<_, i64>(1).unwrap_or_default(),
            "parent": row.get::<_, String>(2).unwrap_or_default(),
        }));
        if violations.len() >= 20 {
            break;
        }
    }
    if !violations.is_empty() {
        findings.push(DraftFinding::new(
            "FK_VIOLATION",
            "critical",
            format!("{} violaciones de clave foránea", violations.len()),
            json!({"violations": violations}),
        ));
    }

    if storage
        .connection()
        .execute(
            "INSERT INTO knowledge_fts(knowledge_fts) VALUES('integrity-check')",
            [],
        )
        .is_err()
    {
        findings.push(DraftFinding::new(
            "FTS_INTEGRITY",
            "critical",
            "el índice FTS5 de conocimiento está inconsistente".into(),
            json!({"repair": "rebuild_fts"}),
        ));
    }
    Ok(())
}

fn duplicates(
    storage: &Storage,
    brain_id: &str,
    findings: &mut Vec<DraftFinding>,
) -> Result<(), BrainError> {
    let mut stmt = storage
        .connection()
        .prepare(
            "SELECT type, content_hash, group_concat(id, '|'), group_concat(slug, '|'),
                    COUNT(*)
             FROM knowledge_items
             WHERE brain_id = ?1 AND deleted_at IS NULL AND content_hash <> ''
             GROUP BY type, content_hash HAVING COUNT(*) > 1 LIMIT 20",
        )
        .map_err(storage_err)?;
    let mut rows = stmt.query(params![brain_id]).map_err(storage_err)?;
    while let Some(row) = rows.next().map_err(storage_err)? {
        let kind: String = row.get(0).map_err(storage_err)?;
        let hash: String = row.get(1).map_err(storage_err)?;
        let ids: String = row.get(2).map_err(storage_err)?;
        let slugs: String = row.get(3).map_err(storage_err)?;
        let count: i64 = row.get(4).map_err(storage_err)?;
        let id_list: Vec<&str> = ids.split('|').collect();
        let mut finding = DraftFinding::new(
            "DUPLICATE_KNOWLEDGE",
            "warning",
            format!("{count} items duplicados de tipo {kind}"),
            json!({
                "ids": id_list,
                "slugs": slugs.split('|').collect::<Vec<_>>(),
                "content_hash": hash
            }),
        );
        finding.item_id = id_list.first().map(|id| id.to_string());
        finding.proposal = json!({"action": "curator_merge", "primary": id_list.first()});
        findings.push(finding);
    }
    Ok(())
}

fn missing_sources(
    storage: &Storage,
    brain_id: &str,
    findings: &mut Vec<DraftFinding>,
) -> Result<(), BrainError> {
    let mut stmt = storage
        .connection()
        .prepare(
            "SELECT k.id, k.slug, k.type FROM knowledge_items k
             WHERE k.brain_id = ?1 AND k.deleted_at IS NULL
               AND k.status IN ('verified','accepted')
               AND k.type IN ('card','decision','rule','specification')
               AND NOT EXISTS (SELECT 1 FROM knowledge_sources s WHERE s.item_id = k.id)
             LIMIT 50",
        )
        .map_err(storage_err)?;
    let mut rows = stmt.query(params![brain_id]).map_err(storage_err)?;
    while let Some(row) = rows.next().map_err(storage_err)? {
        let id: String = row.get(0).map_err(storage_err)?;
        let slug: String = row.get(1).map_err(storage_err)?;
        let kind: String = row.get(2).map_err(storage_err)?;
        let mut finding = DraftFinding::new(
            "MISSING_SOURCE",
            "warning",
            format!("{kind} '{slug}' no tiene fuentes de evidencia"),
            json!({"slug": slug, "type": kind}),
        );
        finding.item_id = Some(id);
        findings.push(finding);
    }
    Ok(())
}

fn unverified_critical(
    storage: &Storage,
    brain_id: &str,
    findings: &mut Vec<DraftFinding>,
) -> Result<(), BrainError> {
    let mut stmt = storage
        .connection()
        .prepare(
            "SELECT id, slug, type, status FROM knowledge_items
             WHERE brain_id = ?1 AND deleted_at IS NULL AND priority = 'critical'
               AND status NOT IN ('verified','accepted','archived')
             LIMIT 50",
        )
        .map_err(storage_err)?;
    let mut rows = stmt.query(params![brain_id]).map_err(storage_err)?;
    while let Some(row) = rows.next().map_err(storage_err)? {
        let id: String = row.get(0).map_err(storage_err)?;
        let slug: String = row.get(1).map_err(storage_err)?;
        let kind: String = row.get(2).map_err(storage_err)?;
        let status: String = row.get(3).map_err(storage_err)?;
        let mut finding = DraftFinding::new(
            "UNVERIFIED_CRITICAL",
            "critical",
            format!("{kind} crítico '{slug}' sigue en estado {status}"),
            json!({"slug": slug, "type": kind, "status": status}),
        );
        finding.item_id = Some(id);
        findings.push(finding);
    }
    Ok(())
}

fn empty_tags(
    storage: &Storage,
    brain_id: &str,
    findings: &mut Vec<DraftFinding>,
) -> Result<(), BrainError> {
    let mut stmt = storage
        .connection()
        .prepare(
            "SELECT t.id, t.name FROM tags t
             WHERE t.brain_id = ?1
               AND NOT EXISTS (SELECT 1 FROM item_tags it WHERE it.tag_id = t.id)
             LIMIT 50",
        )
        .map_err(storage_err)?;
    let mut rows = stmt.query(params![brain_id]).map_err(storage_err)?;
    while let Some(row) = rows.next().map_err(storage_err)? {
        let id: String = row.get(0).map_err(storage_err)?;
        let name: String = row.get(1).map_err(storage_err)?;
        findings.push(DraftFinding::new(
            "EMPTY_TAG",
            "info",
            format!("la etiqueta '{name}' no está asociada a ningún item"),
            json!({"tag_id": id, "tag": name}),
        ));
    }
    Ok(())
}

fn stale_knowledge(
    storage: &Storage,
    brain_id: &str,
    findings: &mut Vec<DraftFinding>,
) -> Result<(), BrainError> {
    let mut stmt = storage
        .connection()
        .prepare(
            "SELECT id, slug, status FROM knowledge_items
             WHERE brain_id = ?1 AND deleted_at IS NULL
               AND status IN ('active','verified')
               AND julianday('now') - julianday(updated_at) > 180
             LIMIT 30",
        )
        .map_err(storage_err)?;
    let mut rows = stmt.query(params![brain_id]).map_err(storage_err)?;
    while let Some(row) = rows.next().map_err(storage_err)? {
        let id: String = row.get(0).map_err(storage_err)?;
        let slug: String = row.get(1).map_err(storage_err)?;
        let status: String = row.get(2).map_err(storage_err)?;
        let mut finding = DraftFinding::new(
            "STALE_KNOWLEDGE",
            "info",
            format!("'{slug}' no se actualiza desde hace más de 180 días"),
            json!({"slug": slug, "status": status}),
        );
        finding.item_id = Some(id);
        findings.push(finding);
    }
    Ok(())
}

fn missing_symbols(
    storage: &Storage,
    brain_id: &str,
    findings: &mut Vec<DraftFinding>,
) -> Result<(), BrainError> {
    let mut stmt = storage
        .connection()
        .prepare(
            "SELECT k.id, ks.symbol, k.slug, ks.id FROM knowledge_sources ks
             JOIN knowledge_items k ON k.id = ks.item_id
             WHERE k.brain_id = ?1 AND ks.kind = 'symbol'
               AND ks.symbol IS NOT NULL AND ks.symbol <> ''
               AND NOT EXISTS (
                 SELECT 1 FROM code_symbols cs
                 JOIN code_files f ON f.id = cs.file_id
                 JOIN repositories r ON r.id = f.repository_id
                 WHERE r.brain_id = ?1 AND cs.name = ks.symbol)
             LIMIT 30",
        )
        .map_err(storage_err)?;
    let mut rows = stmt.query(params![brain_id]).map_err(storage_err)?;
    while let Some(row) = rows.next().map_err(storage_err)? {
        let item_id: String = row.get(0).map_err(storage_err)?;
        let symbol: String = row.get(1).map_err(storage_err)?;
        let slug: String = row.get(2).map_err(storage_err)?;
        let source_id: String = row.get(3).map_err(storage_err)?;
        let mut finding = DraftFinding::new(
            "MISSING_SYMBOL",
            "warning",
            format!("el símbolo '{symbol}' referenciado por '{slug}' no existe en el índice"),
            json!({"slug": slug, "symbol": symbol, "source_id": source_id}),
        );
        finding.item_id = Some(item_id);
        findings.push(finding);
    }
    Ok(())
}

fn circular_relations(
    storage: &Storage,
    brain_id: &str,
    findings: &mut Vec<DraftFinding>,
) -> Result<(), BrainError> {
    let mut stmt = storage
        .connection()
        .prepare("SELECT source_id, target_id FROM knowledge_relations WHERE brain_id = ?1")
        .map_err(storage_err)?;
    let mut rows = stmt.query(params![brain_id]).map_err(storage_err)?;
    let mut adjacency: HashMap<String, Vec<String>> = HashMap::new();
    while let Some(row) = rows.next().map_err(storage_err)? {
        let source: String = row.get(0).map_err(storage_err)?;
        let target: String = row.get(1).map_err(storage_err)?;
        adjacency.entry(source).or_default().push(target);
    }
    let mut color: HashMap<String, u8> = HashMap::new();
    let mut stack = Vec::new();
    let mut cycles = Vec::new();
    let nodes: Vec<String> = adjacency.keys().cloned().collect();
    for node in nodes {
        if color.get(&node).copied().unwrap_or(0) == 0 {
            dfs(&node, &adjacency, &mut color, &mut stack, &mut cycles);
            if cycles.len() >= 10 {
                break;
            }
        }
    }
    for cycle in cycles {
        findings.push(DraftFinding::new(
            "CIRCULAR_REFERENCE",
            "warning",
            format!("ciclo de relaciones de longitud {}", cycle.len()),
            json!({"cycle": cycle}),
        ));
    }
    Ok(())
}

fn dfs(
    node: &str,
    adjacency: &HashMap<String, Vec<String>>,
    color: &mut HashMap<String, u8>,
    stack: &mut Vec<String>,
    cycles: &mut Vec<Vec<String>>,
) {
    color.insert(node.to_string(), 1);
    stack.push(node.to_string());
    if let Some(neighbors) = adjacency.get(node) {
        for next in neighbors {
            match color.get(next).copied().unwrap_or(0) {
                0 => dfs(next, adjacency, color, stack, cycles),
                1 => {
                    if cycles.len() < 10
                        && let Some(position) = stack.iter().position(|item| item == next)
                    {
                        let mut cycle = stack[position..].to_vec();
                        cycle.push(next.clone());
                        cycles.push(cycle);
                    }
                }
                _ => {}
            }
        }
    }
    stack.pop();
    color.insert(node.to_string(), 2);
}

fn orphan_graph_nodes(
    storage: &Storage,
    brain_id: &str,
    findings: &mut Vec<DraftFinding>,
) -> Result<(), BrainError> {
    let mut stmt = storage
        .connection()
        .prepare(
            "SELECT id, ref_id FROM graph_nodes
             WHERE brain_id = ?1 AND graph = 'knowledge'
               AND NOT EXISTS (SELECT 1 FROM knowledge_items k WHERE k.id = ref_id)
             LIMIT 30",
        )
        .map_err(storage_err)?;
    let mut rows = stmt.query(params![brain_id]).map_err(storage_err)?;
    while let Some(row) = rows.next().map_err(storage_err)? {
        let id: String = row.get(0).map_err(storage_err)?;
        let ref_id: String = row.get(1).map_err(storage_err)?;
        findings.push(DraftFinding::new(
            "ORPHAN_NODE",
            "info",
            format!("nodo de grafo sin item: {ref_id}"),
            json!({"node_id": id, "ref_id": ref_id}),
        ));
    }
    Ok(())
}

fn stuck_jobs(
    storage: &Storage,
    brain_id: &str,
    findings: &mut Vec<DraftFinding>,
) -> Result<(), BrainError> {
    let mut stmt = storage
        .connection()
        .prepare(
            "SELECT id, kind, started_at FROM jobs
             WHERE brain_id = ?1 AND status = 'running'
               AND started_at < datetime('now', '-1 hour')
             LIMIT 20",
        )
        .map_err(storage_err)?;
    let mut rows = stmt.query(params![brain_id]).map_err(storage_err)?;
    while let Some(row) = rows.next().map_err(storage_err)? {
        let id: String = row.get(0).map_err(storage_err)?;
        let kind: String = row.get(1).map_err(storage_err)?;
        let started_at: String = row.get(2).map_err(storage_err)?;
        findings.push(DraftFinding::new(
            "STUCK_JOB",
            "warning",
            format!("trabajo {kind} en ejecución desde {started_at}"),
            json!({"job_id": id, "kind": kind, "started_at": started_at}),
        ));
    }
    Ok(())
}
