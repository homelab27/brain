use std::process::Command;

use serde_json::Value;
use tempfile::tempdir;

fn brain(home: &std::path::Path, args: &[&str]) -> std::process::Output {
    Command::new(env!("CARGO_BIN_EXE_brain"))
        .arg("--home")
        .arg(home)
        .args(args)
        .output()
        .expect("ejecutar brain")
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
