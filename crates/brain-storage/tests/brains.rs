use brain_core::{Brain, BrainError, BrainKind, BrainStatus};
use brain_storage::{NewBrain, Storage};

fn create(storage: &Storage, name: &str, kind: BrainKind) -> Brain {
    storage
        .create_brain(NewBrain {
            name,
            description: "descripción",
            kind,
            slug: None,
        })
        .unwrap()
}

#[test]
fn creates_lists_and_resolves_by_id_or_slug() {
    let storage = Storage::open_in_memory().unwrap();
    let brain = create(&storage, "Homelab 27", BrainKind::Infrastructure);
    assert_eq!(brain.slug, "homelab-27");
    assert_eq!(brain.kind, BrainKind::Infrastructure);
    assert_eq!(brain.status, BrainStatus::Active);
    assert_eq!(brain.settings, serde_json::json!({}));

    let by_slug = storage.get_brain("homelab-27").unwrap();
    assert_eq!(by_slug.id, brain.id);
    assert_eq!(storage.get_brain(&brain.id).unwrap().slug, "homelab-27");
    assert_eq!(storage.list_brains(false).unwrap().len(), 1);
    assert!(storage.get_brain("missing").is_err());
}

#[test]
fn rejects_duplicates_and_invalid_values() {
    let storage = Storage::open_in_memory().unwrap();
    create(&storage, "Brain", BrainKind::Project);

    let duplicate = storage.create_brain(NewBrain::new("Brain"));
    assert!(matches!(duplicate, Err(BrainError::Conflict(_))));

    let explicit = storage.create_brain(NewBrain {
        name: "Otro",
        description: "",
        kind: BrainKind::Project,
        slug: Some("brain"),
    });
    assert!(matches!(explicit, Err(BrainError::Conflict(_))));

    let bad_slug = storage.create_brain(NewBrain {
        name: "X",
        description: "",
        kind: BrainKind::Project,
        slug: Some("Bad Slug"),
    });
    assert!(matches!(bad_slug, Err(BrainError::Invalid(_))));

    let empty = storage.create_brain(NewBrain::new("   "));
    assert!(matches!(empty, Err(BrainError::Invalid(_))));
}

#[test]
fn renames_archives_and_counts() {
    let storage = Storage::open_in_memory().unwrap();
    let brain = create(&storage, "Homelab 27", BrainKind::Infrastructure);

    let renamed = storage
        .rename_brain("homelab-27", "Homelab Principal")
        .unwrap();
    assert_eq!(renamed.name, "Homelab Principal");
    assert_eq!(renamed.slug, brain.slug);

    assert_eq!(storage.brain_counts().unwrap(), (1, 1));
    let archived = storage.archive_brain("homelab-27").unwrap();
    assert_eq!(archived.status, BrainStatus::Archived);
    assert!(storage.list_brains(false).unwrap().is_empty());
    assert_eq!(storage.list_brains(true).unwrap().len(), 1);
    assert_eq!(storage.brain_counts().unwrap(), (1, 0));
}

#[test]
fn delete_removes_data_and_keeps_other_brains() {
    let storage = Storage::open_in_memory().unwrap();
    let first = create(&storage, "Primero", BrainKind::Project);
    let second = create(&storage, "Segundo", BrainKind::Project);
    let conn = storage.connection();
    for (item, brain) in [("i1", &first), ("i2", &second)] {
        conn.execute(
            "INSERT INTO knowledge_items (id, brain_id, type, slug, title) VALUES (?1, ?2, 'memory', ?1, 'T')",
            rusqlite::params![item, brain.id],
        )
        .unwrap();
    }

    storage.delete_brain("primero").unwrap();
    assert!(matches!(
        storage.get_brain("primero"),
        Err(BrainError::NotFound(_))
    ));
    let remaining: i64 = conn
        .query_row("SELECT COUNT(*) FROM knowledge_items", [], |row| row.get(0))
        .unwrap();
    assert_eq!(remaining, 1);
    assert!(storage.delete_brain("primero").is_err());
}
