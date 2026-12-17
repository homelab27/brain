use std::io::{Read, Write};
use std::net::TcpListener;
use std::thread;

use brain_core::{KnowledgeType, RelationOrigin, RelationType};
use brain_embeddings::EmbeddingConfig;
use brain_storage::{AutoRelateOptions, NewBrain, NewItem, Storage};
use serde_json::json;

fn setup() -> Storage {
    let storage = Storage::open_in_memory().unwrap();
    storage.create_brain(NewBrain::new("Demo")).unwrap();
    storage
}

fn mock_embeddings_server(vector: [f32; 2], responses: usize) -> String {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let addr = listener.local_addr().unwrap();
    thread::spawn(move || {
        for _ in 0..responses {
            let Ok((mut stream, _)) = listener.accept() else {
                break;
            };
            let mut buf = [0u8; 8192];
            let _ = stream.read(&mut buf);
            let body = format!(
                r#"{{"data":[{{"embedding":[{},{}]}}]}}"#,
                vector[0], vector[1]
            );
            let response = format!(
                "HTTP/1.1 200 OK\r\ncontent-type: application/json\r\ncontent-length: {}\r\nconnection: close\r\n\r\n{}",
                body.len(),
                body
            );
            let _ = stream.write_all(response.as_bytes());
            let _ = stream.flush();
        }
    });
    format!("http://{addr}/v1")
}

fn options(base_url: &str, direct: f64, propose: f64, max_links: usize) -> AutoRelateOptions {
    let embeddings = EmbeddingConfig::from_settings("local", "mock", base_url, "", 2).unwrap();
    AutoRelateOptions::new(Some(embeddings), direct, propose, max_links).unwrap()
}

fn tag_only_options() -> AutoRelateOptions {
    AutoRelateOptions::new(None, 0.85, 0.75, 3).unwrap()
}

fn create(storage: &Storage, title: &str, content: &str, tags: &[&str]) -> String {
    let mut input = NewItem::new(KnowledgeType::Memory, title, content);
    input.allow_duplicate = true;
    input.tags = tags.iter().map(|tag| (*tag).to_string()).collect();
    storage.create_item("demo", input).unwrap().id
}

fn index_vectors(storage: &Storage, profile_id: &str, vectors: &[(&str, Vec<f32>)]) {
    let sources = storage.embedding_sources("demo", 50).unwrap();
    let entries: Vec<_> = sources
        .iter()
        .filter_map(|source| {
            vectors
                .iter()
                .find(|(id, _)| *id == source.id)
                .map(|(_, vector)| {
                    (
                        source.id.clone(),
                        source.content_hash.clone(),
                        vector.clone(),
                    )
                })
        })
        .collect();
    let total = entries.len() as i64;
    storage
        .store_embeddings("demo", profile_id, &entries, total)
        .unwrap();
}

#[test]
fn direct_relation_and_proposal_by_similarity() {
    let storage = setup();
    let high = create(&storage, "Alta", "alta similitud", &[]);
    let mid = create(&storage, "Media", "similitud media", &[]);
    let low = create(&storage, "Baja", "sin similitud", &[]);
    let profile = storage
        .ensure_embedding_profile("demo", "mock", "mock", 2, json!({}))
        .unwrap();
    index_vectors(
        &storage,
        &profile.id,
        &[
            (&high, vec![1.0, 0.0]),
            (&mid, vec![0.6, 0.8]),
            (&low, vec![0.0, 1.0]),
        ],
    );

    let base_url = mock_embeddings_server([1.0, 0.0], 3);
    let options = options(&base_url, 0.85, 0.5, 3);
    let new_item = create(&storage, "Nueva", "items relacionados", &[]);
    let outcome = storage
        .auto_relate_new_item("demo", &new_item, &options)
        .unwrap();

    assert_eq!(outcome.relations.len(), 1);
    assert_eq!(outcome.relations[0].target_id, high);
    assert_eq!(outcome.relations[0].relation_type, RelationType::RelatedTo);
    assert_eq!(outcome.relations[0].origin, RelationOrigin::Curator);
    assert!((outcome.relations[0].confidence - 1.0).abs() < 1e-4);

    assert_eq!(outcome.proposals.len(), 1);
    assert_eq!(outcome.proposals[0].kind, "relate");
    assert_eq!(outcome.proposals[0].status, "proposed");
    assert_eq!(outcome.proposals[0].evidence["target_id"], mid);

    let stats = storage.embedding_stats("demo", &profile.id).unwrap();
    assert_eq!(stats.indexed_items, 4);

    let again = storage
        .auto_relate_new_item("demo", &new_item, &options)
        .unwrap();
    assert!(again.relations.is_empty());
    assert!(again.proposals.is_empty());
    let relations = storage.item_relations("demo", &new_item).unwrap();
    assert_eq!(relations.len(), 1);
    let proposals = storage
        .list_curator_proposals("demo", Some("proposed"), 20)
        .unwrap();
    assert_eq!(proposals.iter().filter(|p| p.kind == "relate").count(), 1);
}

