use std::fs;
use std::path::{Path, PathBuf};

use brain_agent::{InstallOptions, detect, find, install, uninstall};
use serde_json::json;
use tempfile::tempdir;

fn home_for(root: &Path) -> PathBuf {
    root.parent().unwrap().join("home")
}

fn options(root: &std::path::Path, instructions: bool, dry_run: bool) -> InstallOptions {
    InstallOptions {
        root: root.to_path_buf(),
        home: home_for(root),
        brain: "demo".into(),
        binary: PathBuf::from("/bin/brain"),
        instructions,
        dry_run,
    }
}

#[test]
fn resolves_aliases_and_pi() {
    assert_eq!(find("coder").unwrap().id, "qoder");
    assert_eq!(find("QWEN").unwrap().id, "qwen-code");
    assert_eq!(find("claude").unwrap().id, "claude-code");
    assert_eq!(find("deepseek").unwrap().id, "dsh");
    assert_eq!(find("pi").unwrap().id, "pi");
    assert_eq!(find("github-copilot").unwrap().id, "copilot");
    assert!(find("desconocido").is_none());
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
        detect(&root, &home_for(&root), &data)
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
        !detect(&root, &home_for(&root), &data)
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

    let home = home_for(&root);
    fs::create_dir_all(home.join(".codex")).unwrap();
    fs::write(home.join(".codex/config.toml"), "model = \"x\"\n").unwrap();
    install("codex", &options(&root, false, false), &data).unwrap();
    let codex: toml::Value =
        toml::from_str(&fs::read_to_string(home.join(".codex/config.toml")).unwrap()).unwrap();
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

    install("copilot", &options(&root, false, false), &data).unwrap();
    let copilot: serde_json::Value =
        serde_json::from_str(&fs::read_to_string(root.join(".github/mcp.json")).unwrap()).unwrap();
    assert_eq!(copilot["mcpServers"]["brain"]["type"], "local");
    assert_eq!(copilot["mcpServers"]["brain"]["tools"][0], "*");
    assert_eq!(copilot["mcpServers"]["brain"]["args"][2], "mcp");
    uninstall("copilot", &root, &data).unwrap();
    assert!(!root.join(".github/mcp.json").exists());

    let generic = install("generic", &options(&root, false, false), &data).unwrap();
    assert!(generic.snippet.unwrap().contains("\"mcpServers\""));
}

#[test]
fn installs_pi_and_dsh() {
    let dir = tempdir().unwrap();
    let root = dir.path().join("project");
    fs::create_dir_all(&root).unwrap();
    let data = dir.path().join("data");
    let home = home_for(&root);

    install("pi", &options(&root, false, false), &data).unwrap();
    let pi: serde_json::Value =
        serde_json::from_str(&fs::read_to_string(root.join(".pi/mcp.json")).unwrap()).unwrap();
    assert_eq!(pi["mcpServers"]["brain"]["args"][2], "mcp");
    assert!(
        detect(&root, &home, &data)
            .unwrap()
            .iter()
            .any(|detection| detection.harness == "pi" && detection.installed)
    );
    uninstall("pi", &root, &data).unwrap();
    assert!(!root.join(".pi/mcp.json").exists());

    let profile = home.join(".dsh/profiles/desktop/cordis.patch.yml");
    fs::create_dir_all(profile.parent().unwrap()).unwrap();
    fs::write(&profile, "- insert:\n    - id: existing\n      name: x\n").unwrap();
    install("dsh", &options(&root, false, false), &data).unwrap();
    let patch = fs::read_to_string(&profile).unwrap();
    assert!(patch.contains("id: existing"));
    assert!(patch.contains("agent-bridge:begin"));
    assert!(patch.contains("serverName: brain"));
    assert!(patch.contains("- --brain"));

    let other = dir.path().join("other");
    fs::create_dir_all(&other).unwrap();
    assert!(install("dsh", &options(&other, false, false), &data).is_err());

    uninstall("dsh", &root, &data).unwrap();
    let patch = fs::read_to_string(&profile).unwrap();
    assert!(patch.contains("id: existing"));
    assert!(!patch.contains("agent-bridge"));
    assert!(!patch.contains("serverName: brain"));
}
