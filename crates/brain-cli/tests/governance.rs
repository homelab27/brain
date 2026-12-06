use assert_cmd::Command;
use predicates::str::contains;
use tempfile::tempdir;

fn cli(home: &str) -> Command {
    let mut command = Command::cargo_bin("brain").unwrap();
    command.args(["--home", home]);
    command
}

fn merge_proposal_id(home: &str) -> String {
    let output = cli(home)
        .args(["--brain", "demo", "curator", "list", "--status", "proposed"])
        .output()
        .unwrap();
    let stdout = String::from_utf8(output.stdout).unwrap();
    for line in stdout.lines() {
        if line.contains("merge") {
            return line.split_whitespace().next().unwrap().to_string();
        }
    }
    panic!("sin propuesta merge: {stdout}");
}

#[test]
fn doctor_curator_and_audit() {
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
            "contenido duplicado",
            "--title",
            "Dup one",
        ])
        .assert()
        .success();
    cli(home_arg)
        .args([
            "--brain",
            "demo",
            "remember",
            "contenido duplicado",
            "--title",
            "Dup two",
            "--allow-duplicate",
        ])
        .assert()
        .success();
    cli(home_arg)
        .args([
            "--brain",
            "demo",
            "card",
            "create",
            "Critical rule",
            "--card-type",
            "constraint",
            "--priority",
            "critical",
            "--content",
            "regla crítica",
        ])
        .assert()
        .success();
    cli(home_arg)
        .args([
            "--brain",
            "demo",
            "decision",
            "Decision",
            "--rationale",
            "elegimos X",
        ])
        .assert()
        .success();

    cli(home_arg)
        .args(["--brain", "demo", "doctor", "run"])
        .assert()
        .success()
        .stdout(contains("DUPLICATE_KNOWLEDGE"))
        .stdout(contains("UNVERIFIED_CRITICAL"))
        .stdout(contains("MISSING_SOURCE"));
    cli(home_arg)
        .args(["--brain", "demo", "doctor", "latest", "--json"])
        .assert()
        .success()
        .stdout(contains("\"findings\""));

    cli(home_arg)
        .args(["--brain", "demo", "curator", "run"])
        .assert()
        .success()
        .stdout(contains("merge"));

    let merge_id = merge_proposal_id(home_arg);
    cli(home_arg)
        .args(["--brain", "demo", "curator", "apply", &merge_id])
        .assert()
        .success()
        .stdout(contains("aplicada"));
    cli(home_arg)
        .args(["--brain", "demo", "audit", "list"])
        .assert()
        .success()
        .stdout(contains("curator.apply"));

    cli(home_arg)
        .args(["--brain", "demo", "curator", "revert", &merge_id])
        .assert()
        .success()
        .stdout(contains("revertida"));
    cli(home_arg)
        .args(["--brain", "demo", "audit", "list"])
        .assert()
        .success()
        .stdout(contains("curator.revert"));

    cli(home_arg)
        .args(["--brain", "demo", "curator", "run"])
        .assert()
        .success();
    let second_id = merge_proposal_id(home_arg);
    cli(home_arg)
        .args([
            "--brain",
            "demo",
            "curator",
            "reject",
            &second_id,
            "--notes",
            "no aplica",
        ])
        .assert()
        .success()
        .stdout(contains("rechazada"));
    cli(home_arg)
        .args(["--brain", "demo", "audit", "list", "--json"])
        .assert()
        .success()
        .stdout(contains("curator.reject"));
}
