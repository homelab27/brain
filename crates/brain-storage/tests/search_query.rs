use brain_core::KnowledgeType;
use brain_storage::{NewBrain, NewItem, SearchOptions, Storage};

fn setup() -> Storage {
    let storage = Storage::open_in_memory().unwrap();
    storage.create_brain(NewBrain::new("Demo")).unwrap();
    storage
}

#[test]
fn phrase_and_exclusion_filter_results() {
    let storage = setup();
    storage
        .create_item(
            "demo",
            NewItem::new(
                KnowledgeType::Wiki,
                "Caddy 403",
                "Caddy devuelve 403 por permisos de archivo",
            ),
        )
        .unwrap();
    storage
        .create_item(
            "demo",
            NewItem::new(
                KnowledgeType::Wiki,
                "Caddy 200",
                "Caddy responde 200 tras cambiar la configuración",
            ),
        )
        .unwrap();

    let hits = storage
        .search_items(
            "demo",
            "caddy -403",
            SearchOptions {
                limit: 10,
                ..SearchOptions::default()
            },
        )
        .unwrap();
    assert_eq!(hits.len(), 1);
    assert_eq!(hits[0].title, "Caddy 200");

    let hits = storage
        .search_items(
            "demo",
            "\"permisos de archivo\"",
            SearchOptions {
                limit: 10,
                ..SearchOptions::default()
            },
        )
        .unwrap();
    assert_eq!(hits.len(), 1);
    assert_eq!(hits[0].title, "Caddy 403");

    assert!(
        storage
            .search_items("demo", "-caddy", SearchOptions::default())
            .is_err()
    );
}
