use assert_cmd::Command;
use predicates::str::contains;
use tempfile::tempdir;

fn cli(home: &str) -> Command {
    let mut command = Command::cargo_bin("brain").unwrap();
    command.args(["--home", home]);
    command
}

#[test]
fn builds_lists_shows_and_deletes_context_packs() {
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
            "card",
            "create",
            "Production protection",
            "--card-type",
            "constraint",
            "--priority",
            "critical",
            "--content",
            "Never delete production data",
        ])
        .assert()
        .success();
    cli(home_arg)
        .args(["--brain", "demo", "card", "review", "production-protection"])
        .assert()
        .success();
    cli(home_arg)
        .args([
            "--brain",
            "demo",
            "card",
            "approve",
            "production-protection",
        ])
        .assert()
        .success();
    cli(home_arg)
        .args([
            "--brain",
            "demo",
            "remember",
            "Run the migration before production",
            "--title",
            "Migration process",
        ])
        .assert()
        .success();

    cli(home_arg)
        .args([
            "--brain",
            "demo",
            "context",
            "build",
            "migration production",
            "--budget",
            "6k",
            "--no-code",
        ])
        .assert()
        .success()
        .stdout(contains("Restricciones: 1"))
        .stdout(contains("Production protection"))
        .stdout(contains("Migration process"))
        .stdout(contains("tokens"));

    cli(home_arg)
        .args(["--brain", "demo", "context", "list"])
        .assert()
        .success()
        .stdout(contains("migration production"));

    let output = cli(home_arg)
        .args(["--brain", "demo", "context", "list"])
        .output()
        .unwrap();
    let stdout = String::from_utf8(output.stdout).unwrap();
    let pack_id = stdout.split_whitespace().next().unwrap().to_string();

    cli(home_arg)
        .args(["--brain", "demo", "context", "show", &pack_id])
        .assert()
        .success()
        .stdout(contains("Context Pack"))
        .stdout(contains("Production protection"));

    cli(home_arg)
        .args(["--brain", "demo", "context", "delete", &pack_id])
        .assert()
        .failure()
        .stderr(contains("--yes"));
    cli(home_arg)
        .args(["--brain", "demo", "context", "delete", &pack_id, "--yes"])
        .assert()
        .success();
    cli(home_arg)
        .args(["--brain", "demo", "context", "list"])
        .assert()
        .success()
        .stdout(contains("No hay context packs"));
}