#[test]
fn respects_max_links() {
    let storage = setup();
    let existing: Vec<String> = (0..3)
        .map(|index| create(&storage, &format!("Item {index}"), "contenido", &[]))
        .collect();
    let profile = storage
        .ensure_embedding_profile("demo", "mock", "mock", 2, json!({}))
        .unwrap();
    let vectors: Vec<(&str, Vec<f32>)> = existing
        .iter()
        .map(|id| (id.as_str(), vec![1.0, 0.0]))
        .collect();
    index_vectors(&storage, &profile.id, &vectors);

    let base_url = mock_embeddings_server([1.0, 0.0], 2);
    let options = options(&base_url, 0.9, 0.5, 2);
    let new_item = create(&storage, "Nueva", "muchos vecinos", &[]);
    let outcome = storage
        .auto_relate_new_item("demo", &new_item, &options)
        .unwrap();
    assert_eq!(outcome.relations.len(), 2);
    assert!(outcome.proposals.is_empty());
}

#[test]
fn relates_by_shared_tag_without_embeddings_profile() {
    let storage = setup();
    let existing = create(&storage, "Rust previo", "contenido", &["rust"]);
    let new_item = create(&storage, "Rust nuevo", "contenido nuevo", &["rust"]);
    let outcome = storage
        .auto_relate_new_item("demo", &new_item, &tag_only_options())
        .unwrap();
    assert_eq!(outcome.relations.len(), 1);
    assert_eq!(outcome.relations[0].target_id, existing);
    assert_eq!(outcome.relations[0].origin, RelationOrigin::Curator);
    assert!((outcome.relations[0].confidence - 0.6).abs() < 1e-4);
    assert!(outcome.proposals.is_empty());
}

#[test]
fn provider_failure_does_not_block_save_or_tag_relations() {
    let storage = setup();
    let existing = create(&storage, "Rust previo", "contenido", &["rust"]);
    let profile = storage
        .ensure_embedding_profile("demo", "mock", "mock", 2, json!({}))
        .unwrap();
    index_vectors(&storage, &profile.id, &[(&existing, vec![1.0, 0.0])]);

    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let unused = listener.local_addr().unwrap();
    drop(listener);
    let options = options(&format!("http://{unused}/v1"), 0.85, 0.75, 3);
    let new_item = create(&storage, "Rust nuevo", "contenido", &["rust"]);
    let outcome = storage
        .auto_relate_new_item("demo", &new_item, &options)
        .unwrap();
    assert_eq!(outcome.relations.len(), 1);
    assert_eq!(outcome.relations[0].target_id, existing);
}

