use std::io::Write;
use std::process::{Command, Stdio};

use serde_json::{Value, json};
use tempfile::tempdir;

fn brain(home: &std::path::Path, args: &[&str]) -> std::process::Output {
    Command::new(env!("CARGO_BIN_EXE_brain"))
        .arg("--home")
        .arg(home)
        .args(args)
        .output()
        .expect("ejecutar brain")
}

fn brain_stdin(home: &std::path::Path, args: &[&str], input: &str) -> std::process::Output {
    let mut child = Command::new(env!("CARGO_BIN_EXE_brain"))
        .arg("--home")
        .arg(home)
        .args(args)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .expect("ejecutar brain");
    child
        .stdin
        .take()
        .unwrap()
        .write_all(input.as_bytes())
        .unwrap();
    child.wait_with_output().expect("esperar brain")
}

fn assert_ok(output: &std::process::Output) {
    assert!(
        output.status.success(),
        "brain falló:\nstdout: {}\nstderr: {}",
        String::from_utf8_lossy(&output.stdout),
        String::from_utf8_lossy(&output.stderr)
    );
}

fn setup() -> (tempfile::TempDir, std::path::PathBuf) {
    let dir = tempdir().unwrap();
    let home = dir.path().join("brain-home");
    let init = brain(&home, &["init"]);
    assert_ok(&init);
    let create = brain(
        &home,
        &[
            "create",
            "Homelab",
            "--slug",
            "homelab",
            "--kind",
            "infrastructure",
            "--no-git",
        ],
    );
    assert_ok(&create);
    (dir, home)
}

#[test]
fn flujo_basico_markdown() {
    let (_dir, home) = setup();
    let remember = brain(
        &home,
        &[
            "--brain",
            "homelab",
            "remember",
            "FTS5 permite BM25 en local",
            "--title",
            "FTS5",
            "--tag",
            "sqlite",
        ],
    );
    assert_ok(&remember);
    let id = String::from_utf8_lossy(&remember.stdout).trim().to_string();
    assert_eq!(id, "fts5");

    let decision = brain(
        &home,
        &[
            "--brain",
            "homelab",
            "decision",
            "Usar markdown como verdad",
            "--rationale",
            "El agente lo lee sin integración",
            "--alternative",
            "SQLite canónico",
            "--consequences",
            "Historial con git",
        ],
    );
    assert_ok(&decision);

    // Los ficheros son la fuente de verdad.
    let page = home.join("brains/homelab/wiki/pages/fts5.md");
    assert!(page.is_file());
    let text = std::fs::read_to_string(&page).unwrap();
    assert!(text.contains("type: memory"));
    assert!(text.contains("sqlite"));

    let get = brain(&home, &["--brain", "homelab", "get", "fts5"]);
    assert_ok(&get);
    assert!(String::from_utf8_lossy(&get.stdout).contains("FTS5 permite BM25 en local"));

    let search = brain(&home, &["--brain", "homelab", "search", "BM25", "--json"]);
    assert_ok(&search);
    let hits: Value = serde_json::from_slice(&search.stdout).unwrap();
    assert_eq!(hits.as_array().unwrap().len(), 1);
    assert_eq!(hits[0]["id"], "fts5");

    // El índice derivado se borra y se reconstruye.
    let _ = std::fs::remove_dir_all(home.join("brains/homelab/.brain"));
    let search = brain(
        &home,
        &["--brain", "homelab", "search", "integración", "--json"],
    );
    assert_ok(&search);
    let hits: Value = serde_json::from_slice(&search.stdout).unwrap();
    assert_eq!(hits.as_array().unwrap().len(), 1);
    let search = brain(
        &home,
        &[
            "--brain",
            "homelab",
            "search",
            "integración",
            "--kind",
            "memory",
            "--json",
        ],
    );
    assert_ok(&search);
    let hits: Value = serde_json::from_slice(&search.stdout).unwrap();
    assert_eq!(hits.as_array().unwrap().len(), 0);

    let items = brain(&home, &["--brain", "homelab", "items", "--json"]);
    assert_ok(&items);
    let pages: Value = serde_json::from_slice(&items.stdout).unwrap();
    assert_eq!(pages.as_array().unwrap().len(), 2);

    let doctor = brain(&home, &["--brain", "homelab", "doctor"]);
    assert_ok(&doctor);

    let context = brain(&home, &["--brain", "homelab", "context", "--budget", "500"]);
    assert_ok(&context);
    let text = String::from_utf8_lossy(&context.stdout);
    assert!(text.chars().count() <= 2200);
    assert!(text.contains("Índice"));
}

