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

#[test]
fn mcp_stdio_expone_tools_finas_y_escribe_markdown() {
    let dir = tempdir().unwrap();
    let home = dir.path().join("home");
    let create = brain(&home, &["create", "Demo", "--slug", "demo", "--no-git"]);
    assert!(create.status.success());
    let remember = brain(
        &home,
        &[
            "--brain",
            "demo",
            "remember",
            "FTS5 permite BM25",
            "--title",
            "FTS5",
        ],
    );
    assert!(remember.status.success());

    let mut child = Command::new(env!("CARGO_BIN_EXE_brain"))
        .arg("--home")
        .arg(&home)
        .args(["--brain", "demo", "mcp"])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .unwrap();
    {
        let stdin = child.stdin.as_mut().unwrap();
        let lines = [
            json!({"jsonrpc":"2.0","id":1,"method":"initialize","params":{"protocolVersion":"2025-11-25","capabilities":{},"clientInfo":{"name":"test","version":"1"}}}).to_string(),
            json!({"jsonrpc":"2.0","method":"notifications/initialized"}).to_string(),
            json!({"jsonrpc":"2.0","id":2,"method":"tools/list","params":{}}).to_string(),
            json!({"jsonrpc":"2.0","id":3,"method":"tools/call","params":{"name":"brain_search","arguments":{"query":"BM25"}}}).to_string(),
            json!({"jsonrpc":"2.0","id":4,"method":"tools/call","params":{"name":"brain_context","arguments":{"budget_tokens":500}}}).to_string(),
            json!({"jsonrpc":"2.0","id":5,"method":"tools/call","params":{"name":"brain_remember","arguments":{"text":"Markdown es la verdad","title":"Verdad"}}}).to_string(),
            json!({"jsonrpc":"2.0","id":6,"method":"tools/call","params":{"name":"brain_doctor","arguments":{}}}).to_string(),
        ];
        for line in lines {
            stdin.write_all(line.as_bytes()).unwrap();
            stdin.write_all(b"\n").unwrap();
        }
    }
    drop(child.stdin.take());
    let output = child.wait_with_output().unwrap();
    let responses: Vec<Value> = String::from_utf8_lossy(&output.stdout)
        .lines()
        .filter_map(|line| serde_json::from_str::<Value>(line).ok())
        .collect();
    let by_id = |id: u64| {
        responses
            .iter()
            .find(|value| value["id"].as_u64() == Some(id))
            .unwrap_or_else(|| panic!("sin respuesta para id {id}: {responses:?}"))
    };

    let tools: Vec<String> = by_id(2)["result"]["tools"]
        .as_array()
        .unwrap()
        .iter()
        .map(|tool| tool["name"].as_str().unwrap().to_string())
        .collect();
    for expected in [
        "brain_context",
        "brain_search",
        "brain_get",
        "brain_list",
        "brain_remember",
        "brain_decision",
        "brain_discovery",
        "brain_correction",
        "brain_update",
        "brain_doctor",
        "brain_session_start",
        "brain_session_summary",
    ] {
        assert!(tools.contains(&expected.to_string()), "falta {expected}");
    }
    for removed in [
        "brain_relate",
        "brain_scan",
        "brain_doctor_run",
        "brain_lint",
        "brain_generate_prepare",
    ] {
        assert!(!tools.contains(&removed.to_string()), "sobra {removed}");
    }

    let hits_text = by_id(3)["result"]["content"][0]["text"].as_str().unwrap();
    let hits: Value = serde_json::from_str(hits_text).unwrap();
    assert_eq!(hits.as_array().unwrap().len(), 1);
    assert_eq!(hits[0]["id"], "fts5");

    let context_text = by_id(4)["result"]["content"][0]["text"].as_str().unwrap();
    assert!(context_text.contains("Índice"));
    assert!(context_text.chars().count() <= 2200);

    let created = by_id(5)["result"]["content"][0]["text"].as_str().unwrap();
    let created: Value = serde_json::from_str(created).unwrap();
    assert_eq!(created["id"], "verdad");
    assert!(home.join("brains/demo/wiki/pages/verdad.md").is_file());

    let doctor_text = by_id(6)["result"]["content"][0]["text"].as_str().unwrap();
    let findings: Value = serde_json::from_str(doctor_text).unwrap();
    assert_eq!(findings.as_array().unwrap().len(), 0, "{findings}");
}

#[test]
fn mcp_sin_default_brain_exige_brain_por_llamada() {
    let dir = tempdir().unwrap();
    let home = dir.path().join("home");
    assert!(
        brain(&home, &["create", "Demo", "--slug", "demo", "--no-git"])
            .status
            .success()
    );
    assert!(
        brain(&home, &["create", "Otro", "--slug", "otro", "--no-git"])
            .status
            .success()
    );
    assert!(
        brain(
            &home,
            &[
                "--brain",
                "demo",
                "remember",
                "FTS5 permite BM25",
                "--title",
                "FTS5",
            ],
        )
        .status
        .success()
    );

    let mut child = Command::new(env!("CARGO_BIN_EXE_brain"))
        .arg("--home")
        .arg(&home)
        .args(["mcp", "--no-default-brain"])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .unwrap();
    {
        let stdin = child.stdin.as_mut().unwrap();
        let lines = [
            json!({"jsonrpc":"2.0","id":1,"method":"initialize","params":{"protocolVersion":"2025-11-25","capabilities":{},"clientInfo":{"name":"test","version":"1"}}}).to_string(),
            json!({"jsonrpc":"2.0","method":"notifications/initialized"}).to_string(),
            json!({"jsonrpc":"2.0","id":2,"method":"tools/call","params":{"name":"brain_search","arguments":{"query":"BM25"}}}).to_string(),
            json!({"jsonrpc":"2.0","id":3,"method":"tools/call","params":{"name":"brain_search","arguments":{"query":"BM25","brain":"demo"}}}).to_string(),
            json!({"jsonrpc":"2.0","id":4,"method":"tools/call","params":{"name":"brain_context","arguments":{"brain":"otro","budget_tokens":500}}}).to_string(),
        ];
        for line in lines {
            stdin.write_all(line.as_bytes()).unwrap();
            stdin.write_all(b"\n").unwrap();
        }
    }
    drop(child.stdin.take());
    let output = child.wait_with_output().unwrap();
    let responses: Vec<Value> = String::from_utf8_lossy(&output.stdout)
        .lines()
        .filter_map(|line| serde_json::from_str::<Value>(line).ok())
        .collect();
    let by_id = |id: u64| {
        responses
            .iter()
            .find(|value| value["id"].as_u64() == Some(id))
            .unwrap_or_else(|| panic!("sin respuesta para id {id}: {responses:?}"))
    };

    let missing = by_id(2);
    let failed =
        missing.get("error").is_some() || missing["result"]["isError"].as_bool() == Some(true);
    assert!(failed, "sin brain debía fallar: {missing}");

    let hits_text = by_id(3)["result"]["content"][0]["text"].as_str().unwrap();
    let hits: Value = serde_json::from_str(hits_text).unwrap();
    assert_eq!(hits.as_array().unwrap().len(), 1);
    assert_eq!(hits[0]["id"], "fts5");

    let context = by_id(4)["result"]["content"][0]["text"].as_str().unwrap();
    assert!(context.contains("Otro"));
}
