use std::fs;
use std::io::Write;
use std::process::{Command as StdCommand, Stdio};
use std::thread::sleep;
use std::time::{Duration, Instant};

use assert_cmd::Command;
use predicates::str::contains;
use tempfile::tempdir;

fn cli(home: &str) -> Command {
    let mut command = Command::cargo_bin("brain").unwrap();
    command.args(["--home", home]);
    command
}

#[test]
fn export_and_import_round_trip() {
    let first = tempdir().unwrap();
    let home_a = first.path().join("a");
    let home_a_arg = home_a.to_str().unwrap();
    cli(home_a_arg)
        .args(["create", "Demo", "--kind", "project"])
        .assert()
        .success();
    cli(home_a_arg)
        .args([
            "--brain",
            "demo",
            "remember",
            "FTS5 ofrece BM25",
            "--title",
            "FTS5",
            "--tag",
            "sqlite",
        ])
        .assert()
        .success();

    let export_dir = first.path().join("export");
    cli(home_a_arg)
        .args(["--brain", "demo", "export", export_dir.to_str().unwrap()])
        .assert()
        .success()
        .stdout(contains("Exportados 1 items"));
    assert!(export_dir.join("manifest.json").is_file());
    let markdown = fs::read_to_string(export_dir.join("items/memory/fts5.md")).unwrap();
    assert!(markdown.starts_with("---\n"));
    assert!(markdown.contains("type: memory"));
    assert!(markdown.contains("sqlite"));

    let zip_path = first.path().join("brain.zip");
    cli(home_a_arg)
        .args([
            "--brain",
            "demo",
            "export",
            zip_path.to_str().unwrap(),
            "--zip",
        ])
        .assert()
        .success();
    assert!(zip_path.is_file());

    let home_b = first.path().join("b");
    let home_b_arg = home_b.to_str().unwrap();
    cli(home_b_arg)
        .args(["create", "Demo", "--kind", "project"])
        .assert()
        .success();
    cli(home_b_arg)
        .args(["--brain", "demo", "import", export_dir.to_str().unwrap()])
        .assert()
        .success()
        .stdout(contains("Importados: 1"));
    cli(home_b_arg)
        .args(["--brain", "demo", "search", "BM25"])
        .assert()
        .success()
        .stdout(contains("fts5"));

    let home_c = first.path().join("c");
    let home_c_arg = home_c.to_str().unwrap();
    cli(home_c_arg)
        .args(["create", "Demo", "--kind", "project"])
        .assert()
        .success();
    cli(home_c_arg)
        .args(["--brain", "demo", "import", zip_path.to_str().unwrap()])
        .assert()
        .success()
        .stdout(contains("Importados: 1"));
    cli(home_c_arg)
        .args(["--brain", "demo", "item", "list"])
        .assert()
        .success()
        .stdout(contains("fts5"));

    cli(home_b_arg)
        .args(["--brain", "demo", "import", export_dir.to_str().unwrap()])
        .assert()
        .success()
        .stdout(contains("Importados: 0"))
        .stdout(contains("omitidos: 1"));
}

#[test]
fn backup_and_restore() {
    let dir = tempdir().unwrap();
    let home = dir.path().join("data");
    let home_arg = home.to_str().unwrap();
    cli(home_arg)
        .args(["create", "Demo", "--kind", "project"])
        .assert()
        .success();
    cli(home_arg)
        .args(["--brain", "demo", "remember", "primera memoria"])
        .assert()
        .success();

    let backup = dir.path().join("backup.db");
    cli(home_arg)
        .args(["backup", "--out", backup.to_str().unwrap()])
        .assert()
        .success()
        .stdout(contains("Backup verificado"));
    assert!(backup.is_file());

    cli(home_arg)
        .args(["--brain", "demo", "remember", "segunda memoria"])
        .assert()
        .success();
    cli(home_arg)
        .args(["--brain", "demo", "search", "segunda"])
        .assert()
        .success()
        .stdout(contains("segunda"));

    cli(home_arg)
        .args(["restore", backup.to_str().unwrap()])
        .assert()
        .failure()
        .stderr(contains("--yes"));

    cli(home_arg)
        .args(["restore", backup.to_str().unwrap(), "--yes"])
        .assert()
        .success()
        .stdout(contains("Restaurado"));

    cli(home_arg)
        .args(["--brain", "demo", "search", "segunda"])
        .assert()
        .success()
        .stdout(contains("Sin resultados"));
    cli(home_arg)
        .args(["--brain", "demo", "search", "primera"])
        .assert()
        .success()
        .stdout(contains("primera"));
}

#[test]
fn mcp_stdio_lists_tools() {
    let dir = tempdir().unwrap();
    let home = dir.path().join("data");
    let home_arg = home.to_str().unwrap();
    cli(home_arg)
        .args(["create", "Demo", "--kind", "project"])
        .assert()
        .success();

    let mut child = StdCommand::new(env!("CARGO_BIN_EXE_brain"))
        .args(["--home", home_arg, "--brain", "demo", "mcp"])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .unwrap();
    {
        let stdin = child.stdin.as_mut().unwrap();
        for line in [
            r#"{"jsonrpc":"2.0","id":1,"method":"initialize","params":{"protocolVersion":"2025-11-25","capabilities":{},"clientInfo":{"name":"test","version":"1"}}}"#,
            r#"{"jsonrpc":"2.0","method":"notifications/initialized"}"#,
            r#"{"jsonrpc":"2.0","id":2,"method":"tools/list","params":{}}"#,
        ] {
            stdin.write_all(line.as_bytes()).unwrap();
            stdin.write_all(b"\n").unwrap();
        }
    }
    drop(child.stdin.take());

    let start = Instant::now();
    while child.try_wait().unwrap().is_none() {
        if start.elapsed() > Duration::from_secs(10) {
            let _ = child.kill();
            break;
        }
        sleep(Duration::from_millis(50));
    }
    let output = child.wait_with_output().unwrap();
    let stdout = String::from_utf8_lossy(&output.stdout);
    assert!(stdout.contains("\"id\":1"), "sin initialize: {stdout}");
    assert!(stdout.contains("\"id\":2"), "sin tools/list: {stdout}");
    assert!(
        stdout.contains("brain_search"),
        "sin brain_search: {stdout}"
    );
    assert!(
        stdout.contains("brain_remember"),
        "sin brain_remember: {stdout}"
    );
    for tool in [
        "brain_session_list",
        "brain_session_get",
        "brain_session_close",
        "brain_update",
        "brain_relate",
        "brain_relations",
        "brain_relation_update",
        "brain_relation_delete",
    ] {
        assert!(stdout.contains(tool), "sin {tool}: {stdout}");
    }
}