#[test]
fn sesiones_y_hook() {
    let (_dir, home) = setup();
    let start = brain(
        &home,
        &["--brain", "homelab", "session", "start", "migrar storage"],
    );
    assert_ok(&start);
    let id = String::from_utf8_lossy(&start.stdout).trim().to_string();
    let summary = brain(
        &home,
        &[
            "--brain",
            "homelab",
            "session",
            "summary",
            "--done",
            "pruebas en verde",
            "--pending",
            "release",
            "--close",
        ],
    );
    assert_ok(&summary);
    assert_eq!(String::from_utf8_lossy(&summary.stdout).trim(), id);
    let page = std::fs::read_to_string(home.join(format!("brains/homelab/wiki/sessions/{id}.md")))
        .unwrap();
    assert!(page.contains("pruebas en verde"));
    assert!(page.contains("status: archived"));

    let hook = brain(
        &home,
        &["--brain", "homelab", "hook", "start", "--budget", "500"],
    );
    assert_ok(&hook);
    let payload: Value = serde_json::from_slice(&hook.stdout).unwrap();
    let context = payload["hookSpecificOutput"]["additionalContext"]
        .as_str()
        .unwrap();
    assert!(context.contains("Homelab"));
    assert!(context.chars().count() <= 2200);
}

#[test]
fn hook_stop_bloquea_una_vez_si_la_sesion_tiene_sustancia_sin_escritura() {
    let (dir, home) = setup();
    let transcript = dir.path().join("transcript.jsonl");
    let short = dir.path().join("short.jsonl");
    let lines = |assistant: &[Value]| {
        assistant
            .iter()
            .map(Value::to_string)
            .collect::<Vec<_>>()
            .join("\n")
            + "\n"
    };
    let message = |id: &str, content: Value| json!({"type": "assistant", "message": {"id": id, "role": "assistant", "content": [content]}});
    std::fs::write(
        &transcript,
        lines(&[
            message("m1", json!({"type": "text", "text": "leo"})),
            message(
                "m2",
                json!({"type": "tool_use", "id": "t1", "name": "Read", "input": {"file_path": "/tmp/x"}}),
            ),
            message("m3", json!({"type": "text", "text": "listo"})),
        ]),
    )
    .unwrap();
    std::fs::write(
        &short,
        lines(&[message("s1", json!({"type": "text", "text": "hola"}))]),
    )
    .unwrap();

    let stop = |path: &std::path::Path, active: bool| {
        let payload = json!({
            "session_id": "s1",
            "transcript_path": path,
            "stop_hook_active": active,
            "cwd": home
        });
        let output = brain_stdin(
            &home,
            &["--brain", "homelab", "hook", "stop"],
            &payload.to_string(),
        );
        assert_ok(&output);
        serde_json::from_slice::<Value>(&output.stdout).unwrap()
    };

    let output = stop(&short, false);
    assert!(output.get("decision").is_none());
    let output = stop(&transcript, false);
    assert_eq!(output["decision"], "block");
    assert!(
        output["reason"]
            .as_str()
            .unwrap()
            .contains("nada que guardar")
    );
    assert!(stop(&transcript, true).get("decision").is_none());

    let no_write = dir.path().join("no-write.jsonl");
    std::fs::write(
        &no_write,
        lines(&[
            message(
                "n1",
                json!({
                    "type": "tool_use",
                    "id": "t1",
                    "name": "Bash",
                    "input": {"command": "brain --brain homelab search decision"}
                }),
            ),
            message(
                "n2",
                json!({
                    "type": "tool_use",
                    "id": "t2",
                    "name": "Bash",
                    "input": {"command": "brain --brain homelab items --kind decision"}
                }),
            ),
            message("n3", json!({"type": "text", "text": "fin"})),
        ]),
    )
    .unwrap();
    assert_eq!(stop(&no_write, false)["decision"], "block");

    let written = dir.path().join("written.jsonl");
    std::fs::write(
        &written,
        lines(&[
            message("m1", json!({"type": "text", "text": "leo"})),
            message(
                "m2",
                json!({
                    "type": "tool_use",
                    "id": "t1",
                    "name": "mcp__plugin_brain_brain__brain_remember",
                    "input": {"text": "dato"}
                }),
            ),
            message("m3", json!({"type": "text", "text": "guardado"})),
        ]),
    )
    .unwrap();
    assert!(stop(&written, false).get("decision").is_none());

    let bash_write = dir.path().join("bash-write.jsonl");
    std::fs::write(
        &bash_write,
        lines(&[
            message("b1", json!({"type": "text", "text": "leo"})),
            message(
                "b2",
                json!({
                    "type": "tool_use",
                    "id": "t1",
                    "name": "Bash",
                    "input": {"command": "cd /tmp && brain --brain homelab session summary --done x"}
                }),
            ),
            message("b3", json!({"type": "text", "text": "cerrado"})),
        ]),
    )
    .unwrap();
    assert!(stop(&bash_write, false).get("decision").is_none());
}

