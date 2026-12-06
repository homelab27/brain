use std::fs;

use assert_cmd::Command;
use predicates::str::contains;
use tempfile::tempdir;

fn cli(home: &str) -> Command {
    let mut command = Command::cargo_bin("brain").unwrap();
    command.args(["--home", home]);
    command
}

#[test]
fn scans_repository_and_searches_symbols() {
    let dir = tempdir().unwrap();
    let repository = dir.path().join("repo");
    fs::create_dir_all(repository.join("src")).unwrap();
    fs::write(
        repository.join("src/lib.rs"),
        "pub struct Widget { name: String }\npub fn hello() {}\n",
    )
    .unwrap();
    fs::write(repository.join("README.md"), "# Demo\n\nTexto.").unwrap();
    fs::write(repository.join("ignored.rs"), "pub fn ignored() {}").unwrap();
    fs::write(repository.join(".gitignore"), "ignored.rs\n").unwrap();
    fs::write(repository.join("binary.bin"), b"\0\0nope").unwrap();

    let home = dir.path().join("data");
    let home_arg = home.to_str().unwrap();
    let repo_arg = repository.to_str().unwrap();

    cli(home_arg)
        .args(["create", "Demo", "--kind", "project"])
        .assert()
        .success();

    cli(home_arg)
        .args([
            "--brain",
            "demo",
            "repo",
            "add",
            repo_arg,
            "--name",
            "demo-repo",
        ])
        .assert()
        .success()
        .stdout(contains("Repositorio: demo-repo"));

    cli(home_arg)
        .args(["--brain", "demo", "scan", repo_arg])
        .assert()
        .success()
        .stdout(contains("Archivos: 2"))
        .stdout(contains("símbolos: 2"))
        .stdout(contains("omitidos: 1"));

    cli(home_arg)
        .args(["--brain", "demo", "symbols", "hello"])
        .assert()
        .success()
        .stdout(contains("function"))
        .stdout(contains("src/lib.rs"));

    cli(home_arg)
        .args(["--brain", "demo", "files"])
        .assert()
        .success()
        .stdout(contains("src/lib.rs"))
        .stdout(contains("README.md"));

    cli(home_arg)
        .args(["--brain", "demo", "repo", "list", "--json"])
        .assert()
        .success()
        .stdout(contains("demo-repo"));

    cli(home_arg)
        .args(["--brain", "demo", "scan", repo_arg])
        .assert()
        .success()
        .stdout(contains("sin cambios: 2"));

    cli(home_arg)
        .args(["--brain", "demo", "symbols", "hello"])
        .assert()
        .success()
        .stdout(contains("hello"));
}

#[test]
fn builds_code_graph_impact_and_commits() {
    use std::path::Path;
    use std::process::Command as StdCommand;

    fn git(root: &Path, args: &[&str]) {
        let status = StdCommand::new("git")
            .arg("-C")
            .arg(root)
            .args(args)
            .env("GIT_AUTHOR_NAME", "Test")
            .env("GIT_AUTHOR_EMAIL", "test@example.com")
            .env("GIT_COMMITTER_NAME", "Test")
            .env("GIT_COMMITTER_EMAIL", "test@example.com")
            .status()
            .unwrap();
        assert!(status.success(), "git {args:?}");
    }

    let dir = tempdir().unwrap();
    let repository = dir.path().join("repo");
    fs::create_dir_all(repository.join("src")).unwrap();
    fs::create_dir_all(repository.join("tests")).unwrap();
    fs::write(repository.join("src/widget.rs"), "pub fn widget() {}\n").unwrap();
    fs::write(
        repository.join("src/lib.rs"),
        "use crate::widget;\npub fn hello() {}\npub fn caller() { hello(); }\n",
    )
    .unwrap();
    fs::write(
        repository.join("tests/lib.rs"),
        "fn test_hello() { hello(); }\n",
    )
    .unwrap();
    git(&repository, &["init"]);
    git(&repository, &["add", "."]);
    git(&repository, &["commit", "-m", "primer commit"]);

    let home = dir.path().join("data");
    let home_arg = home.to_str().unwrap();
    let repo_arg = repository.to_str().unwrap();
    cli(home_arg)
        .args(["create", "Demo", "--kind", "project"])
        .assert()
        .success();
    cli(home_arg)
        .args(["--brain", "demo", "scan", repo_arg])
        .assert()
        .success();

    cli(home_arg)
        .args(["--brain", "demo", "graph", "code-build"])
        .assert()
        .success()
        .stdout(contains("Code graph:"));
    cli(home_arg)
        .args(["--brain", "demo", "graph", "code-stats", "--json"])
        .assert()
        .success()
        .stdout(contains("\"nodes\""));
    cli(home_arg)
        .args([
            "--brain", "demo", "graph", "impact", "hello", "--depth", "2",
        ])
        .assert()
        .success()
        .stdout(contains("caller"))
        .stdout(contains("tests/lib.rs"));
    cli(home_arg)
        .args(["--brain", "demo", "graph", "dependencies", "src/lib.rs"])
        .assert()
        .success()
        .stdout(contains("src/widget.rs"));

    cli(home_arg)
        .args(["--brain", "demo", "commits", "sync", "--json"])
        .assert()
        .success()
        .stdout(contains("\"commits\": 1"));
    cli(home_arg)
        .args(["--brain", "demo", "commits", "list"])
        .assert()
        .success()
        .stdout(contains("primer commit"));
}
