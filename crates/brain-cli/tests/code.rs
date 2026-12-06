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
