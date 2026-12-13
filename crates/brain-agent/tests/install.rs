use std::fs;
use std::path::{Path, PathBuf};

use brain_agent::{
    EnvPaths, InstallOptions, ScopeChoice, detect, find, install, installed, uninstall,
};
use serde_json::json;
use tempfile::tempdir;

fn env_for(root: &Path) -> EnvPaths {
    let home = root.parent().unwrap().join("home");
    EnvPaths {
        home: home.clone(),
        codex_home: home.join(".codex"),
        dsh_home: home.join(".dsh"),
        dsh_profile: None,
    }
}

fn options(root: &Path, instructions: bool, dry_run: bool) -> InstallOptions {
    InstallOptions {
        root: root.to_path_buf(),
        env: env_for(root),
        brain: "demo".into(),
        binary: PathBuf::from("/bin/brain"),
        instructions,
        dry_run,
        hooks: false,
        skills: false,
        scope: ScopeChoice::Workspace,
    }
}

fn with_scope(root: &Path, scope: ScopeChoice) -> InstallOptions {
    let mut options = options(root, false, false);
    options.scope = scope;
    options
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
    assert!(agents.contains("**BRAIN_SLUG:** demo"));
    assert!(!agents.contains("<slug del proyecto>"));
    assert!(!agents.contains("/Users/"));
    assert!(agents.contains("brain_session_start"));
    assert!(agents.contains("brain_session_summary"));
    assert!(agents.contains("Instrucciones previas"));
    assert!(
        detect(&root, &env_for(&root), &data)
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
        !detect(&root, &env_for(&root), &data)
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

    let home = env_for(&root).home;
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

    let original = json!({"mcpServers": {"other": {"command": "x"}}});
    fs::write(
        root.join(".mcp.json"),
        serde_json::to_string_pretty(&original).unwrap(),
    )
    .unwrap();
    install("copilot", &options(&root, false, false), &data).unwrap();
    let copilot: serde_json::Value =
        serde_json::from_str(&fs::read_to_string(root.join(".mcp.json")).unwrap()).unwrap();
    assert_eq!(copilot["mcpServers"]["other"]["command"], "x");
    assert_eq!(copilot["mcpServers"]["brain"]["type"], "stdio");
    assert_eq!(copilot["mcpServers"]["brain"]["tools"][0], "*");
    assert_eq!(copilot["mcpServers"]["brain"]["args"][2], "mcp");
    uninstall("copilot", &root, &data).unwrap();
    let restored: serde_json::Value =
        serde_json::from_str(&fs::read_to_string(root.join(".mcp.json")).unwrap()).unwrap();
    assert_eq!(restored, original);

    let generic = install("generic", &options(&root, false, false), &data).unwrap();
    assert!(generic.snippet.unwrap().contains("\"mcpServers\""));
}

#[test]
fn installs_hooks_and_skills_with_exact_restore() {
    let dir = tempdir().unwrap();
    let root = dir.path().join("project");
    fs::create_dir_all(root.join(".claude")).unwrap();
    let data = dir.path().join("data");
    let env = env_for(&root);
    let settings = root.join(".claude/settings.json");
    let original = serde_json::to_string_pretty(&json!({
        "permissions": {"allow": ["Bash(git status)"]},
        "hooks": {
            "Stop": [{"hooks": [{"type": "command", "command": "foreign-hook"}]}]
        }
    }))
    .unwrap();
    fs::write(&settings, &original).unwrap();

    let mut dry = options(&root, false, true);
    dry.hooks = true;
    dry.skills = true;
    let report = install("claude-code", &dry, &data).unwrap();
    assert_eq!(fs::read_to_string(&settings).unwrap(), original);
    assert!(!env.home.join(".claude/skills").exists());
    assert!(!root.join(".claude/skills").exists());
    assert!(report.hooks_preview.is_some());
    assert_eq!(report.skills_targets.len(), 2);

    let mut opts = options(&root, false, false);
    opts.hooks = true;
    opts.skills = true;
    install("claude-code", &opts, &data).unwrap();
    let merged: serde_json::Value =
        serde_json::from_str(&fs::read_to_string(&settings).unwrap()).unwrap();
    assert_eq!(merged["permissions"]["allow"][0], "Bash(git status)");
    assert_eq!(
        merged["hooks"]["Stop"][0]["hooks"][0]["command"],
        "foreign-hook"
    );
    let start = merged["hooks"]["SessionStart"][0]["hooks"][0]["command"]
        .as_str()
        .unwrap();
    assert!(start.contains("agents hook start"));
    assert!(start.contains("--brain 'demo'"));
    let end = merged["hooks"]["Stop"][1]["hooks"][0]["command"]
        .as_str()
        .unwrap();
    assert!(end.contains("agents hook end"));

    let skill = root.join(".claude/skills/brain-retomar/SKILL.md");
    assert!(
        fs::read_to_string(&skill)
            .unwrap()
            .contains("name: brain-retomar")
    );
    let state = installed(&data).unwrap();
    let claude = state
        .iter()
        .find(|state| state.harness == "claude-code")
        .unwrap();
    assert!(claude.hooks && claude.skills);
    assert!(
        detect(&root, &env, &data)
            .unwrap()
            .iter()
            .any(|detection| detection.harness == "claude-code"
                && detection.hooks_installed
                && detection.skills_installed)
    );

    uninstall("claude-code", &root, &data).unwrap();
    assert_eq!(fs::read_to_string(&settings).unwrap(), original);
    assert!(!skill.exists());
    assert!(!root.join(".claude/skills/brain-retomar").exists());
}

#[test]
fn codex_global_hooks_and_skills() {
    let dir = tempdir().unwrap();
    let root = dir.path().join("project");
    fs::create_dir_all(&root).unwrap();
    let data = dir.path().join("data");
    let env = env_for(&root);
    fs::create_dir_all(&env.codex_home).unwrap();
    fs::write(env.codex_home.join("config.toml"), "model = \"x\"\n").unwrap();

    let mut opts = options(&root, false, false);
    opts.hooks = true;
    opts.skills = true;
    let report = install("codex", &opts, &data).unwrap();
    assert!(
        report
            .actions
            .iter()
            .any(|action| action.contains("skills no admiten alcance workspace"))
    );
    let hooks: serde_json::Value =
        serde_json::from_str(&fs::read_to_string(env.codex_home.join("hooks.json")).unwrap())
            .unwrap();
    assert!(
        hooks["hooks"]["SessionStart"][0]["hooks"][0]["command"]
            .as_str()
            .unwrap()
            .contains("agents hook start")
    );
    assert!(env.codex_home.join("skills/brain-cerrar/SKILL.md").exists());

    uninstall("codex", &root, &data).unwrap();
    assert!(!env.codex_home.join("hooks.json").exists());
    assert!(!env.codex_home.join("skills/brain-cerrar").exists());
    let config = fs::read_to_string(env.codex_home.join("config.toml")).unwrap();
    assert_eq!(config, "model = \"x\"\n");
}

#[test]
fn copilot_project_hooks_and_skills() {
    let dir = tempdir().unwrap();
    let root = dir.path().join("project");
    fs::create_dir_all(&root).unwrap();
    let data = dir.path().join("data");
    let env = env_for(&root);

    let mut opts = options(&root, false, false);
    opts.hooks = true;
    opts.skills = true;
    install("copilot", &opts, &data).unwrap();

    let hooks: serde_json::Value =
        serde_json::from_str(&fs::read_to_string(root.join(".github/hooks/brain.json")).unwrap())
            .unwrap();
    assert_eq!(hooks["version"], 1);
    let command = hooks["hooks"]["sessionStart"][0]["command"]
        .as_str()
        .unwrap();
    assert!(command.contains("agents hook start --format copilot"));
    assert_eq!(hooks["hooks"]["sessionStart"][0]["timeoutSec"], 20);
    assert!(root.join(".github/skills/brain-retomar/SKILL.md").exists());
    assert!(!env.home.join(".claude/skills").exists());
    assert!(!root.join(".claude/skills").exists());
    assert!(
        detect(&root, &env, &data)
            .unwrap()
            .iter()
            .any(|detection| detection.harness == "copilot"
                && detection.hooks_installed
                && detection.skills_installed)
    );

    uninstall("copilot", &root, &data).unwrap();
    assert!(!root.join(".github/hooks/brain.json").exists());
    assert!(!root.join(".github/skills/brain-retomar").exists());
    assert!(!root.join(".mcp.json").exists());
}

#[test]
fn pi_and_opencode_modules_and_skills() {
    let dir = tempdir().unwrap();
    let root = dir.path().join("project");
    fs::create_dir_all(&root).unwrap();
    let data = dir.path().join("data");
    let env = env_for(&root);

    let mut opts = options(&root, false, true);
    opts.hooks = true;
    opts.skills = true;
    let dry = install("pi", &opts, &data).unwrap();
    assert!(!root.join(".pi/extensions/brain.js").exists());
    assert!(dry.hooks_preview.unwrap().contains("before_agent_start"));
    assert_eq!(dry.skills_targets.len(), 2);

    let mut opts = options(&root, false, false);
    opts.hooks = true;
    opts.skills = true;
    install("pi", &opts, &data).unwrap();
    let source = fs::read_to_string(root.join(".pi/extensions/brain.js")).unwrap();
    assert!(source.contains("agent-bridge:brain"));
    assert!(source.contains("agents\", \"hook\", \"start\""));
    assert!(root.join(".pi/skills/brain-retomar/SKILL.md").exists());
    uninstall("pi", &root, &data).unwrap();
    assert!(!root.join(".pi/extensions/brain.js").exists());
    assert!(!root.join(".pi/skills/brain-retomar").exists());

    install("opencode", &opts, &data).unwrap();
    let source = fs::read_to_string(root.join(".opencode/plugins/brain.js")).unwrap();
    assert!(source.contains("ctx.session.hook(\"context\""));
    assert!(source.contains("id: \"brain\""));
    assert!(root.join(".opencode/skills/brain-cerrar/SKILL.md").exists());
    assert!(
        detect(&root, &env, &data)
            .unwrap()
            .iter()
            .any(|detection| detection.harness == "opencode"
                && detection.hooks_installed
                && detection.skills_installed)
    );
    uninstall("opencode", &root, &data).unwrap();
    assert!(!root.join(".opencode/plugins/brain.js").exists());
    assert!(!root.join(".opencode/skills/brain-cerrar").exists());
}

#[test]
fn refuses_foreign_extension_file() {
    let dir = tempdir().unwrap();
    let root = dir.path().join("project");
    fs::create_dir_all(root.join(".pi/extensions")).unwrap();
    let data = dir.path().join("data");
    fs::write(root.join(".pi/extensions/brain.js"), "// mío\n").unwrap();

    let mut opts = options(&root, false, false);
    opts.hooks = true;
    let error = install("pi", &opts, &data).unwrap_err().to_string();
    assert!(error.contains("no lo gestiona Brain"));
    assert_eq!(
        fs::read_to_string(root.join(".pi/extensions/brain.js")).unwrap(),
        "// mío\n"
    );
}

#[test]
fn installs_pi_and_dsh() {
    let dir = tempdir().unwrap();
    let root = dir.path().join("project");
    fs::create_dir_all(&root).unwrap();
    let data = dir.path().join("data");
    let env = env_for(&root);

    install("pi", &options(&root, false, false), &data).unwrap();
    let pi: serde_json::Value =
        serde_json::from_str(&fs::read_to_string(root.join(".pi/mcp.json")).unwrap()).unwrap();
    assert_eq!(pi["mcpServers"]["brain"]["args"][2], "mcp");
    assert!(
        detect(&root, &env, &data)
            .unwrap()
            .iter()
            .any(|detection| detection.harness == "pi" && detection.installed)
    );
    uninstall("pi", &root, &data).unwrap();
    assert!(!root.join(".pi/mcp.json").exists());

    let profile = env.dsh_home.join("profiles/desktop/cordis.patch.yml");
    fs::create_dir_all(profile.parent().unwrap()).unwrap();
    fs::write(&profile, "- insert:\n    - id: existing\n      name: x\n").unwrap();
    let mut opts = options(&root, false, false);
    opts.hooks = true;
    opts.skills = true;
    let report = install("dsh", &opts, &data).unwrap();
    assert!(
        report
            .actions
            .iter()
            .any(|action| action.contains("hooks no soportados"))
    );
    let patch = fs::read_to_string(&profile).unwrap();
    assert!(patch.contains("id: existing"));
    assert!(patch.contains("agent-bridge:begin"));
    assert!(patch.contains("serverName: brain"));
    assert!(patch.contains("- --brain"));
    assert!(env.dsh_home.join("skills/brain-retomar/SKILL.md").exists());

    let other = dir.path().join("other");
    fs::create_dir_all(&other).unwrap();
    assert!(install("dsh", &options(&other, false, false), &data).is_err());

    uninstall("dsh", &root, &data).unwrap();
    let patch = fs::read_to_string(&profile).unwrap();
    assert!(patch.contains("id: existing"));
    assert!(!patch.contains("agent-bridge"));
    assert!(!patch.contains("serverName: brain"));
    assert!(!env.dsh_home.join("skills/brain-retomar").exists());
}

#[test]
fn global_scope_uses_user_paths() {
    let dir = tempdir().unwrap();
    let root = dir.path().join("project");
    fs::create_dir_all(&root).unwrap();
    let data = dir.path().join("data");
    let env = env_for(&root);

    let mut opts = with_scope(&root, ScopeChoice::Global);
    opts.hooks = true;
    opts.skills = true;
    install("claude-code", &opts, &data).unwrap();
    assert!(env.home.join(".claude/settings.json").exists());
    assert!(
        env.home
            .join(".claude/skills/brain-retomar/SKILL.md")
            .exists()
    );
    assert!(!root.join(".claude/settings.json").exists());
    assert!(!root.join(".claude/skills").exists());

    uninstall("claude-code", &root, &data).unwrap();
    assert!(!env.home.join(".claude/skills/brain-retomar").exists());

    install("qoder", &opts, &data).unwrap();
    assert!(
        env.home
            .join(".agents/skills/brain-cerrar/SKILL.md")
            .exists()
    );
    assert!(env.home.join(".qoder/settings.json").exists());
    assert!(!root.join(".agents/skills").exists());
}

#[test]
fn workspace_scope_paths() {
    let dir = tempdir().unwrap();
    let root = dir.path().join("project");
    fs::create_dir_all(&root).unwrap();
    let data = dir.path().join("data");

    let mut opts = options(&root, false, false);
    opts.hooks = true;
    opts.skills = true;
    install("qoder", &opts, &data).unwrap();
    assert!(root.join(".qoder/settings.json").exists());
    assert!(root.join(".agents/skills/brain-retomar/SKILL.md").exists());

    install("qwen-code", &opts, &data).unwrap();
    assert!(root.join(".qwen/settings.json").exists());
    assert!(root.join(".qwen/skills/brain-cerrar/SKILL.md").exists());
}

#[test]
fn extends_existing_install_without_touching_mcp() {
    let dir = tempdir().unwrap();
    let root = dir.path().join("project");
    fs::create_dir_all(&root).unwrap();
    let data = dir.path().join("data");

    install("claude-code", &options(&root, false, false), &data).unwrap();
    let mcp = fs::read_to_string(root.join(".mcp.json")).unwrap();

    let mut opts = options(&root, false, false);
    opts.hooks = true;
    opts.skills = true;
    let report = install("claude-code", &opts, &data).unwrap();
    assert!(
        report
            .actions
            .iter()
            .any(|action| action.contains("instalación existente"))
    );
    assert_eq!(fs::read_to_string(root.join(".mcp.json")).unwrap(), mcp);
    assert!(root.join(".claude/settings.json").exists());
    assert!(root.join(".claude/skills/brain-retomar/SKILL.md").exists());
    assert!(
        installed(&data)
            .unwrap()
            .iter()
            .any(|state| state.harness == "claude-code" && state.hooks && state.skills)
    );

    let error = install("claude-code", &opts, &data)
        .unwrap_err()
        .to_string();
    assert!(error.contains("al día"));

    uninstall("claude-code", &root, &data).unwrap();
    assert!(!root.join(".mcp.json").exists());
    assert!(!root.join(".claude/settings.json").exists());
    assert!(!root.join(".claude/skills/brain-retomar").exists());
}

#[test]
fn uninstall_preserves_mcp_edits_made_after_install() {
    let dir = tempdir().unwrap();
    let root = dir.path().join("project");
    fs::create_dir_all(&root).unwrap();
    let data = dir.path().join("data");
    fs::write(root.join(".mcp.json"), "{}\n").unwrap();

    install("claude-code", &options(&root, false, false), &data).unwrap();
    let mut value: serde_json::Value =
        serde_json::from_str(&fs::read_to_string(root.join(".mcp.json")).unwrap()).unwrap();
    value["mcpServers"]["added-later"] = json!({"command": "server"});
    fs::write(
        root.join(".mcp.json"),
        serde_json::to_string_pretty(&value).unwrap(),
    )
    .unwrap();

    uninstall("claude-code", &root, &data).unwrap();
    let after: serde_json::Value =
        serde_json::from_str(&fs::read_to_string(root.join(".mcp.json")).unwrap()).unwrap();
    assert!(after["mcpServers"].get("brain").is_none());
    assert_eq!(after["mcpServers"]["added-later"]["command"], "server");
}

#[test]
fn uninstall_preserves_hook_edits_made_after_install() {
    let dir = tempdir().unwrap();
    let root = dir.path().join("project");
    fs::create_dir_all(root.join(".claude")).unwrap();
    let data = dir.path().join("data");
    let settings = root.join(".claude/settings.json");
    fs::write(&settings, "{}\n").unwrap();

    let mut opts = options(&root, false, false);
    opts.hooks = true;
    install("claude-code", &opts, &data).unwrap();
    let mut value: serde_json::Value =
        serde_json::from_str(&fs::read_to_string(&settings).unwrap()).unwrap();
    value["hooks"]["Stop"]
        .as_array_mut()
        .unwrap()
        .push(json!({"hooks": [{"type": "command", "command": "added-later"}]}));
    fs::write(&settings, serde_json::to_string_pretty(&value).unwrap()).unwrap();

    uninstall("claude-code", &root, &data).unwrap();
    let after = fs::read_to_string(&settings).unwrap();
    assert!(!after.contains("agents hook start"));
    assert!(!after.contains("agents hook end"));
    assert!(after.contains("added-later"));
}

#[test]
fn uninstall_preserves_edited_pi_module() {
    let dir = tempdir().unwrap();
    let root = dir.path().join("project");
    fs::create_dir_all(&root).unwrap();
    let data = dir.path().join("data");
    let mut opts = options(&root, false, false);
    opts.hooks = true;
    install("pi", &opts, &data).unwrap();
    let module = root.join(".pi/extensions/brain.js");
    let mut edited = fs::read_to_string(&module).unwrap();
    edited.push_str("\n// edición local\n");
    fs::write(&module, &edited).unwrap();

    let actions = uninstall("pi", &root, &data).unwrap();
    assert!(actions.iter().any(|action| action.contains("conservado")));
    assert!(
        fs::read_to_string(&module)
            .unwrap()
            .contains("edición local")
    );

    install("pi", &opts, &data).unwrap();
    uninstall("pi", &root, &data).unwrap();
    assert!(!module.exists());
}

#[test]
fn uninstall_rolls_back_when_a_file_fails() {
    let dir = tempdir().unwrap();
    let root = dir.path().join("project");
    fs::create_dir_all(&root).unwrap();
    let data = dir.path().join("data");
    let mut opts = options(&root, false, false);
    opts.hooks = true;
    install("claude-code", &opts, &data).unwrap();
    let mcp_path = root.join(".mcp.json");
    let installed_mcp = fs::read_to_string(&mcp_path).unwrap();
    assert!(installed_mcp.contains("\"brain\""));

    fs::write(root.join(".claude/settings.json"), "{ no es json").unwrap();
    let error = uninstall("claude-code", &root, &data)
        .unwrap_err()
        .to_string();
    assert!(error.contains("desinstalación revertida"));
    assert_eq!(fs::read_to_string(&mcp_path).unwrap(), installed_mcp);
    assert!(
        installed(&data)
            .unwrap()
            .iter()
            .any(|state| state.harness == "claude-code" && state.hooks)
    );
}
