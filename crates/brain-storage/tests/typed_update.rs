use brain_core::{ItemStatus, KnowledgeType};
use brain_storage::{ItemDetails, NewBrain, NewItem, Storage, UpdateDetails, UpdateItem};

fn setup() -> Storage {
    let storage = Storage::open_in_memory().unwrap();
    storage.create_brain(NewBrain::new("Demo")).unwrap();
    storage
}

#[test]
fn updates_with_expected_revision_and_keeps_details() {
    let storage = setup();
    let alternatives = vec!["opción a".to_string(), "opción b".to_string()];
    let mut input = NewItem::new(KnowledgeType::Decision, "Elegir opción", "elegir");
    input.summary = "resumen";
    input.details = ItemDetails::Decision {
        rationale: "razón inicial",
        alternatives: &alternatives,
        consequences: "consecuencia inicial",
    };
    let decision = storage.create_item("demo", input).unwrap();

    let updated = storage
        .update_item(
            "demo",
            &decision.id,
            UpdateItem {
                expected_revision: Some(decision.revision),
                details: UpdateDetails {
                    rationale: Some("razón nueva"),
                    ..UpdateDetails::default()
                },
                ..UpdateItem::default()
            },
        )
        .unwrap();
    assert_eq!(updated.revision, decision.revision + 1);

    let (rationale, stored_alternatives, consequences): (String, String, String) = storage
        .connection()
        .query_row(
            "SELECT rationale, alternatives, consequences
             FROM decision_details WHERE item_id = ?1",
            [&decision.id],
            |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?)),
        )
        .unwrap();
    assert_eq!(rationale, "razón nueva");
    assert_eq!(consequences, "consecuencia inicial");
    let stored: Vec<String> = serde_json::from_str(&stored_alternatives).unwrap();
    assert_eq!(stored, alternatives);

    assert!(
        storage
            .update_item(
                "demo",
                &decision.id,
                UpdateItem {
                    expected_revision: Some(decision.revision),
                    ..UpdateItem::default()
                },
            )
            .is_err()
    );
    assert_eq!(
        storage.get_item("demo", &decision.id).unwrap().revision,
        updated.revision
    );
}

#[test]
fn rejects_invalid_status_transitions() {
    let storage = setup();
    let wiki = storage
        .create_item(
            "demo",
            NewItem::new(KnowledgeType::Wiki, "Guía", "contenido"),
        )
        .unwrap();
    let archived = storage
        .update_item(
            "demo",
            &wiki.id,
            UpdateItem {
                status: Some(ItemStatus::Archived),
                ..UpdateItem::default()
            },
        )
        .unwrap();
    assert_eq!(archived.status, ItemStatus::Archived);
    assert!(
        storage
            .update_item(
                "demo",
                &wiki.id,
                UpdateItem {
                    status: Some(ItemStatus::Active),
                    ..UpdateItem::default()
                },
            )
            .is_err()
    );
    let other = storage
        .create_item("demo", NewItem::new(KnowledgeType::Wiki, "Otra", "texto"))
        .unwrap();
    assert!(
        storage
            .update_item(
                "demo",
                &other.id,
                UpdateItem {
                    status: Some(ItemStatus::Superseded),
                    ..UpdateItem::default()
                },
            )
            .is_err()
    );
}
