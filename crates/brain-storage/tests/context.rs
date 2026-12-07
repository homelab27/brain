use brain_core::{ContextRequest, KnowledgeType, Priority, ScanChunk, ScanFile, ScanSymbol};
use brain_storage::{NewBrain, NewItem, Storage};
use tempfile::tempdir;

fn setup() -> Storage {
    let storage = Storage::open_in_memory().unwrap();
    storage.create_brain(NewBrain::new("Demo")).unwrap();
    storage
}

fn approved_constraint(storage: &Storage, title: &str, content: &str) {
    let mut input = NewItem::new(KnowledgeType::Card, title, content);
    input.card_type = Some("constraint");
    input.priority = Some(Priority::Critical);
    let card = storage.create_item("demo", input).unwrap();
    storage
        .submit_review("demo", &card.id, Some("test"))
        .unwrap();
    storage
        .resolve_review("demo", &card.id, true, Some("test"), "")
        .unwrap();
}

#[test]
fn builds_context_with_constraints_knowledge_and_code() {
    let storage = setup();
    approved_constraint(
        &storage,
        "Production protection",
        "Never delete production data",
    );
    storage
        .create_item(
            "demo",
            NewItem::new(
                KnowledgeType::Memory,
                "Migration process",
                "Run the migration before deploying production",
            ),
        )
        .unwrap();
    storage
        .create_item(
            "demo",
            NewItem::new(
                KnowledgeType::Memory,
                "Frontend theme",
                "colores y tipografía",
            ),
        )
        .unwrap();

    let dir = tempdir().unwrap();
    let files = vec![ScanFile {
        path: "src/migration.rs".into(),
        language: "rust".into(),
        content_hash: "h1".into(),
        size_bytes: 20,
        unchanged: false,
        symbols: vec![ScanSymbol {
            name: "migration".into(),
            kind: "function".into(),
            start_line: 1,
            end_line: 2,
            signature: Some("pub fn migration()".into()),
            parent_index: None,
        }],
        chunks: vec![ScanChunk {
            start_line: 1,
            end_line: 2,
            kind: "function".into(),
            content: "pub fn migration() {}".into(),
            content_hash: "c1".into(),
        }],
    }];
    storage.store_scan("demo", dir.path(), &files, 0).unwrap();

    let pack = storage
        .build_context_pack(
            "demo",
            ContextRequest {
                task: "migration production".into(),
                budget_tokens: 6000,
                include_code: true,
                ..ContextRequest::default()
            },
        )
        .unwrap();
    assert!(!pack.over_budget);
    assert_eq!(pack.constraints.len(), 1);
    assert_eq!(pack.constraints[0].title, "Production protection");
    assert!(
        pack.knowledge
            .iter()
            .any(|item| item.title == "Migration process")
    );
    assert!(pack.code.iter().any(|item| item.title == "migration"));
    assert!(pack.estimated_tokens <= pack.budget_tokens);

    let packs = storage.list_context_packs("demo", 10).unwrap();
    assert_eq!(packs.len(), 1);
    assert_eq!(packs[0].id, pack.id);
    let loaded = storage.get_context_pack("demo", &pack.id).unwrap();
    assert_eq!(loaded.task, pack.task);
    storage.delete_context_pack("demo", &pack.id).unwrap();
    assert!(storage.list_context_packs("demo", 10).unwrap().is_empty());
}

#[test]
fn warns_when_constraints_exceed_budget() {
    let storage = setup();
    let content = "regla crítica ".repeat(400);
    approved_constraint(&storage, "Critical rule", &content);

    let pack = storage
        .build_context_pack(
            "demo",
            ContextRequest {
                task: "regla".into(),
                budget_tokens: 200,
                include_code: false,
                ..ContextRequest::default()
            },
        )
        .unwrap();
    assert!(pack.over_budget);
    assert_eq!(pack.constraints.len(), 1);
    assert!(
        pack.warnings
            .iter()
            .any(|warning| warning.contains("restricciones críticas"))
    );
}

#[test]
fn truncation_respects_budget() {
    let storage = setup();
    let content = "palabra ".repeat(500);
    storage
        .create_item(
            "demo",
            NewItem::new(KnowledgeType::Memory, "Long memory", &content),
        )
        .unwrap();

    let pack = storage
        .build_context_pack(
            "demo",
            ContextRequest {
                task: "palabra".into(),
                budget_tokens: 300,
                include_code: false,
                ..ContextRequest::default()
            },
        )
        .unwrap();
    assert!(pack.estimated_tokens <= pack.budget_tokens);
    assert_eq!(pack.knowledge.len(), 1);
    assert!(pack.knowledge[0].content.ends_with('…'));
    assert!(
        pack.warnings
            .iter()
            .any(|warning| warning.contains("truncado"))
    );
}
