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
fn wiki_cards_review_and_graph() {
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
            "wiki",
            "create",
            "Arquitectura",
            "--content",
            "Vista general del sistema",
            "--tag",
            "rust",
        ])
        .assert()
        .success()
        .stdout(contains("Wiki creada: arquitectura"));
    cli(home_arg)
        .args(["--brain", "demo", "wiki", "list"])
        .assert()
        .success()
        .stdout(contains("arquitectura"));
    cli(home_arg)
        .args(["--brain", "demo", "wiki", "show", "arquitectura"])
        .assert()
        .success()
        .stdout(contains("Vista general del sistema"));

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
        .success()
        .stdout(contains("production-protection"));
    cli(home_arg)
        .args(["--brain", "demo", "card", "list"])
        .assert()
        .success()
        .stdout(contains("production-protection"));

    cli(home_arg)
        .args([
            "--brain",
            "demo",
            "card",
            "review",
            "production-protection",
            "--by",
            "qoder",
        ])
        .assert()
        .success()
        .stdout(contains("Revisión solicitada"));
    cli(home_arg)
        .args(["--brain", "demo", "review", "list", "--status", "pending"])
        .assert()
        .success()
        .stdout(contains("pending"));

    cli(home_arg)
        .args([
            "--brain",
            "demo",
            "card",
            "approve",
            "production-protection",
            "--by",
            "destroyer",
        ])
        .assert()
        .success()
        .stdout(contains("verified"));
    cli(home_arg)
        .args(["--brain", "demo", "review", "list", "--status", "approved"])
        .assert()
        .success()
        .stdout(contains("approved"));

    cli(home_arg)
        .args([
            "--brain",
            "demo",
            "relate",
            "arquitectura",
            "production-protection",
            "--relation",
            "documents",
        ])
        .assert()
        .success();
    cli(home_arg)
        .args(["--brain", "demo", "graph", "sync"])
        .assert()
        .success()
        .stdout(contains("2 nodos, 1 aristas"));
    cli(home_arg)
        .args([
            "--brain",
            "demo",
            "graph",
            "neighbors",
            "arquitectura",
            "--depth",
            "1",
        ])
        .assert()
        .success()
        .stdout(contains("Production protection"));
    cli(home_arg)
        .args(["--brain", "demo", "graph", "stats", "--json"])
        .assert()
        .success()
        .stdout(contains("\"nodes\": 2"));

    let export_dir = dir.path().join("export");
    cli(home_arg)
        .args(["--brain", "demo", "export", export_dir.to_str().unwrap()])
        .assert()
        .success();
    let markdown =
        fs::read_to_string(export_dir.join("items/card/production-protection.md")).unwrap();
    assert!(markdown.contains("card_type: constraint"));
}
