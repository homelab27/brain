use brain_core::{KnowledgeType, RelationOrigin, RelationType};
use brain_storage::{NewBrain, NewItem, Storage};
use serde_json::json;

fn setup() -> Storage {
    let storage = Storage::open_in_memory().unwrap();
    storage.create_brain(NewBrain::new("Demo")).unwrap();
    storage
}

#[test]
fn indexes_vector_search_and_hybrid() {
    let storage = setup();
    let rust = storage
        .create_item(
            "demo",
            NewItem::new(KnowledgeType::Memory, "Rust SQLite", "Rust and SQLite"),
        )
        .unwrap();
    let python = storage
        .create_item(
            "demo",
            NewItem::new(KnowledgeType::Memory, "Python", "Python scripting"),
        )
        .unwrap();

    let profile = storage
        .ensure_embedding_profile("demo", "mock", "mock", 2, json!({}))
        .unwrap();
    let sources = storage.embedding_sources("demo", 10).unwrap();
    assert_eq!(sources.len(), 2);
    let entries: Vec<(String, String, Vec<f32>)> = sources
        .iter()
        .map(|source| {
            let vector = if source.id == rust.id {
                vec![1.0, 0.0]
            } else {
                vec![0.0, 1.0]
            };
            (source.id.clone(), source.content_hash.clone(), vector)
        })
        .collect();
    let indexed = storage
        .store_embeddings("demo", &profile.id, &entries, sources.len() as i64)
        .unwrap();
    assert_eq!(indexed, 2);

    let hits = storage
        .vector_search("demo", &profile.id, &[1.0, 0.0], 10)
        .unwrap();
    assert_eq!(hits[0].0, rust.id);
    assert!(
        storage
            .vector_search("demo", &profile.id, &[1.0, 0.0, 0.0], 10)
            .is_err()
    );

    let hybrid = storage
        .hybrid_search(
            "demo",
            "Rust",
            Some(&[1.0, 0.0]),
            Some(&profile.id),
            10,
            true,
        )
        .unwrap();
    assert_eq!(hybrid[0].id, rust.id);
    assert!(hybrid.iter().any(|hit| hit.id == python.id));

    storage
        .add_relation(
            "demo",
            &rust.id,
            &python.id,
            RelationType::RelatedTo,
            1.0,
            RelationOrigin::Manual,
        )
        .unwrap();
    let lexical_graph = storage
        .hybrid_search("demo", "Rust", None, None, 10, true)
        .unwrap();
    assert!(
        lexical_graph
            .iter()
            .any(|hit| hit.id == python.id && hit.graph)
    );

    let stats = storage.embedding_stats("demo", &profile.id).unwrap();
    assert_eq!(stats.indexed_items, 2);
    assert_eq!(stats.total_items, 2);
    assert_eq!(stats.stale_items, 0);

    storage
        .update_item(
            "demo",
            &rust.id,
            brain_storage::UpdateItem {
                content: Some("contenido cambiado"),
                ..Default::default()
            },
        )
        .unwrap();
    let hits = storage
        .vector_search("demo", &profile.id, &[1.0, 0.0], 10)
        .unwrap();
    assert!(!hits.iter().any(|(id, _)| id == &rust.id));
    assert_eq!(
        storage
            .embedding_stats("demo", &profile.id)
            .unwrap()
            .stale_items,
        1
    );

    storage
        .delete_embedding_profile("demo", &profile.id)
        .unwrap();
    assert!(storage.latest_embedding_profile("demo").unwrap().is_none());
}
