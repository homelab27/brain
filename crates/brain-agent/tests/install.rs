use std::fs;
use std::path::PathBuf;

use brain_agent::{InstallOptions, detect, install, uninstall};
use serde_json::json;
use tempfile::tempdir;

fn options(root: &std::path::Path, instructions: bool, dry_run: bool) -> InstallOptions {
    InstallOptions {
        root: root.to_path_buf(),
        brain: "demo".into(),
        binary: PathBuf::from("/bin/brain"),
        instructions,
        dry_run,
    }
}

#[test]
fn installs_and_uninstalls_json_with_backup() {
    let dir = tempdir().unwrap();
    let root = dir.path().join("project");
    fs::create_dir_all(&root).unwrap();
    let data = dir.path().join("data");
    let original = json!({"mcpServers": {"other": {"command": "x"}}});
    fs::write(
        root.join(".mcp.json"),
        serde_json::to_string_pretty(&original).unwrap(),
    )
    .unwrap();
    fs::write(root.join("AGENTS.md"), "Instrucciones previas\n").unwrap();

    let report = install("claude-code", &options(&root, true, false), &data).unwrap();
    assert!(report.backup.is_some());
    let value: serde_json::Value =
        serde_json::from_str(&fs::read_to_string(root.join(".mcp.json")).unwrap()).unwrap();
    assert_eq!(value["mcpServers"]["other"]["command"], "x");
    assert_eq!(value["mcpServers"]["brain"]["command"], "/bin/brain");
    assert_eq!(value["mcpServers"]["brain"]["args"][0], "--brain");
    let agents = fs::read_to_string(root.join("AGENTS.md")).unwrap();
    assert!(agents.contains("brain:begin"));
    assert!(agents.contains("Instrucciones previas"));
    assert!(
        detect(&root, &data)
            .unwrap()
            .iter()
            .any(|detection| detection.harness == "claude-code" && detection.installed)
    );

    let actions = uninstall("claude-code", &root, &data).unwrap();
    assert!(!actions.is_empty());
    let restored: serde_json::Value =
        serde_json::from_str(&fs::read_to_string(root.join(".mcp.json")).unwrap()).unwrap();
    assert_eq!(restored, original);
    let agents = fs::read_to_string(root.join("AGENTS.md")).unwrap();
    assert!(!agents.contains("brain:begin"));
    assert!(agents.contains("Instrucciones previas"));
    assert!(
        !detect(&root, &data)
            .unwrap()
            .iter()
            .any(|detection| detection.installed)
    );
}

#[test]
fn dry_run_and_toml_and_opencode() {
    let dir = tempdir().unwrap();
    let root = dir.path().join("project");
    fs::create_dir_all(&root).unwrap();
    let data = dir.path().join("data");

    let report = install("cursor", &options(&root, false, true), &data).unwrap();
    assert!(!root.join(".cursor/mcp.json").exists());
    assert!(report.target.is_some());

    fs::create_dir_all(root.join(".codex")).unwrap();
    fs::write(root.join(".codex/config.toml"), "model = \"x\"\n").unwrap();
    install("codex", &options(&root, false, false), &data).unwrap();
    let codex: toml::Value =
        toml::from_str(&fs::read_to_string(root.join(".codex/config.toml")).unwrap()).unwrap();
    assert_eq!(codex["model"].as_str(), Some("x"));
    assert_eq!(
        codex["mcp_servers"]["brain"]["command"].as_str(),
        Some("/bin/brain")
    );
    uninstall("codex", &root, &data).unwrap();

    install("opencode", &options(&root, false, false), &data).unwrap();
    let opencode: serde_json::Value =
        serde_json::from_str(&fs::read_to_string(root.join("opencode.json")).unwrap()).unwrap();
    assert_eq!(opencode["mcp"]["brain"]["type"], "local");
    assert_eq!(opencode["mcp"]["brain"]["enabled"], true);

    let generic = install("generic", &options(&root, false, false), &data).unwrap();
    assert!(generic.snippet.unwrap().contains("\"mcpServers\""));
}
