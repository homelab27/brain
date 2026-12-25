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
fn doctor_fix_repara_indice_y_reporta_lo_pendiente() {
    let (_dir, home) = setup();
    let page = home.join("brains/homelab/wiki/pages/suelta.md");
    std::fs::write(
        &page,
        "---\nid: suelta\ntitle: Suelta\ntype: wiki\n---\n\n[[no-existe]]\n",
    )
    .unwrap();

    let doctor = brain(&home, &["--brain", "homelab", "doctor", "--fix", "--json"]);
    assert!(!doctor.status.success());
    let payload: Value = serde_json::from_slice(&doctor.stdout).unwrap();
    let actions = payload["actions"].as_array().unwrap();
    assert!(
        actions
            .iter()
            .any(|action| action["detail"].as_str().unwrap().contains("suelta.md")),
        "{payload}"
    );
    let findings = payload["findings"].as_array().unwrap();
    assert!(
        findings
            .iter()
            .any(|f| f["message"].as_str().unwrap().contains("enlace roto")),
        "{payload}"
    );

    let again = brain(&home, &["--brain", "homelab", "doctor", "--fix", "--json"]);
    assert!(!again.status.success());
    let payload: Value = serde_json::from_slice(&again.stdout).unwrap();
    assert_eq!(payload["actions"].as_array().unwrap().len(), 0, "{payload}");
    assert!(
        payload["findings"]
            .as_array()
            .unwrap()
            .iter()
            .all(|f| !f["message"].as_str().unwrap().contains("huérfana")),
        "{payload}"
    );
}

