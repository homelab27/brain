use brain_core::{SessionStatus, SessionSummaryInput};
use brain_storage::{NewBrain, Storage};

fn setup() -> Storage {
    let storage = Storage::open_in_memory().unwrap();
    storage.create_brain(NewBrain::new("Demo")).unwrap();
    storage
}

#[test]
fn lists_pages_and_reads_events() {
    let storage = setup();
    let first = storage
        .start_session("demo", "Primera", Some("agent"), Some("test"))
        .unwrap();
    storage
        .start_session("demo", "Segunda", None, None)
        .unwrap();
    storage
        .start_session("demo", "Tercera", None, None)
        .unwrap();

    assert_eq!(
        storage
            .list_sessions_page("demo", None, 2, 0)
            .unwrap()
            .len(),
        2
    );
    assert_eq!(
        storage
            .list_sessions_page("demo", None, 2, 2)
            .unwrap()
            .len(),
        1
    );
    assert_eq!(
        storage
            .list_sessions_page("demo", Some(SessionStatus::Open), 10, 0)
            .unwrap()
            .len(),
        3
    );

    storage
        .add_session_event(&first.id, "note", serde_json::json!({"text": "uno"}))
        .unwrap();
    storage
        .add_session_event(&first.id, "note", serde_json::json!({"text": "dos"}))
        .unwrap();
    let events = storage.list_session_events(&first.id).unwrap();
    assert_eq!(events.len(), 2);
    assert_eq!(events[0].seq, 1);
    assert_eq!(events[1].seq, 2);
}

#[test]
fn summary_can_keep_session_open_and_close_is_idempotent() {
    let storage = setup();
    let session = storage
        .start_session("demo", "Resumible", None, None)
        .unwrap();
    storage
        .record_session_summary(
            &session.id,
            SessionSummaryInput {
                done: vec!["avance".into()],
                ..SessionSummaryInput::default()
            },
            false,
        )
        .unwrap();
    let open = storage.get_session(&session.id).unwrap();
    assert_eq!(open.status, SessionStatus::Open);
    assert!(open.closed_at.is_none());
    storage
        .add_session_event(&session.id, "note", serde_json::json!({}))
        .unwrap();

    let closed = storage
        .close_session(
            &session.id,
            SessionSummaryInput {
                pending: vec!["seguir".into()],
                ..SessionSummaryInput::default()
            },
        )
        .unwrap();
    assert_eq!(
        storage.get_session(&session.id).unwrap().status,
        SessionStatus::Closed
    );
    let repeated = storage
        .close_session(&session.id, SessionSummaryInput::default())
        .unwrap();
    assert_eq!(repeated.id, closed.id);
    assert_eq!(storage.session_summaries(&session.id).unwrap().len(), 2);
}
