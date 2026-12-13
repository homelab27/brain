use brain_core::{
    BrainError, KnowledgeType, RelationOrigin, RelationType, SessionStatus, SessionSummaryInput,
    SourceKind,
};
use brain_storage::{
    ItemDetails, NewBrain, NewItem, NewSource, SearchOptions, Storage, UpdateItem,
};

fn setup() -> Storage {
    let storage = Storage::open_in_memory().unwrap();
    storage.create_brain(NewBrain::new("Demo")).unwrap();
    storage
}

fn memory(storage: &Storage, title: &str, content: &str) -> brain_core::KnowledgeItem {
    storage
        .create_item("demo", NewItem::new(KnowledgeType::Memory, title, content))
        .unwrap()
}

#[test]
fn memory_crud_search_and_versions() {
    let storage = setup();
    let mut input = NewItem::new(KnowledgeType::Memory, "FTS5", "FTS5 ofrece BM25 en SQLite");
    input.tags = vec!["sqlite".into(), "search".into()];
    let item = storage.create_item("demo", input).unwrap();
    assert_eq!(item.tags, vec!["sqlite", "search"]);
    assert_eq!(item.revision, 1);
    assert_eq!(storage.get_item("demo", "fts5").unwrap().id, item.id);
    assert_eq!(storage.get_item("demo", &item.id).unwrap().slug, "fts5");

    let hits = storage
        .search_items("demo", "BM25", SearchOptions::default())
        .unwrap();
    assert_eq!(hits.len(), 1);
    assert_eq!(hits[0].kind, KnowledgeType::Memory);
    assert!(hits[0].score <= 0.0);

    let updated = storage
        .update_item(
            "demo",
            "fts5",
            UpdateItem {
                content: Some("Ahora usa trigramas y BM25"),
                status: Some(brain_core::ItemStatus::Verified),
                ..Default::default()
            },
        )
        .unwrap();
    assert_eq!(updated.revision, 2);
    assert_eq!(updated.status, brain_core::ItemStatus::Verified);
    let revisions = storage.item_revisions("demo", "fts5").unwrap();
    assert_eq!(revisions.len(), 2);
    assert_eq!(revisions[0].revision, 2);
    assert_eq!(
        storage
            .search_items("demo", "trigramas", SearchOptions::default())
            .unwrap()
            .len(),
        1
    );

    storage.archive_item("demo", "fts5").unwrap();
    assert!(
        storage
            .list_items("demo", None, None, false, 10)
            .unwrap()
            .is_empty()
    );
    assert_eq!(
        storage
            .list_items("demo", None, None, true, 10)
            .unwrap()
            .len(),
        1
    );
    assert!(
        storage
            .search_items("demo", "trigramas", SearchOptions::default())
            .unwrap()
            .is_empty()
    );

    storage.delete_item("demo", "fts5").unwrap();
    assert!(storage.get_item("demo", "fts5").is_err());
}

#[test]
fn duplicate_detection_and_override() {
    let storage = setup();
    memory(&storage, "Uno", "mismo contenido");
    let duplicate = storage.create_item(
        "demo",
        NewItem::new(KnowledgeType::Memory, "Dos", "mismo contenido"),
    );
    assert!(matches!(duplicate, Err(BrainError::Conflict(_))));

    let mut allowed = NewItem::new(KnowledgeType::Memory, "Dos", "mismo contenido");
    allowed.allow_duplicate = true;
    assert!(storage.create_item("demo", allowed).is_ok());

    let same_slug = storage.create_item(
        "demo",
        NewItem::new(KnowledgeType::Memory, "Uno", "otro contenido"),
    );
    assert!(matches!(same_slug, Err(BrainError::Conflict(_))));
}

#[test]
fn decision_discovery_and_correction_details() {
    let storage = setup();
    let alternatives = vec!["Go".to_string(), "TypeScript".to_string()];
    let mut decision = NewItem::new(KnowledgeType::Decision, "Stack", "Rust y SQLite");
    decision.details = ItemDetails::Decision {
        rationale: "Rendimiento y distribución",
        alternatives: &alternatives,
        consequences: "Workspace Cargo",
    };
    let decision = storage.create_item("demo", decision).unwrap();
    let detail = storage.decision_detail(&decision.id).unwrap();
    assert_eq!(detail.rationale, "Rendimiento y distribución");
    assert_eq!(detail.alternatives, serde_json::json!(["Go", "TypeScript"]));
    assert_eq!(decision.status, brain_core::ItemStatus::Accepted);

    let mut discovery = NewItem::new(KnowledgeType::Discovery, "BM25", "FTS5 lo soporta");
    discovery.details = ItemDetails::Discovery {
        evidence: "docs.sqlite.org",
        confidence: 0.8,
    };
    let discovery = storage.create_item("demo", discovery).unwrap();
    assert_eq!(
        storage.discovery_detail(&discovery.id).unwrap().confidence,
        0.8
    );

    let mut correction = NewItem::new(
        KnowledgeType::Correction,
        "No usar DELETE",
        "Usar soft delete",
    );
    correction.details = ItemDetails::Correction {
        context: "Pérdida de historial",
        solution: "deleted_at",
        prevents: "borrados accidentales",
    };
    let correction = storage.create_item("demo", correction).unwrap();
    assert_eq!(
        storage.correction_detail(&correction.id).unwrap().solution,
        "deleted_at"
    );
}

