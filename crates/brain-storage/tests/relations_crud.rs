use brain_core::{KnowledgeType, RelationOrigin, RelationType};
use brain_storage::{NewBrain, NewItem, Storage};

fn setup() -> Storage {
    let storage = Storage::open_in_memory().unwrap();
    storage.create_brain(NewBrain::new("Demo")).unwrap();
    for (slug, title) in [("alfa", "Alfa"), ("beta", "Beta"), ("gamma", "Gamma")] {
        let item = storage
            .create_item("demo", NewItem::new(KnowledgeType::Wiki, title, slug))
            .unwrap();
        assert_eq!(item.slug, slug);
    }
    storage
}

#[test]
fn creates_lists_updates_and_deletes_relations() {
    let storage = setup();
    let relation = storage
        .add_relation(
            "demo",
            "alfa",
            "beta",
            RelationType::RelatedTo,
            1.0,
            RelationOrigin::Agent,
        )
        .unwrap();

    let relations = storage.item_relations("demo", "alfa").unwrap();
    assert_eq!(relations.len(), 1);
    assert_eq!(relations[0].id, relation.id);

    let updated = storage
        .update_relation(
            "demo",
            &relation.id,
            Some(RelationType::Supports),
            Some(0.5),
        )
        .unwrap();
    assert_eq!(updated.relation_type, RelationType::Supports);
    assert_eq!(updated.confidence, 0.5);
    let listed = storage.item_relations("demo", "beta").unwrap();
    assert_eq!(listed[0].relation_type, RelationType::Supports);

    storage.delete_relation("demo", &relation.id).unwrap();
    assert!(storage.item_relations("demo", "alfa").unwrap().is_empty());
    assert_eq!(storage.graph_stats("demo").unwrap().edges, 0);
}

#[test]
fn rejects_self_duplicate_and_cycle() {
    let storage = setup();
    assert!(
        storage
            .add_relation(
                "demo",
                "alfa",
                "alfa",
                RelationType::RelatedTo,
                1.0,
                RelationOrigin::Agent,
            )
            .is_err()
    );

    storage
        .add_relation(
            "demo",
            "alfa",
            "beta",
            RelationType::RelatedTo,
            1.0,
            RelationOrigin::Agent,
        )
        .unwrap();
    assert!(
        storage
            .add_relation(
                "demo",
                "alfa",
                "beta",
                RelationType::RelatedTo,
                1.0,
                RelationOrigin::Agent,
            )
            .is_err()
    );

    storage
        .add_relation(
            "demo",
            "alfa",
            "beta",
            RelationType::Supersedes,
            1.0,
            RelationOrigin::Agent,
        )
        .unwrap();
    assert!(
        storage
            .add_relation(
                "demo",
                "beta",
                "alfa",
                RelationType::Supersedes,
                1.0,
                RelationOrigin::Agent,
            )
            .is_err()
    );

    let duplicate_type = storage
        .add_relation(
            "demo",
            "alfa",
            "gamma",
            RelationType::RelatedTo,
            1.0,
            RelationOrigin::Agent,
        )
        .unwrap();
    storage
        .add_relation(
            "demo",
            "alfa",
            "gamma",
            RelationType::Supports,
            1.0,
            RelationOrigin::Agent,
        )
        .unwrap();
    assert!(
        storage
            .update_relation(
                "demo",
                &duplicate_type.id,
                Some(RelationType::Supports),
                None
            )
            .is_err()
    );
}