#[test]
fn reindex_actualiza_indice_tras_editar_markdown() {
    let (_dir, home) = setup();
    let page = home.join("brains/homelab/wiki/pages/editada.md");
    std::fs::write(
        &page,
        "---\nid: editada\ntitle: Editada\ntype: wiki\nstatus: active\ncreated: 2026-01-01T00:00:00Z\nupdated: 2026-01-01T00:00:00Z\n---\n\ntermino inicial\n",
    )
    .unwrap();
    let search = brain(
        &home,
        &["--brain", "homelab", "search", "inicial", "--json"],
    );
    assert_ok(&search);

    std::fs::write(
        &page,
        "---\nid: editada\ntitle: Editada\ntype: wiki\nstatus: active\ncreated: 2026-01-01T00:00:00Z\nupdated: 2026-01-01T00:00:00Z\n---\n\ntermino nuevo tras editar\n",
    )
    .unwrap();
    let reindex = brain(&home, &["--brain", "homelab", "reindex"]);
    assert_ok(&reindex);
    assert!(
        String::from_utf8_lossy(&reindex.stdout).contains("páginas indexadas"),
        "{}",
        String::from_utf8_lossy(&reindex.stdout)
    );

    let search = brain(&home, &["--brain", "homelab", "search", "nuevo", "--json"]);
    assert_ok(&search);
    let hits: Value = serde_json::from_slice(&search.stdout).unwrap();
    assert!(
        hits.as_array()
            .unwrap()
            .iter()
            .any(|hit| hit["id"] == "editada"),
        "{hits}"
    );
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
            "edit",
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
        &["--brain", "congit", "edit", &c_id, "--relate", &a_id],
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

#[test]
fn import_markdown_externo() {
    let (_dir, home) = setup();
    let existing = brain(
        &home,
        &[
            "--brain",
            "homelab",
            "remember",
            "original intacto",
            "--title",
            "Existente",
        ],
    );
    assert_ok(&existing);
    let existing_id = String::from_utf8_lossy(&existing.stdout).trim().to_string();
    assert_eq!(existing_id, "existente");

    let source = tempdir().unwrap();
    let external = source.path().join("externo");
    std::fs::create_dir_all(external.join("sub")).unwrap();
    std::fs::write(
        external.join("con-frontmatter.md"),
        "---\ntitle: Nota externa\ntype: wiki\ntags:\n  - externa\n  - importada\nstatus: active\nclave_desconocida: ignorada\n---\n\nCuerpo externo\n",
    )
    .unwrap();
    std::fs::write(
        external.join("sin-frontmatter.md"),
        "# Solo cuerpo\n\nTexto sin frontmatter\n",
    )
    .unwrap();
    std::fs::write(
        external.join("colision.md"),
        "---\nid: existente\ntitle: Otra existente\ntype: memory\n---\n\nNo pisa\n",
    )
    .unwrap();
    std::fs::write(external.join("sub/anidada.md"), "Contenido anidado\n").unwrap();

    let dry = brain(
        &home,
        &[
            "--brain",
            "homelab",
            "import",
            external.to_str().unwrap(),
            "--dry-run",
        ],
    );
    assert_ok(&dry);
    let dry_out = String::from_utf8_lossy(&dry.stdout);
    assert!(
        dry_out.contains("Se importarían 4 páginas (1 renombradas)"),
        "{dry_out}"
    );
    assert!(
        dry_out.contains("renombrada: existente -> existente-2"),
        "{dry_out}"
    );
    let pages = home.join("brains/homelab/wiki/pages");
    assert!(!pages.join("nota-externa.md").exists());
    assert!(!pages.join("sin-frontmatter.md").exists());

    let imported = brain(
        &home,
        &["--brain", "homelab", "import", external.to_str().unwrap()],
    );
    assert_ok(&imported);
    let out = String::from_utf8_lossy(&imported.stdout);
    assert!(
        out.contains("Importadas 4 páginas (1 renombradas)"),
        "{out}"
    );
    assert!(
        out.contains("renombrada: existente -> existente-2"),
        "{out}"
    );

    let page = std::fs::read_to_string(pages.join("nota-externa.md")).unwrap();
    assert!(page.contains("type: wiki"), "{page}");
    assert!(page.contains("externa"), "{page}");
    assert!(page.contains("Cuerpo externo"), "{page}");
    assert!(!page.contains("clave_desconocida"), "{page}");

    let plain = std::fs::read_to_string(pages.join("sin-frontmatter.md")).unwrap();
    assert!(plain.contains("type: memory"), "{plain}");
    assert!(plain.contains("Texto sin frontmatter"), "{plain}");
    assert!(pages.join("anidada.md").is_file());

    let original = std::fs::read_to_string(pages.join("existente.md")).unwrap();
    assert!(original.contains("original intacto"), "{original}");
    let renamed = std::fs::read_to_string(pages.join("existente-2.md")).unwrap();
    assert!(renamed.contains("No pisa"), "{renamed}");

    let nuevo = source.path().join("nuevo-cerebro");
    let dry_new = brain(
        &home,
        &[
            "import",
            external.to_str().unwrap(),
            "--into",
            nuevo.to_str().unwrap(),
            "--kind",
            "decision",
            "--dry-run",
        ],
    );
    assert_ok(&dry_new);
    assert!(!nuevo.exists(), "dry-run no debe crear el cerebro");

    let import_new = brain(
        &home,
        &[
            "import",
            external.to_str().unwrap(),
            "--into",
            nuevo.to_str().unwrap(),
            "--kind",
            "decision",
        ],
    );
    assert_ok(&import_new);
    assert!(nuevo.join("brain.toml").is_file());
    let decision = std::fs::read_to_string(nuevo.join("wiki/pages/nota-externa.md")).unwrap();
    assert!(decision.contains("type: decision"), "{decision}");
}

fn git_cmd(dir: &std::path::Path, args: &[&str]) -> std::process::Output {
    Command::new("git")
        .arg("-C")
        .arg(dir)
        .args(args)
        .output()
        .expect("ejecutar git")
}

#[test]
fn sync_con_remote_git() {
    let (dir, home) = setup();

    let no_git = brain(&home, &["--brain", "homelab", "sync"]);
    assert!(!no_git.status.success());
    assert!(
        String::from_utf8_lossy(&no_git.stderr).contains("no es un repo git"),
        "{}",
        String::from_utf8_lossy(&no_git.stderr)
    );

    let created = brain(
        &home,
        &["create", "Sync", "--slug", "sync", "--kind", "project"],
    );
    assert_ok(&created);
    let repo_dir = home.join("brains/sync");
    let branch =
        String::from_utf8_lossy(&git_cmd(&repo_dir, &["symbolic-ref", "--short", "HEAD"]).stdout)
            .trim()
            .to_string();

    let missing = brain(&home, &["--brain", "sync", "sync"]);
    assert!(!missing.status.success());
    assert!(
        String::from_utf8_lossy(&missing.stderr).contains("sin remote configurado"),
        "{}",
        String::from_utf8_lossy(&missing.stderr)
    );

    let bare = dir.path().join("remote.git");
    let init = git_cmd(
        dir.path(),
        &["init", "--bare", "-q", bare.to_str().unwrap()],
    );
    assert!(init.status.success());
    let set_head = git_cmd(
        &bare,
        &["symbolic-ref", "HEAD", &format!("refs/heads/{branch}")],
    );
    assert!(set_head.status.success());

    let remember = brain(
        &home,
        &[
            "--brain",
            "sync",
            "remember",
            "base",
            "--title",
            "Compartida",
        ],
    );
    assert_ok(&remember);
    let page_id = String::from_utf8_lossy(&remember.stdout).trim().to_string();
    assert_eq!(page_id, "compartida");
    let page_path = repo_dir.join("wiki/pages/compartida.md");
    let mut text = std::fs::read_to_string(&page_path).unwrap();
    text.push_str("\ncambio manual\n");
    std::fs::write(&page_path, text).unwrap();

    let pushed = brain(
        &home,
        &[
            "--brain",
            "sync",
            "sync",
            "--remote",
            bare.to_str().unwrap(),
            "--message",
            "prueba sync",
        ],
    );
    assert_ok(&pushed);
    assert!(String::from_utf8_lossy(&pushed.stdout).contains("push:"));
    let subject = git_cmd(&bare, &["log", "--format=%s", "-1"]);
    assert!(subject.status.success());
    assert_eq!(
        String::from_utf8_lossy(&subject.stdout).trim(),
        "prueba sync"
    );

    let _search = brain(&home, &["--brain", "sync", "search", "base"]);
    let push_again = brain(&home, &["--brain", "sync", "sync"]);
    assert_ok(&push_again);
    let tree = git_cmd(&bare, &["ls-tree", "-r", "--name-only", "HEAD"]);
    assert!(tree.status.success());
    assert!(!String::from_utf8_lossy(&tree.stdout).contains(".brain/"));

    let home2 = dir.path().join("home2");
    std::fs::create_dir_all(home2.join("brains")).unwrap();
    let clone = Command::new("git")
        .args([
            "clone",
            "-q",
            bare.to_str().unwrap(),
            home2.join("brains/sync").to_str().unwrap(),
        ])
        .output()
        .unwrap();
    assert!(
        clone.status.success(),
        "{}",
        String::from_utf8_lossy(&clone.stderr)
    );

    let update_a = brain(
        &home,
        &[
            "--brain",
            "sync",
            "edit",
            &page_id,
            "--content",
            "version A",
        ],
    );
    assert_ok(&update_a);
    let push_a = brain(&home, &["--brain", "sync", "sync"]);
    assert_ok(&push_a);

    let update_b = brain(
        &home2,
        &[
            "--brain",
            "sync",
            "edit",
            &page_id,
            "--content",
            "version B",
        ],
    );
    assert_ok(&update_b);
    let pull_b = brain(&home2, &["--brain", "sync", "sync", "--pull"]);
    assert!(!pull_b.status.success());
    let stderr = String::from_utf8_lossy(&pull_b.stderr);
    assert!(stderr.contains("pull falló"), "{stderr}");
    assert!(stderr.contains("merge abortado"), "{stderr}");

    let repo_b = home2.join("brains/sync");
    let status = git_cmd(&repo_b, &["status", "--porcelain"]);
    assert!(
        String::from_utf8_lossy(&status.stdout).trim().is_empty(),
        "{}",
        String::from_utf8_lossy(&status.stdout)
    );
    let content = std::fs::read_to_string(repo_b.join("wiki/pages/compartida.md")).unwrap();
    assert!(content.contains("version B"), "{content}");
}

// --- brain update (auto-update, issue #75) ---

/// Servidor HTTP local que emula la API de GitHub Releases y los assets.
struct ReleaseServer {
    addr: std::net::SocketAddr,
    _child: std::process::Child,
}

impl Drop for ReleaseServer {
    fn drop(&mut self) {
        let _ = self._child.kill();
    }
}

impl ReleaseServer {
    fn start(tag: &str, asset_name: &str, asset: Vec<u8>, good_checksum: bool) -> Self {
        use std::io::Write as _;
        // Reserva el puerto y lo libera para que lo bindee el hijo.
        let addr = {
            let listener = std::net::TcpListener::bind("127.0.0.1:0").expect("bind");
            listener.local_addr().expect("addr")
        };
        let script = r#"
import hashlib, http.server, json, os, sys
tag, asset_name, asset_path, good = sys.argv[1], sys.argv[2], sys.argv[3], sys.argv[4] == '1'
port = int(sys.argv[5])
asset = open(asset_path, 'rb').read()
digest = hashlib.sha256(asset).hexdigest()
if not good: digest = '0' * len(digest)
sums = digest + "  " + asset_name + "\n"
release = {"tag_name": tag, "assets": [{"name": asset_name,
    "browser_download_url": "http://127.0.0.1:%d/x/y/releases/download/%s/%s" % (port, tag, asset_name)}]}
class H(http.server.BaseHTTPRequestHandler):
    def do_GET(self):
        body = b''
        if self.path == '/releases/latest':
            body = json.dumps(release).encode()
        elif self.path.endswith('/SHA256SUMS.txt'):
            body = sums.encode()
        else:
            body = asset
        self.send_response(200)
        self.end_headers()
        self.wfile.write(body)
    def log_message(self, *a): pass
http.server.HTTPServer(('127.0.0.1', port), H).serve_forever()
"#
        .to_string();
        let mut asset_file = tempfile::NamedTempFile::new().unwrap();
        asset_file.write_all(&asset).unwrap();
        let mut script_file = tempfile::NamedTempFile::with_suffix(".py").unwrap();
        script_file.write_all(script.as_bytes()).unwrap();
        let child = Command::new("python3")
            .arg("-I")
            .arg(script_file.path())
            .arg(tag)
            .arg(asset_name)
            .arg(asset_file.path())
            .arg(if good_checksum { "1" } else { "0" })
            .arg(addr.port().to_string())
            .spawn()
            .expect("servidor de releases");
        // Espera activa hasta que el servidor del hijo acepte conexiones.
        for _ in 0..200 {
            if std::net::TcpStream::connect(addr).is_ok() {
                break;
            }
            std::thread::sleep(std::time::Duration::from_millis(50));
        }
        Self {
            addr,
            _child: child,
        }
    }
}

fn build_release_asset() -> Vec<u8> {
    // tar.gz con un binario brain de 3 bytes.
    let dir = tempdir().unwrap();
    let bin = dir.path().join("brain");
    std::fs::write(&bin, b"BIN").unwrap();
    let dist = dir.path().join("dist");
    std::fs::create_dir(&dist).unwrap();
    let tarball = dist.join("asset.tar.gz");
    let status = Command::new("tar")
        .arg("-czf")
        .arg(&tarball)
        .arg("-C")
        .arg(dir.path())
        .arg("brain")
        .status()
        .expect("tar");
    assert!(status.success());
    std::fs::read(&tarball).unwrap()
}

/// Triple de plataforma equivalente a detect_target() del CLI.
fn test_target() -> &'static str {
    match (std::env::consts::OS, std::env::consts::ARCH) {
        ("macos", "aarch64") => "aarch64-apple-darwin",
        ("macos", "x86_64") => "x86_64-apple-darwin",
        ("linux", "x86_64") => "x86_64-unknown-linux-gnu",
        ("windows", "x86_64") => "x86_64-pc-windows-msvc",
        _ => unreachable!("plataforma de CI no contemplada"),
    }
}

