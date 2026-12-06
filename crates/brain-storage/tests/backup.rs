use brain_core::KnowledgeType;
use brain_storage::{NewBrain, NewItem, Storage};
use tempfile::tempdir;

fn seeded() -> Storage {
    let storage = Storage::open_in_memory().unwrap();
    storage.create_brain(NewBrain::new("Demo")).unwrap();
    storage
        .create_item(
            "demo",
            NewItem::new(KnowledgeType::Memory, "Memoria", "contenido"),
        )
        .unwrap();
    storage
}

#[test]
fn backup_and_restore_round_trip() {
    let storage = seeded();
    let dir = tempdir().unwrap();
    let backup_path = dir.path().join("brain-backup.db");

    storage.backup_to(&backup_path).unwrap();
    brain_storage::verify_integrity(&backup_path).unwrap();

    let restored = Storage::open(&backup_path).unwrap();
    assert_eq!(restored.brain_count().unwrap(), 1);
    assert!(restored.get_item("demo", "memoria").is_ok());

    let mut empty = Storage::open_in_memory().unwrap();
    assert_eq!(empty.brain_count().unwrap(), 0);
    empty.restore_from(&backup_path).unwrap();
    assert_eq!(empty.brain_count().unwrap(), 1);
    assert!(empty.get_item("demo", "memoria").is_ok());
}

#[test]
fn corrupt_backup_is_rejected() {
    let dir = tempdir().unwrap();
    let path = dir.path().join("corrupt.db");
    std::fs::write(&path, b"no es una base de datos").unwrap();

    assert!(brain_storage::verify_integrity(&path).is_err());
    let mut storage = Storage::open_in_memory().unwrap();
    assert!(storage.restore_from(&path).is_err());
}