#[test]
fn hook_stop_entiende_transcript_codex() {
    let (dir, home) = setup();
    let assistant = |id: &str| {
        json!({
            "type": "response_item",
            "payload": {
                "type": "message",
                "id": id,
                "role": "assistant",
                "content": [{"type": "output_text", "text": "hola"}]
            }
        })
    };
    let call = |id: &str, name: &str, input: &str| {
        json!({
            "type": "response_item",
            "payload": {"type": "custom_tool_call", "id": id, "name": name, "input": input}
        })
    };
    let write = |name: &str, lines: &[Value]| {
        let path = dir.path().join(name);
        let body = lines
            .iter()
            .map(Value::to_string)
            .collect::<Vec<_>>()
            .join("\n")
            + "\n";
        std::fs::write(&path, body).unwrap();
        path
    };
    let stop = |path: &std::path::Path| {
        let payload = json!({
            "session_id": "c1",
            "transcript_path": path,
            "stop_hook_active": false,
            "cwd": home
        });
        let output = brain_stdin(
            &home,
            &["--brain", "homelab", "hook", "stop"],
            &payload.to_string(),
        );
        assert_ok(&output);
        serde_json::from_slice::<Value>(&output.stdout).unwrap()
    };

    let plain = write(
        "codex-plain.jsonl",
        &[
            assistant("m1"),
            call("t1", "exec", "text(await tools.exec_command({cmd:\"ls\"}))"),
            assistant("m2"),
        ],
    );
    assert_eq!(stop(&plain)["decision"], "block");

    let written = write(
        "codex-written.jsonl",
        &[
            assistant("m1"),
            call(
                "t1",
                "exec",
                "text(await tools.mcp__brain__brain_remember({text:\"dato\"}))",
            ),
            assistant("m2"),
        ],
    );
    assert!(stop(&written).get("decision").is_none());

    let patch = write(
        "codex-patch.jsonl",
        &[
            assistant("m1"),
            call("t1", "exec", "await tools.apply_patch(\"*** Begin Patch\")"),
        ],
    );
    assert_eq!(stop(&patch)["decision"], "block");

    let brain_patch = write(
        "codex-brain-patch.jsonl",
        &[
            assistant("m1"),
            call(
                "t1",
                "exec",
                "await tools.apply_patch(\"*** Update File: /.brain/brains/homelab/wiki/pages/x.md\")",
            ),
        ],
    );
    assert!(stop(&brain_patch).get("decision").is_none());
}

