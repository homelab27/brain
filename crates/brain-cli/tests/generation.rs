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
fn agent_generation_flow() {
    let dir = tempdir().unwrap();
    let home = dir.path().join("data");
    let home_arg = home.to_str().unwrap();
    cli(home_arg)
        .args(["create", "Demo", "--kind", "project"])
        .assert()
        .success();

    let config_path = home.join("config.toml");
    let config = fs::read_to_string(&config_path).unwrap();
    fs::write(
        &config_path,
        config.replace("mode = \"disabled\"", "mode = \"agent\""),
    )
    .unwrap();

    cli(home_arg)
        .args(["llm", "status"])
        .assert()
        .success()
        .stdout(contains("Modo: agent"));
    cli(home_arg)
        .args(["llm", "status", "--json"])
        .assert()
        .success()
        .stdout(contains("\"mode\": \"agent\""));

    let output = cli(home_arg)
        .args(["--brain", "demo", "generate", "wiki", "documentar la API"])
        .output()
        .unwrap();
    assert!(output.status.success());
    let stdout = String::from_utf8(output.stdout).unwrap();
    assert!(stdout.contains("awaiting_agent"));
    let job_id = stdout
        .lines()
        .next()
        .unwrap()
        .split_whitespace()
        .nth(1)
        .unwrap()
        .to_string();

    let items_path = dir.path().join("items.json");
    fs::write(
        &items_path,
        r#"[{"kind":"wiki","title":"API guide","summary":"resumen","content":"contenido","tags":["api"]}]"#,
    )
    .unwrap();
    cli(home_arg)
        .args([
            "--brain",
            "demo",
            "generate",
            "submit",
            &job_id,
            "--file",
            items_path.to_str().unwrap(),
        ])
        .assert()
        .success()
        .stdout(contains("estado succeeded"));

    cli(home_arg)
        .args(["--brain", "demo", "item", "list"])
        .assert()
        .success()
        .stdout(contains("api-guide"));
    cli(home_arg)
        .args(["--brain", "demo", "generate", "list"])
        .assert()
        .success()
        .stdout(contains("succeeded"));
}
