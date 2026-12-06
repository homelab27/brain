use brain_core::{CommitInfo, ScanChunk, ScanFile, ScanSymbol};
use brain_storage::{NewBrain, Storage};
use tempfile::tempdir;

fn setup() -> Storage {
    let storage = Storage::open_in_memory().unwrap();
    storage.create_brain(NewBrain::new("Demo")).unwrap();
    storage
}

fn symbol(name: &str, kind: &str, signature: &str) -> ScanSymbol {
    ScanSymbol {
        name: name.into(),
        kind: kind.into(),
        start_line: 1,
        end_line: 2,
        signature: Some(signature.into()),
        parent_index: None,
    }
}

fn file(path: &str, symbols: Vec<ScanSymbol>, content: &str) -> ScanFile {
    ScanFile {
        path: path.into(),
        language: "rust".into(),
        content_hash: format!("hash-{path}"),
        size_bytes: content.len() as i64,
        unchanged: false,
        symbols,
        chunks: vec![ScanChunk {
            start_line: 1,
            end_line: 10,
            kind: "function".into(),
            content: content.into(),
            content_hash: format!("chunk-{path}"),
        }],
    }
}

#[test]
fn builds_code_graph_impact_and_commits() {
    let storage = setup();
    let dir = tempdir().unwrap();
    let root = dir.path();
    let files = vec![
        file(
            "src/widget.rs",
            vec![symbol("widget", "function", "pub fn widget()")],
            "pub fn widget() {}",
        ),
        file(
            "src/lib.rs",
            vec![
                symbol("use crate::widget;", "import", "use crate::widget;"),
                symbol("hello", "function", "pub fn hello()"),
                symbol("caller", "function", "pub fn caller()"),
            ],
            "use crate::widget;\npub fn hello() {}\npub fn caller() { hello(); }",
        ),
        file(
            "tests/lib.rs",
            vec![symbol("test_hello", "function", "fn test_hello()")],
            "fn test_hello() { hello(); }",
        ),
    ];
    storage.store_scan("demo", root, &files, 0).unwrap();

    let stats = storage.build_code_graph("demo").unwrap();
    assert_eq!(stats.nodes, 11);
    assert!(stats.edges >= 12, "edges {}", stats.edges);

    let impact = storage.impact_nodes("demo", "hello", 3).unwrap();
    assert!(impact.iter().any(|node| node.label == "caller"));
    assert!(impact.iter().any(|node| node.label == "src/lib.rs"));
    assert!(impact.iter().any(|node| node.label == "tests/lib.rs"));

    let dependencies = storage.dependency_nodes("demo", "src/lib.rs", 2).unwrap();
    assert!(
        dependencies
            .iter()
            .any(|node| node.label == "src/widget.rs")
    );

    let repositories = storage.list_repositories("demo").unwrap();
    let commits = vec![
        CommitInfo {
            hash: "b".into(),
            parents: vec!["a".into()],
            author: "Test".into(),
            committed_at: "2026-12-06T10:00:00Z".into(),
            summary: "segundo".into(),
        },
        CommitInfo {
            hash: "a".into(),
            parents: vec![],
            author: "Test".into(),
            committed_at: "2026-12-05T10:00:00Z".into(),
            summary: "primero".into(),
        },
    ];
    let stats = storage
        .ingest_commits("demo", &repositories[0].id, &commits)
        .unwrap();
    assert_eq!(stats.commits, 2);
    assert_eq!(stats.edges, 1);
    let listed = storage.list_commits("demo", 10).unwrap();
    assert_eq!(listed.len(), 2);
    assert_eq!(listed[0].hash, "b");
    assert_eq!(listed[0].parents, vec!["a"]);
}
