use brain_core::KnowledgeType;
use brain_storage::{NewBrain, NewItem, Storage};

fn setup() -> Storage {
    let storage = Storage::open_in_memory().unwrap();
    storage.create_brain(NewBrain::new("Demo")).unwrap();
    storage
        .create_item(
            "demo",
            NewItem::new(KnowledgeType::Wiki, "Guía", "contenido"),
        )
        .unwrap();
    storage
}

fn table_exists(storage: &Storage, name: &str) -> bool {
    storage
        .connection()
        .query_row(
            "SELECT EXISTS(SELECT 1 FROM sqlite_master WHERE type = 'table' AND name = ?1)",
            [name],
            |row| row.get::<_, bool>(0),
        )
        .unwrap()
}

fn column_exists(storage: &Storage, table: &str, column: &str) -> bool {
    let mut stmt = storage
        .connection()
        .prepare(&format!("PRAGMA table_info({table})"))
        .unwrap();
    let names: Vec<String> = stmt
        .query_map([], |row| row.get::<_, String>(1))
        .unwrap()
        .map(Result::unwrap)
        .collect();
    names.iter().any(|name| name == column)
}

#[test]
fn reports_status_and_rolls_back_in_order() {
    let storage = setup();
    let (current, applied, pending) = storage.migration_status().unwrap();
    assert_eq!(current, 6);
    assert_eq!(applied, vec![1, 2, 3, 4, 5, 6]);
    assert!(pending.is_empty());

    let reverted = storage.rollback_to(5).unwrap();
    assert_eq!(reverted, vec![6]);
    assert_eq!(storage.schema_version().unwrap(), 5);
    assert!(!table_exists(&storage, "embedding_ann_indexes"));
    assert!(table_exists(&storage, "knowledge_items"));

    let reverted = storage.rollback_to(3).unwrap();
    assert_eq!(reverted, vec![5, 4]);
    assert_eq!(storage.schema_version().unwrap(), 3);
    let profile_index: bool = storage
        .connection()
        .query_row(
            "SELECT EXISTS(SELECT 1 FROM sqlite_master
             WHERE type = 'index' AND name = 'idx_embedding_records_profile')",
            [],
            |row| row.get(0),
        )
        .unwrap();
    assert!(!profile_index);
    assert!(column_exists(&storage, "knowledge_items", "card_type"));

    let reverted = storage.rollback_to(1).unwrap();
    assert_eq!(reverted, vec![3, 2]);
    assert_eq!(storage.schema_version().unwrap(), 1);
    assert!(!column_exists(&storage, "knowledge_items", "content_hash"));
    assert!(!column_exists(&storage, "knowledge_items", "card_type"));
    let items: i64 = storage
        .connection()
        .query_row("SELECT COUNT(*) FROM knowledge_items", [], |row| row.get(0))
        .unwrap();
    assert_eq!(items, 1);
}

#[test]
fn rejects_invalid_targets() {
    let storage = setup();
    assert!(storage.rollback_to(0).is_err());
    assert!(storage.rollback_to(7).is_err());
    assert!(storage.rollback_to(6).unwrap().is_empty());
}