#[test]
fn update_check_reporta_nueva_version_sin_instalar() {
    let target_dir = tempdir().unwrap();
    let fake_bin = target_dir.path().join("brain");
    std::fs::write(&fake_bin, b"viejo").unwrap();
    let server = ReleaseServer::start(
        "v99.0.0",
        &format!("brain-v99.0.0-{}.tar.gz", test_target()),
        build_release_asset(),
        true,
    );
    let home = tempdir().unwrap();
    let base = format!("http://{}", server.addr);
    let out = brain(
        home.path(),
        &[
            "update",
            "--check",
            "--base-url",
            &base,
            "--to",
            fake_bin.to_str().unwrap(),
        ],
    );
    assert_eq!(
        out.status.code(),
        Some(10),
        "stdout: {}",
        String::from_utf8_lossy(&out.stdout)
    );
    assert_eq!(std::fs::read(&fake_bin).unwrap(), b"viejo");
}

#[test]
fn update_check_actualizado_exit_0() {
    let server = ReleaseServer::start(
        "v0.0.1",
        "brain-v0.0.1-x.tar.gz",
        build_release_asset(),
        true,
    );
    let home = tempdir().unwrap();
    let base = format!("http://{}", server.addr);
    let out = brain(home.path(), &["update", "--check", "--base-url", &base]);
    assert_eq!(
        out.status.code(),
        Some(0),
        "stdout: {}",
        String::from_utf8_lossy(&out.stdout)
    );
}