#[test]
fn hook_stop_entiende_transcript_copilot() {
    let (dir, home) = setup();
    let start = brain(
        &home,
        &[
            "--brain", "homelab", "hook", "start", "--format", "copilot", "--budget", "200",
        ],
    );
    assert_ok(&start);
    let payload: Value = serde_json::from_slice(&start.stdout).unwrap();
    assert!(
        payload["additionalContext"]
            .as_str()
            .is_some_and(|text| text.contains("Homelab"))
    );

    let message = |id: &str| {
        json!({
            "type": "assistant.message",
            "id": format!("e-{id}"),
            "data": {"messageId": id, "content": "hola"}
        })
    };
    let tool = |id: &str, name: &str, arguments: Value| {
        json!({
            "type": "tool.execution_start",
            "id": format!("e-{id}"),
            "data": {"toolCallId": id, "toolName": name, "arguments": arguments}
        })
    };
    let write = |name: &str, lines: &[Value]| {
        let path = dir.path().join(name);
        let body = lines
            .iter()
            .map(Value::to_string)
            .collect::<Vec<_>>()
            .join("\n")
            + "\n";
        std::fs::write(&path, body).unwrap();
        path
    };
    let stop = |path: &std::path::Path| {
        let payload = json!({
            "sessionId": "p1",
            "transcriptPath": path,
            "stop_hook_active": false,
            "cwd": home
        });
        let output = brain_stdin(
            &home,
            &["--brain", "homelab", "hook", "stop", "--format", "copilot"],
            &payload.to_string(),
        );
        assert_ok(&output);
        serde_json::from_slice::<Value>(&output.stdout).unwrap()
    };

    let plain = write(
        "copilot-plain.jsonl",
        &[message("m1"), message("m2"), message("m3")],
    );
    assert_eq!(stop(&plain)["decision"], "block");

    let written = write(
        "copilot-written.jsonl",
        &[
            message("m1"),
            tool("t1", "mcp__brain__brain_remember", json!({"text": "dato"})),
        ],
    );
    assert!(stop(&written).get("decision").is_none());

    let bash_write = write(
        "copilot-bash-write.jsonl",
        &[
            message("m1"),
            tool(
                "t1",
                "bash",
                json!({"command": "brain --brain homelab remember dato"}),
            ),
        ],
    );
    assert!(stop(&bash_write).get("decision").is_none());

    let edited = write(
        "copilot-edited.jsonl",
        &[message("m1"), tool("t1", "edit", json!({"path": "/tmp/x"}))],
    );
    assert_eq!(stop(&edited)["decision"], "block");

    let brain_edit = write(
        "copilot-brain-edit.jsonl",
        &[
            message("m1"),
            tool(
                "t1",
                "edit",
                json!({"path": "/.brain/brains/homelab/wiki/pages/x.md"}),
            ),
        ],
    );
    assert!(stop(&brain_edit).get("decision").is_none());
}

#[test]
fn doctor_detecta_problemas_de_pagina_adjuntos_y_almacen() {
    let (_dir, home) = setup();
    let page = home.join("brains/homelab/wiki/pages/rota.md");
    std::fs::write(
        &page,
        "---\nid: otro\ntitle: Rota\ntype: wiki\n---\n\n[[no-existe]]\n\n[doc](no-existe.md)\n\n![](attachments/falta.png)\n\n![[fantasma.png]]\n",
    )
    .unwrap();
    std::fs::write(
        home.join("brains/homelab/wiki/attachments/huerfano.txt"),
        "sin referencias",
    )
    .unwrap();
    std::fs::write(home.join("config.toml"), "default_brain = \"fantasma\"\n").unwrap();

    let doctor = brain(&home, &["--brain", "homelab", "doctor", "--json"]);
    assert!(!doctor.status.success());
    let findings: Value = serde_json::from_slice(&doctor.stdout).unwrap();
    let messages: Vec<String> = findings
        .as_array()
        .unwrap()
        .iter()
        .map(|finding| finding["message"].as_str().unwrap().to_string())
        .collect();
    for expected in [
        "enlace roto",
        "huérfana",
        "no coincide con el fichero",
        "enlace markdown roto",
        "adjunto inexistente",
        "embed roto",
        "adjunto huérfano",
        "default_brain 'fantasma'",
        "falta created",
    ] {
        assert!(
            messages.iter().any(|message| message.contains(expected)),
            "falta '{expected}' en {messages:?}"
        );
    }
}

#[test]
fn listado_y_archivado() {
    let (_dir, home) = setup();
    let list = brain(&home, &["list", "--json"]);
    assert_ok(&list);
    let brains: Value = serde_json::from_slice(&list.stdout).unwrap();
    assert_eq!(brains[0]["slug"], "homelab");
    let archive = brain(&home, &["archive", "homelab"]);
    assert_ok(&archive);
    let list = brain(&home, &["list", "--json"]);
    assert_ok(&list);
    let brains: Value = serde_json::from_slice(&list.stdout).unwrap();
    assert!(brains.as_array().unwrap().is_empty());
    let list = brain(&home, &["list", "--all", "--json"]);
    assert_ok(&list);
    let brains: Value = serde_json::from_slice(&list.stdout).unwrap();
    assert_eq!(brains[0]["status"], "archived");
}

