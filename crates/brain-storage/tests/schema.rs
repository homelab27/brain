use brain_storage::Storage;

fn count(conn: &rusqlite::Connection, sql: &str) -> i64 {
    conn.query_row(sql, [], |row| row.get(0)).unwrap()
}

#[test]
fn schema_applies_and_fts5_works() {
    let storage = Storage::open_in_memory().unwrap();
    assert_eq!(storage.schema_version().unwrap(), 4);
    let conn = storage.connection();
    conn.execute(
        "INSERT INTO brains (id, slug, name) VALUES ('b1','main','Main')",
        [],
    )
    .unwrap();
    conn.execute(
        "INSERT INTO knowledge_items (id, brain_id, type, slug, title, summary, content, status)
         VALUES ('i1','b1','wiki','intro','Introducción a Rust','Lenguaje de sistemas','Rust ofrece seguridad de memoria y rendimiento','active')",
        [],
    ).unwrap();

    let hits = count(
        conn,
        "SELECT COUNT(*) FROM knowledge_fts WHERE knowledge_fts MATCH 'rust'",
    );
    assert_eq!(hits, 1);
    let (id, rank): (String, f64) = conn
        .query_row(
            "SELECT k.id, bm25(knowledge_fts) FROM knowledge_fts
             JOIN knowledge_items k ON k.rowid = knowledge_fts.rowid
             WHERE knowledge_fts MATCH 'rust' ORDER BY bm25(knowledge_fts) LIMIT 1",
            [],
            |row| Ok((row.get(0)?, row.get(1)?)),
        )
        .unwrap();
    assert_eq!(id, "i1");
    assert!(rank < 0.0, "bm25 must rank better as more negative: {rank}");

    conn.execute(
        "UPDATE knowledge_items SET content = 'Python es un lenguaje' WHERE id = 'i1'",
        [],
    )
    .unwrap();
    assert_eq!(
        count(
            conn,
            "SELECT COUNT(*) FROM knowledge_fts WHERE knowledge_fts MATCH 'rendimiento'"
        ),
        0
    );
    assert_eq!(
        count(
            conn,
            "SELECT COUNT(*) FROM knowledge_fts WHERE knowledge_fts MATCH 'python'"
        ),
        1
    );
}

#[test]
fn foreign_keys_are_enforced() {
    let storage = Storage::open_in_memory().unwrap();
    let conn = storage.connection();
    let result = conn.execute(
        "INSERT INTO knowledge_items (id, brain_id, type, slug, title) VALUES ('x','missing','wiki','x','X')",
        [],
    );
    assert!(result.is_err());
}

#[test]
fn seed_fixture_loads_and_cascades() {
    let storage = Storage::open_in_memory().unwrap();
    let conn = storage.connection();
    conn.execute_batch(include_str!("../../../tests/fixtures/seed.sql"))
        .unwrap();
    assert_eq!(storage.brain_count().unwrap(), 2);
    assert!(
        count(
            conn,
            "SELECT COUNT(*) FROM knowledge_fts WHERE knowledge_fts MATCH 'fts5'"
        ) >= 1
    );
    assert!(count(conn, "SELECT COUNT(*) FROM knowledge_relations") >= 1);
    assert!(count(conn, "SELECT COUNT(*) FROM graph_edges") >= 1);

    conn.execute("DELETE FROM brains WHERE id = 'br-homelab'", [])
        .unwrap();
    assert_eq!(
        count(
            conn,
            "SELECT COUNT(*) FROM knowledge_items WHERE brain_id = 'br-homelab'"
        ),
        0
    );
    assert_eq!(
        count(
            conn,
            "SELECT COUNT(*) FROM knowledge_fts WHERE knowledge_fts MATCH 'node1'"
        ),
        0
    );
    assert_eq!(
        count(
            conn,
            "SELECT COUNT(*) FROM knowledge_fts WHERE knowledge_fts MATCH 'fts5'"
        ),
        2
    );
}