#[test]
fn update_yes_instala_con_backup_y_checksum() {
    let target_dir = tempdir().unwrap();
    let fake_bin = target_dir.path().join("brain");
    std::fs::write(&fake_bin, b"viejo").unwrap();
    let server = ReleaseServer::start(
        "v99.0.0",
        &format!("brain-v99.0.0-{}.tar.gz", test_target()),
        build_release_asset(),
        true,
    );
    let home = tempdir().unwrap();
    let base = format!("http://{}", server.addr);
    let out = brain(
        home.path(),
        &[
            "update",
            "--yes",
            "--base-url",
            &base,
            "--to",
            fake_bin.to_str().unwrap(),
        ],
    );
    assert_ok(&out);
    assert_eq!(std::fs::read(&fake_bin).unwrap(), b"BIN");
    assert_eq!(
        std::fs::read(target_dir.path().join("brain.bak")).unwrap(),
        b"viejo"
    );
}

#[test]
fn update_checksum_invalido_no_toca_binario() {
    let target_dir = tempdir().unwrap();
    let fake_bin = target_dir.path().join("brain");
    std::fs::write(&fake_bin, b"viejo").unwrap();
    let server = ReleaseServer::start(
        "v99.0.0",
        &format!("brain-v99.0.0-{}.tar.gz", test_target()),
        build_release_asset(),
        false,
    );
    let home = tempdir().unwrap();
    let base = format!("http://{}", server.addr);
    let out = brain(
        home.path(),
        &[
            "update",
            "--yes",
            "--base-url",
            &base,
            "--to",
            fake_bin.to_str().unwrap(),
        ],
    );
    assert!(!out.status.success());
    let stderr = String::from_utf8_lossy(&out.stderr);
    assert!(stderr.contains("checksum inválido"), "{stderr}");
    assert_eq!(std::fs::read(&fake_bin).unwrap(), b"viejo");
    assert!(!target_dir.path().join("brain.bak").exists());
}

