use std::fs;

use brain_storage::{BrainStore, export_legacy};
use rusqlite::Connection;
use tempfile::tempdir;

const SCHEMA_1: &str = include_str!("../../../migrations/0001_initial.sql");
const SCHEMA_2: &str = include_str!("../../../migrations/0002_knowledge_memory.sql");
const SCHEMA_3: &str = include_str!("../../../migrations/0003_cards_and_reviews.sql");

fn fixture_db(path: &std::path::Path) {
    let conn = Connection::open(path).unwrap();
    conn.execute_batch(SCHEMA_1).unwrap();
    conn.execute_batch(SCHEMA_2).unwrap();
    conn.execute_batch(SCHEMA_3).unwrap();
    conn.execute_batch(
        "
        INSERT INTO brains (id, slug, name, kind, description, status, created_at, updated_at)
        VALUES ('b1', 'homelab-27', 'Homelab 27', 'infrastructure', 'infra', 'active',
                '2026-01-01T00:00:00Z', '2026-01-02T00:00:00Z');
        INSERT INTO knowledge_items
            (id, brain_id, type, slug, title, summary, content, status, priority, scope, author, source, created_at, updated_at)
        VALUES
            ('i1', 'b1', 'memory', 'fts5', 'FTS5', 'resumen fts5', 'FTS5 permite BM25', 'active', 'normal', 'brain', 'destroyer', 'agent', '2026-01-01T01:00:00Z', '2026-01-01T02:00:00Z'),
            ('i2', 'b1', 'decision', 'markdown', 'Markdown primero', 'elegir markdown', 'cuerpo decisión', 'accepted', 'high', 'project', NULL, 'manual', '2026-01-01T03:00:00Z', '2026-01-01T04:00:00Z'),
            ('i3', 'b1', 'card', 'ficha', 'Ficha', 'resumen ficha', 'contenido ficha', 'verified', 'normal', 'brain', NULL, 'manual', '2026-01-01T05:00:00Z', '2026-01-01T06:00:00Z'),
            ('i4', 'b1', 'correction', 'error', 'Error corregido', 'resumen error', 'solución aplicada', 'active', 'normal', 'brain', NULL, 'manual', '2026-01-01T07:00:00Z', '2026-01-01T08:00:00Z'),
            ('i5', 'b1', 'discovery', 'hallazgo', 'Hallazgo', 'resumen hallazgo', 'evidencia observada', 'proposed', 'low', 'brain', NULL, 'manual', '2026-01-01T09:00:00Z', '2026-01-01T10:00:00Z'),
            ('i6', 'b1', 'memory', 'borrada', 'Borrada', '', 'no exportar', 'active', 'normal', 'brain', NULL, 'manual', '2026-01-01T11:00:00Z', '2026-01-01T11:00:00Z');
        UPDATE knowledge_items SET deleted_at = '2026-01-02T00:00:00Z' WHERE id = 'i6';
        UPDATE knowledge_items SET card_type = 'howto' WHERE id = 'i3';
        INSERT INTO tags (id, brain_id, name) VALUES ('t1', 'b1', 'sqlite'), ('t2', 'b1', 'local');
        INSERT INTO item_tags (item_id, tag_id) VALUES ('i1', 't1'), ('i1', 't2');
        INSERT INTO knowledge_relations (id, brain_id, source_id, target_id, relation_type)
            VALUES ('r1', 'b1', 'i2', 'i1', 'derived_from');
        INSERT INTO decision_details (item_id, rationale, alternatives, consequences)
            VALUES ('i2', 'elegir markdown', '[\"sqlite\",\"markdown\"]', 'git gratis');
        INSERT INTO correction_details (item_id, context, solution, prevents)
            VALUES ('i4', 'fallo de prueba', 'solución aplicada', 'regresión');
        INSERT INTO discovery_details (item_id, evidence, confidence)
            VALUES ('i5', 'evidencia observada', 0.9);
        INSERT INTO sessions (id, brain_id, goal, agent, status, summary, started_at, closed_at)
            VALUES ('s1', 'b1', 'migrar stack', 'claude', 'closed', 'migrado', '2026-01-03T00:00:00Z', '2026-01-03T01:00:00Z');
        INSERT INTO session_summaries (id, session_id, goal, done, discovered, decided, pending, notes)
            VALUES ('ss1', 's1', 'migrar stack', '[\"exportación\"]', '[]', '[\"markdown\"]', '[\"release\"]', 'notas');
        ",
    )
    .unwrap();
}

#[test]
fn exporta_sqlite_legado_a_markdown() {
    let dir = tempdir().unwrap();
    let db_path = dir.path().join("brain.db");
    fixture_db(&db_path);
    let out = dir.path().join("brains");
    let report = export_legacy(&db_path, &out, None, false).unwrap();
    assert_eq!(report.brains, 1);
    assert_eq!(report.pages, 5);
    assert_eq!(report.sessions, 1);
    assert_eq!(report.relations, 1);
    assert_eq!(report.skipped_deleted, 1);

    let store = BrainStore::new(out.clone());
    let repo = store.open("homelab-27").unwrap();
    assert_eq!(repo.meta.name, "Homelab 27");
    assert_eq!(repo.meta.created, "2026-01-01T00:00:00Z");

    let fts5 = repo.get_page("fts5").unwrap();
    assert_eq!(fts5.kind, "memory");
    assert_eq!(fts5.summary, "resumen fts5");
    assert_eq!(fts5.body, "FTS5 permite BM25");
    assert_eq!(fts5.tags, vec!["local", "sqlite"]);
    assert_eq!(fts5.created, "2026-01-01T01:00:00Z");

    let decision = repo.get_page("markdown").unwrap();
    assert_eq!(decision.kind, "decision");
    assert_eq!(decision.status, "active");
    assert_eq!(decision.related.len(), 1);
    assert_eq!(decision.related[0].kind, "derived_from");
    assert_eq!(decision.related[0].target, "fts5");
    assert!(decision.extra.contains_key("rationale"));
    assert!(decision.extra.contains_key("alternatives"));
    assert_eq!(
        decision
            .extra
            .get("legacy_status")
            .and_then(|value| value.as_str()),
        Some("accepted")
    );

    let card = repo.get_page("ficha").unwrap();
    assert_eq!(card.kind, "wiki");
    assert_eq!(
        card.extra
            .get("legacy_type")
            .and_then(|value| value.as_str()),
        Some("card")
    );
    assert_eq!(
        card.extra.get("card_type").and_then(|value| value.as_str()),
        Some("howto")
    );

    let correction = repo.get_page("error").unwrap();
    assert!(correction.extra.contains_key("prevents"));
    let discovery = repo.get_page("hallazgo").unwrap();
    assert!(discovery.extra.contains_key("confidence"));
    assert!(repo.get_page("borrada").is_err());

    let sessions = repo
        .list_pages(&brain_storage::PageFilter {
            kind: Some("session".into()),
            ..Default::default()
        })
        .unwrap();
    assert_eq!(sessions.len(), 1);
    assert_eq!(sessions[0].status, "archived");

    // La fuente de verdad se puede buscar y el índice derivado se reconstruye.
    let hits = repo
        .search(
            "BM25",
            &brain_storage::SearchOptions {
                limit: 10,
                ..Default::default()
            },
        )
        .unwrap();
    assert_eq!(hits.len(), 1);
    let log = fs::read_to_string(repo.log_path()).unwrap();
    assert!(log.contains("migrate"));
    assert!(log.contains("session"));

    let findings = repo.doctor().unwrap();
    assert!(
        findings.iter().all(|finding| finding.severity != "error"),
        "{findings:?}"
    );
}