#[test]
fn history_y_links() {
    let (_dir, home) = setup();
    let create = brain(
        &home,
        &[
            "create",
            "ConGit",
            "--slug",
            "congit",
            "--kind",
            "knowledge",
            "--no-git",
        ],
    );
    assert_ok(&create);
    let repo_dir = home.join("brains/congit");
    for args in [
        vec!["init", "-q"],
        vec!["add", "-A"],
        vec![
            "-c",
            "user.name=Test",
            "-c",
            "user.email=test@local",
            "commit",
            "-q",
            "-m",
            "inicio",
        ],
    ] {
        let status = std::process::Command::new("git")
            .arg("-C")
            .arg(&repo_dir)
            .args(&args)
            .status()
            .unwrap();
        assert!(status.success());
    }

    let a = brain(
        &home,
        &[
            "--brain", "congit", "remember", "Dato A", "--title", "Alpha",
        ],
    );
    assert_ok(&a);
    let a_id = String::from_utf8_lossy(&a.stdout).trim().to_string();
    let update = brain(
        &home,
        &[
            "--brain",
            "congit",
            "update",
            &a_id,
            "--summary",
            "resumen actualizado",
        ],
    );
    assert_ok(&update);

    let history = brain(&home, &["--brain", "congit", "history", &a_id, "--json"]);
    assert_ok(&history);
    let commits: Value = serde_json::from_slice(&history.stdout).unwrap();
    let commits = commits.as_array().unwrap();
    assert!(commits.len() >= 2, "{commits:?}");
    assert!(
        commits[0]["message"]
            .as_str()
            .unwrap()
            .contains("actualiza")
    );
    let rev = commits[0]["hash"].as_str().unwrap();
    let diff = brain(
        &home,
        &["--brain", "congit", "history", &a_id, "--diff", rev],
    );
    assert_ok(&diff);
    assert!(String::from_utf8_lossy(&diff.stdout).contains("resumen actualizado"));
    let bad = brain(
        &home,
        &["--brain", "congit", "history", &a_id, "--diff", "no-existe"],
    );
    assert!(!bad.status.success());

    let b = brain(
        &home,
        &[
            "--brain",
            "congit",
            "remember",
            &format!("Enlaza [[{a_id}]] y related"),
            "--title",
            "Beta",
        ],
    );
    assert_ok(&b);
    let c = brain(
        &home,
        &[
            "--brain",
            "congit",
            "remember",
            "Solo related",
            "--title",
            "Gamma",
        ],
    );
    assert_ok(&c);
    let c_id = String::from_utf8_lossy(&c.stdout).trim().to_string();
    let relate = brain(
        &home,
        &["--brain", "congit", "update", &c_id, "--relate", &a_id],
    );
    assert_ok(&relate);

    let links = brain(&home, &["--brain", "congit", "links", &a_id, "--json"]);
    assert_ok(&links);
    let links: Value = serde_json::from_slice(&links.stdout).unwrap();
    let ids: Vec<&str> = links
        .as_array()
        .unwrap()
        .iter()
        .map(|page| page["id"].as_str().unwrap())
        .collect();
    assert_eq!(ids.len(), 2, "{ids:?}");
    assert!(ids.contains(&"beta") && ids.contains(&"gamma"), "{ids:?}");

    // Cerebro sin git: history vacío, no error.
    let a_home = brain(
        &home,
        &[
            "--brain", "homelab", "remember", "Sin git", "--title", "Plain",
        ],
    );
    assert_ok(&a_home);
    let plain_id = String::from_utf8_lossy(&a_home.stdout).trim().to_string();
    let history = brain(
        &home,
        &["--brain", "homelab", "history", &plain_id, "--json"],
    );
    assert_ok(&history);
    let commits: Value = serde_json::from_slice(&history.stdout).unwrap();
    assert!(commits.as_array().unwrap().is_empty());
}