#[test]
fn tags_sources_and_relations() {
    let storage = setup();
    let first = memory(&storage, "Primero", "contenido uno");
    let second = memory(&storage, "Segundo", "contenido dos");

    let tags = storage.add_item_tag("demo", "primero", "Rust").unwrap();
    assert_eq!(tags, vec!["rust"]);
    assert_eq!(
        storage.get_item("demo", "primero").unwrap().tags,
        vec!["rust"]
    );
    assert!(
        storage
            .remove_item_tag("demo", "primero", "rust")
            .unwrap()
            .is_empty()
    );

    let mut source = NewSource::new(SourceKind::File);
    source.path = Some("src/main.rs");
    source.start_line = Some(1);
    source.end_line = Some(10);
    storage.add_item_source("demo", "primero", source).unwrap();
    let sources = storage.item_sources("demo", "primero").unwrap();
    assert_eq!(sources.len(), 1);
    assert_eq!(sources[0].path.as_deref(), Some("src/main.rs"));

    let relation = storage
        .add_relation(
            "demo",
            "primero",
            "segundo",
            RelationType::RelatedTo,
            0.9,
            RelationOrigin::Manual,
        )
        .unwrap();
    assert_eq!(relation.source_id, first.id);
    assert_eq!(relation.target_id, second.id);
    let duplicate = storage.add_relation(
        "demo",
        "primero",
        "segundo",
        RelationType::RelatedTo,
        0.9,
        RelationOrigin::Manual,
    );
    assert!(matches!(duplicate, Err(BrainError::Conflict(_))));
    assert_eq!(storage.item_relations("demo", "segundo").unwrap().len(), 1);
    storage.delete_relation("demo", &relation.id).unwrap();
    assert!(
        storage
            .item_relations("demo", "segundo")
            .unwrap()
            .is_empty()
    );
}

#[test]
fn sessions_flow() {
    let storage = setup();
    let session = storage
        .start_session("demo", "Probar sesiones", Some("Qoder"), Some("CLI"))
        .unwrap();
    assert_eq!(session.status, SessionStatus::Open);
    assert_eq!(storage.list_sessions("demo", None, 10).unwrap().len(), 1);

    let first = storage
        .add_session_event(&session.id, "note", serde_json::json!({"text": "uno"}))
        .unwrap();
    let second = storage
        .add_session_event(&session.id, "note", serde_json::json!({"text": "dos"}))
        .unwrap();
    assert_eq!(first.seq, 1);
    assert_eq!(second.seq, 2);

    let summary = storage
        .close_session(
            &session.id,
            SessionSummaryInput {
                goal: String::new(),
                done: vec!["smoke".into()],
                discovered: vec!["fts".into()],
                decided: vec!["usar sesiones".into()],
                pending: vec!["tests".into()],
                notes: "cierre".into(),
            },
        )
        .unwrap();
    assert_eq!(summary.goal, "Probar sesiones");
    assert_eq!(summary.done, vec!["smoke"]);
    let closed = storage.get_session(&session.id).unwrap();
    assert_eq!(closed.status, SessionStatus::Closed);
    assert!(closed.closed_at.is_some());
    assert_eq!(storage.session_summaries(&session.id).unwrap().len(), 1);
    let repeated = storage
        .close_session(&session.id, SessionSummaryInput::default())
        .unwrap();
    assert_eq!(repeated.id, summary.id);
    assert_eq!(storage.session_summaries(&session.id).unwrap().len(), 1);
}

#[test]
fn brains_are_isolated() {
    let storage = setup();
    storage.create_brain(NewBrain::new("Otro")).unwrap();
    memory(&storage, "Aislado", "solo en demo");
    storage
        .create_item(
            "otro",
            NewItem::new(KnowledgeType::Memory, "Ajeno", "solo en otro"),
        )
        .unwrap();

    assert!(
        storage
            .search_items("demo", "ajeno", SearchOptions::default())
            .unwrap()
            .is_empty()
    );
    assert!(storage.get_item("demo", "ajeno").is_err());
    assert_eq!(
        storage
            .search_items("otro", "ajeno", SearchOptions::default())
            .unwrap()
            .len(),
        1
    );
}

#[test]
fn concurrent_duplicate_creation_keeps_one_item() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("brain.db");
    {
        let storage = Storage::open(&path).unwrap();
        storage.create_brain(NewBrain::new("Demo")).unwrap();
    }

    let barrier = std::sync::Arc::new(std::sync::Barrier::new(2));
    let handles: Vec<_> = ["Uno", "Dos"]
        .into_iter()
        .map(|title| {
            let path = path.clone();
            let barrier = barrier.clone();
            std::thread::spawn(move || {
                let storage = Storage::open(&path).unwrap();
                barrier.wait();
                storage
                    .create_item(
                        "demo",
                        NewItem::new(KnowledgeType::Memory, title, "mismo contenido"),
                    )
                    .map(|_| ())
                    .map_err(|error| error.to_string())
            })
        })
        .collect();

    let results: Vec<_> = handles
        .into_iter()
        .map(|handle| handle.join().unwrap())
        .collect();
    assert_eq!(results.iter().filter(|result| result.is_ok()).count(), 1);
    let storage = Storage::open(&path).unwrap();
    assert_eq!(
        storage
            .list_items("demo", Some(KnowledgeType::Memory), None, false, 10)
            .unwrap()
            .len(),
        1
    );
}