#[test]
fn update_sin_yes_en_no_tty_no_instala() {
    let server = ReleaseServer::start(
        "v99.0.0",
        &format!("brain-v99.0.0-{}.tar.gz", test_target()),
        build_release_asset(),
        true,
    );
    let home = tempdir().unwrap();
    let base = format!("http://{}", server.addr);
    // .output() no da TTY en stdin.
    let out = brain(home.path(), &["update", "--base-url", &base]);
    assert!(!out.status.success());
    let stderr = String::from_utf8_lossy(&out.stderr);
    assert!(stderr.contains("--yes"), "{stderr}");
}

#[test]
fn skills_install_project_scope_instala_skills() {
    let home = tempdir().unwrap();
    let project = tempdir().unwrap();
    let run = || {
        Command::new(env!("CARGO_BIN_EXE_brain"))
            .arg("--home")
            .arg(home.path())
            .args([
                "skills", "install", "--scope", "project", "--agent", "claude",
            ])
            .current_dir(project.path())
            .output()
            .expect("ejecutar brain")
    };
    let out = run();
    assert_ok(&out);
    for skill in ["brain", "brain-retomar", "brain-cerrar"] {
        let path = project
            .path()
            .join(".claude/skills")
            .join(skill)
            .join("SKILL.md");
        assert!(path.is_file(), "falta {}", path.display());
    }
    let content =
        std::fs::read_to_string(project.path().join(".claude/skills/brain/SKILL.md")).unwrap();
    assert!(content.contains("CLI"));
    assert!(!content.contains("/Users/"));
    let again = run();
    assert_ok(&again);
    assert!(String::from_utf8_lossy(&again.stdout).contains("sin cambios"));
}

