use brain_core::{BrainError, GeneratedItem, ItemStatus, KnowledgeType};
use brain_storage::{NewBrain, NewItem, Storage};

fn setup() -> Storage {
    let storage = Storage::open_in_memory().unwrap();
    storage.create_brain(NewBrain::new("Demo")).unwrap();
    storage
}

fn generated(kind: &str, title: &str, content: &str) -> GeneratedItem {
    GeneratedItem {
        kind: kind.into(),
        title: title.into(),
        slug: None,
        summary: format!("resumen de {title}"),
        content: content.into(),
        tags: vec!["generated".into()],
        card_type: None,
        priority: None,
    }
}

#[test]
fn prepares_submits_and_cancels_generation_jobs() {
    let storage = setup();
    storage
        .create_item(
            "demo",
            NewItem::new(KnowledgeType::Wiki, "Doc", "contenido existente"),
        )
        .unwrap();

    let (job, context) = storage
        .prepare_generation("demo", "wiki", "documentar la API", 3000, false)
        .unwrap();
    assert_eq!(job.status, "awaiting_agent");
    assert_eq!(context.budget_tokens, 3000);
    assert!(context.estimated_tokens <= context.budget_tokens);

    let items = vec![
        generated("wiki", "Doc", "contenido generado"),
        generated("wiki", "Guide", "guía generada"),
    ];
    let job = storage.submit_generation("demo", &job.id, &items).unwrap();
    assert_eq!(job.status, "succeeded");
    assert_eq!(
        job.result
            .as_ref()
            .and_then(|result| result.get("count"))
            .and_then(|count| count.as_i64()),
        Some(2)
    );

    let collided = storage.get_item("demo", "doc-gen1").unwrap();
    assert_eq!(collided.status, ItemStatus::PendingReview);
    assert_eq!(
        collided
            .metadata
            .get("generated")
            .and_then(|value| value.as_bool()),
        Some(true)
    );
    assert_eq!(
        collided
            .metadata
            .get("job_id")
            .and_then(|value| value.as_str()),
        Some(job.id.as_str())
    );
    let guide = storage.get_item("demo", "guide").unwrap();
    assert_eq!(guide.status, ItemStatus::PendingReview);
    assert_eq!(guide.tags, vec!["generated"]);

    let jobs = storage.list_generation_jobs("demo", 10).unwrap();
    assert_eq!(jobs.len(), 1);

    let (pending, _) = storage
        .prepare_generation("demo", "card", "tarjetas", 3000, false)
        .unwrap();
    let cancelled = storage.cancel_generation("demo", &pending.id).unwrap();
    assert_eq!(cancelled.status, "cancelled");
}

#[test]
fn failed_submit_rolls_back_created_items() {
    let storage = setup();
    let (job, _) = storage
        .prepare_generation("demo", "wiki", "documentar", 3000, false)
        .unwrap();
    let mut invalid = generated("wiki", "Inválida", "contenido");
    invalid.priority = Some("urgente".into());
    let items = vec![generated("wiki", "Válida", "primera"), invalid];

    let error = storage.submit_generation("demo", &job.id, &items);
    assert!(matches!(error, Err(BrainError::Invalid(_))));

    assert!(
        storage
            .list_items("demo", None, None, false, 10)
            .unwrap()
            .is_empty()
    );
    assert_eq!(
        storage.get_generation_job("demo", &job.id).unwrap().status,
        "awaiting_agent"
    );
}
