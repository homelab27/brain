use std::fs;

use assert_cmd::Command;
use predicates::str::contains;
use serde_json::json;
use tempfile::tempdir;

fn cli(home: &str) -> Command {
    let mut command = Command::cargo_bin("brain").unwrap();
    command.args(["--home", home]);
    command
}

#[test]
fn installs_detects_and_uninstalls_agent_config() {
    let dir = tempdir().unwrap();
    let root = dir.path().join("project");
    fs::create_dir_all(&root).unwrap();
    let original = json!({"mcpServers": {"other": {"command": "x"}}});
    fs::write(
        root.join(".mcp.json"),
        serde_json::to_string_pretty(&original).unwrap(),
    )
    .unwrap();

    let home = dir.path().join("data");
    let home_arg = home.to_str().unwrap();
    let root_arg = root.to_str().unwrap();
    cli(home_arg)
        .args(["create", "Demo", "--kind", "project"])
        .assert()
        .success();

    cli(home_arg)
        .args(["agents", "list"])
        .assert()
        .success()
        .stdout(contains("claude-code"))
        .stdout(contains("generic"));

    cli(home_arg)
        .args([
            "agents",
            "install",
            "claude-code",
            root_arg,
            "--brain",
            "demo",
            "--instructions",
            "--scope",
            "workspace",
        ])
        .assert()
        .success()
        .stdout(contains("Destino:"));

    let value: serde_json::Value =
        serde_json::from_str(&fs::read_to_string(root.join(".mcp.json")).unwrap()).unwrap();
    assert_eq!(value["mcpServers"]["other"]["command"], "x");
    assert_eq!(value["mcpServers"]["brain"]["args"][0], "--brain");
    assert!(
        fs::read_to_string(root.join("AGENTS.md"))
            .unwrap()
            .contains("brain:begin")
    );
    assert!(home.join("agent-installs.json").is_file());

    cli(home_arg)
        .args(["agents", "detect", root_arg])
        .assert()
        .success()
        .stdout(contains("claude-code"))
        .stdout(contains("instalado"));

    cli(home_arg)
        .args([
            "agents",
            "install",
            "claude-code",
            root_arg,
            "--brain",
            "demo",
            "--hooks",
            "--skills",
            "--scope",
            "workspace",
        ])
        .assert()
        .success()
        .stdout(contains("instalación existente"));

    cli(home_arg)
        .args([
            "agents",
            "install",
            "claude-code",
            root_arg,
            "--brain",
            "demo",
            "--scope",
            "workspace",
        ])
        .assert()
        .failure()
        .stderr(contains("ya está instalado"));

    cli(home_arg)
        .args(["agents", "uninstall", "claude-code", root_arg])
        .assert()
        .success()
        .stdout(contains("Desinstalado"));
    let restored: serde_json::Value =
        serde_json::from_str(&fs::read_to_string(root.join(".mcp.json")).unwrap()).unwrap();
    assert_eq!(restored, original);
    assert!(
        !fs::read_to_string(root.join("AGENTS.md"))
            .unwrap()
            .contains("brain:begin")
    );

    cli(home_arg)
        .args([
            "agents",
            "install",
            "generic",
            "--brain",
            "demo",
            "--scope",
            "workspace",
        ])
        .assert()
        .success()
        .stdout(contains("\"mcpServers\""));
}

#[test]
fn hook_start_emits_each_format() {
    let dir = tempdir().unwrap();
    let home = dir.path().join("data");
    let home_arg = home.to_str().unwrap();
    cli(home_arg)
        .args(["create", "Demo", "--kind", "project"])
        .assert()
        .success();

    cli(home_arg)
        .args(["--brain", "demo", "agents", "hook", "start"])
        .write_stdin("{\"cwd\":\"/tmp/demo\"}")
        .assert()
        .success()
        .stdout(contains("hookSpecificOutput"))
        .stdout(contains("contexto de sesión"));

    cli(home_arg)
        .args([
            "--brain", "demo", "agents", "hook", "start", "--format", "copilot",
        ])
        .write_stdin("{\"cwd\":\"/tmp/demo\",\"source\":\"new\"}")
        .assert()
        .success()
        .stdout(contains("\"additionalContext\""))
        .stdout(contains("contexto de sesión"));

    cli(home_arg)
        .args([
            "--brain", "demo", "agents", "hook", "end", "--format", "copilot",
        ])
        .write_stdin("{}")
        .assert()
        .success()
        .stdout(contains("{}"));
}
