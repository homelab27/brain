use brain_core::{ScanChunk, ScanFile, ScanSymbol};
use brain_storage::{NewBrain, Storage};
use tempfile::tempdir;

fn setup() -> Storage {
    let storage = Storage::open_in_memory().unwrap();
    storage.create_brain(NewBrain::new("Demo")).unwrap();
    storage
}

fn scan_file(path: &str, hash: &str, symbol: &str, unchanged: bool) -> ScanFile {
    ScanFile {
        path: path.to_string(),
        language: "rust".into(),
        content_hash: hash.into(),
        size_bytes: 10,
        unchanged,
        symbols: if unchanged {
            Vec::new()
        } else {
            vec![ScanSymbol {
                name: symbol.into(),
                kind: "function".into(),
                start_line: 1,
                end_line: 2,
                signature: Some(format!("pub fn {symbol}()")),
                parent_index: None,
            }]
        },
        chunks: if unchanged {
            Vec::new()
        } else {
            vec![ScanChunk {
                start_line: 1,
                end_line: 2,
                kind: "function".into(),
                content: format!("pub fn {symbol}() {{}}"),
                content_hash: format!("chunk-{symbol}"),
            }]
        },
    }
}

#[test]
fn stores_reuses_and_removes_code_index() {
    let storage = setup();
    let dir = tempdir().unwrap();
    let root = dir.path();

    let files = vec![
        scan_file("src/lib.rs", "h1", "hello", false),
        scan_file("src/widget.rs", "h2", "widget", false),
    ];
    let report = storage.store_scan("demo", root, &files, 2).unwrap();
    assert_eq!(report.stats.files, 2);
    assert_eq!(report.stats.symbols, 2);
    assert_eq!(report.stats.chunks, 2);
    assert_eq!(report.stats.skipped_files, 2);

    let repositories = storage.list_repositories("demo").unwrap();
    assert_eq!(repositories.len(), 1);
    let hashes = storage.file_hashes(&repositories[0].id).unwrap();
    assert_eq!(hashes.get("src/lib.rs"), Some(&"h1".to_string()));
    assert_eq!(storage.list_code_files("demo", 10).unwrap().len(), 2);
    let hits = storage.search_symbols("demo", "hell", 10).unwrap();
    assert_eq!(hits.len(), 1);
    assert_eq!(hits[0].path, "src/lib.rs");
    assert_eq!(hits[0].kind, "function");

    let rescan = vec![
        scan_file("src/lib.rs", "h1", "hello", true),
        scan_file("src/new.rs", "h3", "new_fn", false),
    ];
    let report = storage.store_scan("demo", root, &rescan, 0).unwrap();
    assert_eq!(report.stats.files, 2);
    assert_eq!(report.stats.unchanged_files, 1);
    let paths: Vec<String> = storage
        .list_code_files("demo", 10)
        .unwrap()
        .into_iter()
        .map(|file| file.path)
        .collect();
    assert_eq!(paths, vec!["src/lib.rs", "src/new.rs"]);
    assert_eq!(
        storage.search_symbols("demo", "hello", 10).unwrap().len(),
        1
    );
    assert_eq!(
        storage.search_symbols("demo", "new_fn", 10).unwrap().len(),
        1
    );

    storage
        .delete_repository("demo", &repositories[0].id)
        .unwrap();
    assert!(storage.list_code_files("demo", 10).unwrap().is_empty());
}
