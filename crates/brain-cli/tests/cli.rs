use assert_cmd::Command;
use predicates::str::contains;
use tempfile::tempdir;

#[test]
fn init_and_status_work() {
    let dir = tempdir().unwrap();
    let home = dir.path().join("data");
    let home_arg = home.to_str().unwrap();

    Command::cargo_bin("brain")
        .unwrap()
        .args(["--home", home_arg, "init"])
        .assert()
        .success()
        .stdout(contains("schema v1"));

    Command::cargo_bin("brain")
        .unwrap()
        .args(["--home", home_arg, "status"])
        .assert()
        .success()
        .stdout(contains("Schema: v1"))
        .stdout(contains("Brains: 0"));

    assert!(home.join("brain.db").exists());
}
