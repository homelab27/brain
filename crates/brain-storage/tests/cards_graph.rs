use brain_core::{
    BrainError, ItemStatus, KnowledgeType, Priority, RelationOrigin, RelationType, ReviewStatus,
};
use brain_storage::{NewBrain, NewItem, Storage};

fn setup() -> Storage {
    let storage = Storage::open_in_memory().unwrap();
    storage.create_brain(NewBrain::new("Demo")).unwrap();
    storage
}

#[test]
fn card_review_flow() {
    let storage = setup();
    let mut input = NewItem::new(
        KnowledgeType::Card,
        "Production protection",
        "Never delete production data",
    );
    input.card_type = Some("constraint");
    input.priority = Some(Priority::Critical);
    let card = storage.create_item("demo", input).unwrap();
    assert_eq!(card.card_type.as_deref(), Some("constraint"));
    assert_eq!(card.status, ItemStatus::Draft);

    let review = storage
        .submit_review("demo", "production-protection", Some("qoder"))
        .unwrap();
    assert_eq!(review.status, ReviewStatus::Pending);
    assert_eq!(
        storage
            .get_item("demo", "production-protection")
            .unwrap()
            .status,
        ItemStatus::PendingReview
    );
    assert_eq!(
        storage
            .reviews("demo", Some(ReviewStatus::Pending), 10)
            .unwrap()
            .len(),
        1
    );

    let approved = storage
        .resolve_review(
            "demo",
            "production-protection",
            true,
            Some("destroyer"),
            "ok",
        )
        .unwrap();
    assert_eq!(approved.status, ItemStatus::Verified);
    assert_eq!(
        storage
            .reviews("demo", Some(ReviewStatus::Approved), 10)
            .unwrap()
            .len(),
        1
    );

    let mut second = NewItem::new(KnowledgeType::Card, "Second card", "content");
    second.card_type = Some("pattern");
    storage.create_item("demo", second).unwrap();
    storage.submit_review("demo", "second-card", None).unwrap();
    let rejected = storage
        .resolve_review("demo", "second-card", false, None, "no")
        .unwrap();
    assert_eq!(rejected.status, ItemStatus::Draft);
    assert!(
        storage
            .resolve_review("demo", "second-card", true, None, "")
            .is_err()
    );

    let invalid = storage.create_item("demo", {
        let mut memory = NewItem::new(KnowledgeType::Memory, "Memoria", "contenido");
        memory.card_type = Some("bad!");
        memory
    });
    assert!(matches!(invalid, Err(BrainError::Invalid(_))));
    let memory = storage
        .create_item("demo", NewItem::new(KnowledgeType::Memory, "Memoria", "x"))
        .unwrap();
    assert!(matches!(
        storage.submit_review("demo", &memory.id, None),
        Err(BrainError::Invalid(_))
    ));
}

#[test]
fn knowledge_graph_sync_and_neighbors() {
    let storage = setup();
    let wiki = storage
        .create_item(
            "demo",
            NewItem::new(KnowledgeType::Wiki, "Arquitectura", "vista general"),
        )
        .unwrap();
    let card = storage
        .create_item(
            "demo",
            NewItem::new(KnowledgeType::Card, "Patron", "detalle"),
        )
        .unwrap();
    let third = storage
        .create_item(
            "demo",
            NewItem::new(KnowledgeType::Memory, "Tercero", "memoria"),
        )
        .unwrap();

    storage
        .add_relation(
            "demo",
            "arquitectura",
            "patron",
            RelationType::Documents,
            1.0,
            RelationOrigin::Manual,
        )
        .unwrap();
    storage
        .add_relation(
            "demo",
            "patron",
            "tercero",
            RelationType::RelatedTo,
            0.8,
            RelationOrigin::Manual,
        )
        .unwrap();

    let stats = storage.sync_knowledge_graph("demo").unwrap();
    assert_eq!(stats.nodes, 3);
    assert_eq!(stats.edges, 2);

    let neighbors = storage.graph_neighbors("demo", "arquitectura", 2).unwrap();
    assert_eq!(neighbors.len(), 2);
    assert_eq!(neighbors[0].id, card.id);
    assert_eq!(neighbors[0].depth, 1);
    assert_eq!(neighbors[0].relation, "documents");
    assert_eq!(neighbors[1].id, third.id);
    assert_eq!(neighbors[1].depth, 2);

    storage.delete_item("demo", "tercero").unwrap();
    let stats = storage.graph_stats("demo").unwrap();
    assert_eq!(stats.nodes, 2);
    assert_eq!(stats.edges, 1);
    let rebuilt = storage.sync_knowledge_graph("demo").unwrap();
    assert_eq!(rebuilt.nodes, 2);
    assert_eq!(rebuilt.edges, 1);
    assert_eq!(
        storage.graph_neighbors("demo", &wiki.id, 2).unwrap().len(),
        1
    );
}