#[test]
fn backfill_creates_relation_and_proposal_idempotently() {
    let storage = setup();
    let a = create(&storage, "A", "contenido a", &[]);
    let b = create(&storage, "B", "contenido b", &[]);
    let c = create(&storage, "C", "contenido c", &[]);
    let profile = storage
        .ensure_embedding_profile("demo", "mock", "mock", 2, json!({}))
        .unwrap();
    index_vectors(
        &storage,
        &profile.id,
        &[
            (&a, vec![1.0, 0.0]),
            (&b, vec![0.8, 0.6]),
            (&c, vec![0.5, 0.866_025_4]),
        ],
    );

    let options = options("http://127.0.0.1:1/v1", 0.9, 0.6, 3);
    let result = storage.backfill_auto_relations("demo", &options).unwrap();
    assert_eq!(result.items, 3);
    assert_eq!(result.relations, 1);
    assert_eq!(result.proposals, 1);

    let relations_b = storage.item_relations("demo", &b).unwrap();
    assert_eq!(relations_b.len(), 1);
    assert_eq!(relations_b[0].target_id, c);
    assert_eq!(relations_b[0].origin, RelationOrigin::Curator);
    let proposals = storage
        .list_curator_proposals("demo", Some("proposed"), 20)
        .unwrap();
    assert_eq!(proposals.len(), 1);
    assert_eq!(proposals[0].evidence["source_id"], a);
    assert_eq!(proposals[0].evidence["target_id"], b);

    let again = storage.backfill_auto_relations("demo", &options).unwrap();
    assert_eq!(again.items, 3);
    assert_eq!(again.relations, 0);
    assert_eq!(again.proposals, 0);
}

#[test]
fn backfill_relates_by_shared_tag_without_similarity() {
    let storage = setup();
    let a = create(&storage, "A", "contenido a", &["rust"]);
    let b = create(&storage, "B", "contenido b", &["rust"]);
    let profile = storage
        .ensure_embedding_profile("demo", "mock", "mock", 2, json!({}))
        .unwrap();
    index_vectors(
        &storage,
        &profile.id,
        &[(&a, vec![1.0, 0.0]), (&b, vec![0.0, 1.0])],
    );

    let options = options("http://127.0.0.1:1/v1", 0.9, 0.8, 3);
    let result = storage.backfill_auto_relations("demo", &options).unwrap();
    assert_eq!(result.relations, 1);
    assert_eq!(result.proposals, 0);
    let relations = storage.item_relations("demo", &a).unwrap();
    assert_eq!(relations.len(), 1);
    assert!((relations[0].confidence - 0.6).abs() < 1e-4);
}

#[test]
fn backfill_without_embeddings_index_relates_by_shared_tag() {
    let storage = setup();
    let a = create(&storage, "A", "contenido a", &["rust"]);
    let b = create(&storage, "B", "contenido b", &["rust"]);
    let result = storage
        .backfill_auto_relations("demo", &tag_only_options())
        .unwrap();
    assert_eq!(result.items, 2);
    assert_eq!(result.relations, 1);
    assert_eq!(result.proposals, 0);
    let relations = storage.item_relations("demo", &a).unwrap();
    assert_eq!(relations.len(), 1);
    assert_eq!(relations[0].target_id, b);
    assert!((relations[0].confidence - 0.6).abs() < 1e-4);
}

#[test]
fn backfill_without_embeddings_or_tags_creates_nothing() {
    let storage = setup();
    let _ = create(&storage, "A", "contenido a", &[]);
    let _ = create(&storage, "B", "contenido b", &[]);
    let result = storage
        .backfill_auto_relations("demo", &tag_only_options())
        .unwrap();
    assert_eq!(result.items, 2);
    assert_eq!(result.relations, 0);
    assert_eq!(result.proposals, 0);
}

#[test]
fn validates_options() {
    let embeddings =
        EmbeddingConfig::from_settings("local", "mock", "http://127.0.0.1:1/v1", "", 2).unwrap();
    assert!(AutoRelateOptions::new(Some(embeddings.clone()), 1.5, 0.5, 3).is_err());
    assert!(AutoRelateOptions::new(Some(embeddings.clone()), 0.5, 0.8, 3).is_err());
    assert!(AutoRelateOptions::new(Some(embeddings), 0.85, 0.75, 0).is_err());
    assert!(AutoRelateOptions::new(None, 0.85, 0.75, 0).is_err());
}
