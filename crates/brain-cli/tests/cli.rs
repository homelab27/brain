use assert_cmd::Command;
use predicates::str::contains;
use tempfile::tempdir;

fn cli(home: &str) -> Command {
    let mut command = Command::cargo_bin("brain").unwrap();
    command.args(["--home", home]);
    command
}

#[test]
fn init_creates_layout_and_permissions() {
    let dir = tempdir().unwrap();
    let home = dir.path().join("data");
    let home_arg = home.to_str().unwrap();

    cli(home_arg)
        .arg("init")
        .assert()
        .success()
        .stdout(contains("schema v3"));

    for sub in [
        "attachments",
        "backups",
        "exports",
        "logs",
        "cache",
        "indexes",
        "templates",
    ] {
        assert!(home.join(sub).is_dir(), "falta {sub}");
    }
    assert!(home.join("config.toml").is_file());
    assert!(home.join("brain.db").is_file());

    cli(home_arg)
        .arg("status")
        .assert()
        .success()
        .stdout(contains("Schema: v3"))
        .stdout(contains("Brains: 0 activos / 0 totales"));

    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let mode =
            |path: &std::path::Path| std::fs::metadata(path).unwrap().permissions().mode() & 0o777;
        assert_eq!(mode(&home), 0o700);
        assert_eq!(mode(&home.join("config.toml")), 0o600);
        assert_eq!(mode(&home.join("brain.db")), 0o600);
    }
}

#[test]
fn brain_lifecycle_through_cli() {
    let dir = tempdir().unwrap();
    let home = dir.path().join("data");
    let home_arg = home.to_str().unwrap();

    cli(home_arg)
        .args([
            "create",
            "Homelab 27",
            "--description",
            "Servidor",
            "--kind",
            "infrastructure",
        ])
        .assert()
        .success()
        .stdout(contains("homelab-27"));

    cli(home_arg)
        .args(["list", "--json"])
        .assert()
        .success()
        .stdout(contains("\"slug\": \"homelab-27\""));

    cli(home_arg)
        .args(["show", "homelab-27"])
        .assert()
        .success()
        .stdout(contains("kind: infrastructure"));

    cli(home_arg)
        .args(["rename", "homelab-27", "Homelab Principal"])
        .assert()
        .success()
        .stdout(contains("Homelab Principal"));

    cli(home_arg)
        .args(["archive", "homelab-27"])
        .assert()
        .success()
        .stdout(contains("archived"));

    cli(home_arg)
        .args(["list"])
        .assert()
        .success()
        .stdout(contains("No hay brains"));

    cli(home_arg)
        .args(["list", "--all"])
        .assert()
        .success()
        .stdout(contains("homelab-27"));

    cli(home_arg)
        .args(["delete", "homelab-27"])
        .assert()
        .failure()
        .stderr(contains("--yes"));

    cli(home_arg)
        .args(["delete", "homelab-27", "--yes"])
        .assert()
        .success();

    cli(home_arg)
        .args(["show", "homelab-27"])
        .assert()
        .failure();
}

#[test]
fn knowledge_and_sessions_through_cli() {
    let dir = tempdir().unwrap();
    let home = dir.path().join("data");
    let home_arg = home.to_str().unwrap();

    cli(home_arg)
        .args(["create", "Demo", "--kind", "project"])
        .assert()
        .success();

    cli(home_arg)
        .args([
            "--brain",
            "demo",
            "remember",
            "FTS5 ofrece BM25 en SQLite",
            "--title",
            "FTS5",
            "--tag",
            "sqlite",
        ])
        .assert()
        .success()
        .stdout(contains("Memoria guardada: fts5"));

    cli(home_arg)
        .args(["--brain", "demo", "search", "BM25", "--json"])
        .assert()
        .success()
        .stdout(contains("\"slug\": \"fts5\""));

    cli(home_arg)
        .args(["--brain", "demo", "item", "show", "fts5"])
        .assert()
        .success()
        .stdout(contains("tipo: memory"))
        .stdout(contains("tags: sqlite"));

    cli(home_arg)
        .args([
            "--brain",
            "demo",
            "item",
            "edit",
            "fts5",
            "--content",
            "Ahora con trigramas",
        ])
        .assert()
        .success()
        .stdout(contains("revisión 2"));

    cli(home_arg)
        .args(["--brain", "demo", "item", "revisions", "fts5"])
        .assert()
        .success()
        .stdout(contains("r2"));

    cli(home_arg)
        .args(["--brain", "demo", "tag", "add", "fts5", "rust"])
        .assert()
        .success()
        .stdout(contains("rust"));

    cli(home_arg)
        .args([
            "--brain",
            "demo",
            "source",
            "add",
            "fts5",
            "--path",
            "src/lib.rs",
            "--start-line",
            "1",
        ])
        .assert()
        .success()
        .stdout(contains("Fuente añadida"));

    cli(home_arg)
        .args([
            "--brain",
            "demo",
            "decision",
            "Stack Rust",
            "--rationale",
            "Rendimiento local",
            "--alternative",
            "Go",
        ])
        .assert()
        .success()
        .stdout(contains("stack-rust"));

    cli(home_arg)
        .args([
            "--brain",
            "demo",
            "relate",
            "fts5",
            "stack-rust",
            "--relation",
            "documents",
        ])
        .assert()
        .success()
        .stdout(contains("Relación creada"));

    cli(home_arg)
        .args(["--brain", "demo", "relations", "fts5"])
        .assert()
        .success()
        .stdout(contains("documents"));

    let output = cli(home_arg)
        .args([
            "--brain",
            "demo",
            "session",
            "start",
            "--goal",
            "Prueba de sesión",
        ])
        .output()
        .unwrap();
    assert!(output.status.success());
    let stdout = String::from_utf8(output.stdout).unwrap();
    let session_id = stdout.split_whitespace().nth(2).unwrap().to_string();

    cli(home_arg)
        .args([
            "--brain",
            "demo",
            "session",
            "close",
            &session_id,
            "--done",
            "smoke",
            "--pending",
            "tests",
        ])
        .assert()
        .success()
        .stdout(contains("Sesión cerrada"));

    cli(home_arg)
        .args(["--brain", "demo", "session", "list"])
        .assert()
        .success()
        .stdout(contains("closed"));

    cli(home_arg)
        .args(["--brain", "demo", "item", "delete", "fts5"])
        .assert()
        .failure()
        .stderr(contains("--yes"));

    cli(home_arg)
        .args(["--brain", "demo", "item", "delete", "fts5", "--yes"])
        .assert()
        .success();

    cli(home_arg)
        .args(["--brain", "demo", "search", "trigramas"])
        .assert()
        .success()
        .stdout(contains("Sin resultados"));
}