#[test]
fn skills_install_user_scope_respeta_home() {
    let brain_home = tempdir().unwrap();
    let user_home = tempdir().unwrap();
    let out = Command::new(env!("CARGO_BIN_EXE_brain"))
        .arg("--home")
        .arg(brain_home.path())
        .args(["skills", "install", "--scope", "user", "--agent", "all"])
        .env("HOME", user_home.path())
        .output()
        .expect("ejecutar brain");
    assert_ok(&out);
    for rel in [
        ".claude/skills/brain/SKILL.md",
        ".codex/skills/brain/SKILL.md",
        ".qwen/skills/brain/SKILL.md",
        ".dsh/skills/brain/SKILL.md",
        ".config/opencode/skills/brain/SKILL.md",
        ".qoder/skills/brain/SKILL.md",
        ".copilot/skills/brain/SKILL.md",
    ] {
        assert!(user_home.path().join(rel).is_file(), "falta {rel}");
    }
}

#[test]
fn skills_install_sin_scope_en_no_tty_falla() {
    let home = tempdir().unwrap();
    let out = brain(home.path(), &["skills", "install"]);
    assert!(!out.status.success());
    let stderr = String::from_utf8_lossy(&out.stderr);
    assert!(stderr.contains("--scope"), "{stderr}");
}

#[test]
fn skills_list_muestra_las_tres_skills() {
    let home = tempdir().unwrap();
    let out = brain(home.path(), &["skills", "list"]);
    assert_ok(&out);
    let stdout = String::from_utf8_lossy(&out.stdout);
    for skill in ["brain", "brain-retomar", "brain-cerrar"] {
        assert!(stdout.lines().any(|line| line == skill), "{stdout}");
    }
}

#[test]
fn skills_install_project_qoder_y_copilot() {
    let home = tempdir().unwrap();
    let project = tempdir().unwrap();
    let out = Command::new(env!("CARGO_BIN_EXE_brain"))
        .arg("--home")
        .arg(home.path())
        .args([
            "skills",
            "install",
            "--scope",
            "project",
            "--agent",
            "qoder,copilot",
        ])
        .current_dir(project.path())
        .output()
        .expect("ejecutar brain");
    assert_ok(&out);
    assert!(
        project
            .path()
            .join(".qoder/skills/brain/SKILL.md")
            .is_file()
    );
    assert!(
        project
            .path()
            .join(".github/skills/brain/SKILL.md")
            .is_file()
    );
}
