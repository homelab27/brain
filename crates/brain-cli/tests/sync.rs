use std::fs;
use std::path::Path;
use std::process::Command as StdCommand;

use assert_cmd::Command;
use predicates::str::contains;
use tempfile::tempdir;

fn cli(home: &str) -> Command {
    let mut command = Command::cargo_bin("brain").unwrap();
    command.args(["--home", home]);
    command
}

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

#[test]
fn sync_watch_daemon_and_jobs() {
    let dir = tempdir().unwrap();
    let repository = dir.path().join("repo");
    fs::create_dir_all(repository.join("src")).unwrap();
    fs::write(repository.join("src/lib.rs"), "pub fn hello() {}\n").unwrap();
    fs::write(repository.join("README.md"), "# Demo\n").unwrap();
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
        .args(["--brain", "demo", "sync", repo_arg])
        .assert()
        .success()
        .stdout(contains("2 cambios"))
        .stdout(contains("0 sin cambios"))
        .stdout(contains("1 commits"));

    fs::write(
        repository.join("src/lib.rs"),
        "pub fn hello() {}\npub fn extra() {}\n",
    )
    .unwrap();
    git(&repository, &["add", "."]);
    git(&repository, &["commit", "-m", "segundo commit"]);
    cli(home_arg)
        .args(["--brain", "demo", "sync", repo_arg])
        .assert()
        .success()
        .stdout(contains("1 cambios"))
        .stdout(contains("1 sin cambios"))
        .stdout(contains("2 commits"));

    fs::remove_file(repository.join("README.md")).unwrap();
    git(&repository, &["add", "."]);
    git(&repository, &["commit", "-m", "tercer commit"]);
    cli(home_arg)
        .args(["--brain", "demo", "sync", repo_arg])
        .assert()
        .success()
        .stdout(contains("1 eliminados"))
        .stdout(contains("1 sin cambios"));

    cli(home_arg)
        .args(["--brain", "demo", "sync", repo_arg])
        .assert()
        .success()
        .stdout(contains("0 cambios"))
        .stdout(contains("0 eliminados"))
        .stdout(contains("0 commits"));

    cli(home_arg)
        .args(["--brain", "demo", "watch", repo_arg, "--once"])
        .assert()
        .success()
        .stdout(contains("Sync repo:"));
    cli(home_arg)
        .args(["--brain", "demo", "daemon", "--once"])
        .assert()
        .success()
        .stdout(contains("Sync repo:"));

    cli(home_arg)
        .args(["--brain", "demo", "jobs", "list"])
        .assert()
        .success()
        .stdout(contains("git_sync"))
        .stdout(contains("succeeded"));
}
