use std::fs;
use std::io::Write;
use std::process::{Command as StdCommand, Stdio};
use std::time::{Duration, Instant};

use assert_cmd::Command;
use axum::{Json, Router, routing::post};
use serde_json::{Value, json};
use tempfile::tempdir;

fn cli(home: &str) -> Command {
    let mut command = Command::cargo_bin("brain").unwrap();
    command.args(["--home", home]);
    command
}

async fn mock_embeddings(Json(body): Json<Value>) -> Json<Value> {
    let inputs = body
        .get("input")
        .and_then(Value::as_array)
        .cloned()
        .unwrap_or_default();
    let data: Vec<Value> = inputs
        .iter()
        .map(|input| {
            let text = input.as_str().unwrap_or_default().to_lowercase();
            if text.contains("rust") {
                json!({"embedding": [1.0, 0.0]})
            } else {
                json!({"embedding": [0.0, 1.0]})
            }
        })
        .collect();
    Json(json!({"data": data}))
}

fn write_mock_config(home: &std::path::Path, address: std::net::SocketAddr) {
    let config_path = home.join("config.toml");
    let text = fs::read_to_string(&config_path).unwrap();
    let mut value: toml::Value = toml::from_str(&text).unwrap();
    {
        let table = value.as_table_mut().unwrap();
        if !table.contains_key("embeddings") {
            table.insert("embeddings".into(), toml::Value::Table(Default::default()));
        }
        let embeddings = table.get_mut("embeddings").unwrap().as_table_mut().unwrap();
        embeddings.insert("mode".into(), toml::Value::String("local".into()));
        embeddings.insert("provider".into(), toml::Value::String("mock".into()));
        embeddings.insert("model".into(), toml::Value::String("mock".into()));
        embeddings.insert(
            "base_url".into(),
            toml::Value::String(format!("http://{address}/v1")),
        );
        embeddings.insert("api_key_env".into(), toml::Value::String(String::new()));
        embeddings.insert("dimensions".into(), toml::Value::Integer(2));
    }
    fs::write(&config_path, toml::to_string(&value).unwrap()).unwrap();
}

fn run_mcp(home: &str, calls: &[(&str, Value)]) -> Vec<Value> {
    let mut child = StdCommand::new(env!("CARGO_BIN_EXE_brain"))
        .args(["--home", home, "--brain", "demo", "mcp"])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .unwrap();
    {
        let stdin = child.stdin.as_mut().unwrap();
        let mut lines = vec![
            r#"{"jsonrpc":"2.0","id":1,"method":"initialize","params":{"protocolVersion":"2025-11-25","capabilities":{},"clientInfo":{"name":"test","version":"1"}}}"#.to_string(),
            r#"{"jsonrpc":"2.0","method":"notifications/initialized"}"#.to_string(),
            r#"{"jsonrpc":"2.0","id":2,"method":"tools/list","params":{}}"#.to_string(),
        ];
        for (index, (mode, arguments)) in calls.iter().enumerate() {
            let id = index + 3;
            let mut arguments = arguments.clone();
            if *mode != "none" {
                arguments["mode"] = Value::String((*mode).to_string());
            }
            lines.push(
                json!({
                    "jsonrpc": "2.0",
                    "id": id,
                    "method": "tools/call",
                    "params": {"name": "brain_search", "arguments": arguments}
                })
                .to_string(),
            );
        }
        for line in lines {
            stdin.write_all(line.as_bytes()).unwrap();
            stdin.write_all(b"\n").unwrap();
        }
    }
    drop(child.stdin.take());

    let start = Instant::now();
    while child.try_wait().unwrap().is_none() {
        if start.elapsed() > Duration::from_secs(30) {
            let _ = child.kill();
            break;
        }
        std::thread::sleep(Duration::from_millis(50));
    }
    let output = child.wait_with_output().unwrap();
    let stdout = String::from_utf8_lossy(&output.stdout);
    stdout
        .lines()
        .filter_map(|line| serde_json::from_str::<Value>(line).ok())
        .collect()
}

fn response(responses: &[Value], id: u64) -> &Value {
    responses
        .iter()
        .find(|value| value.get("id").and_then(Value::as_u64) == Some(id))
        .unwrap_or_else(|| panic!("sin respuesta para id {id}"))
}

fn hits(response: &Value) -> Vec<Value> {
    let text = response["result"]["content"][0]["text"]
        .as_str()
        .expect("sin content[0].text");
    serde_json::from_str(text).expect("los hits no son JSON")
}

#[test]
fn mcp_search_supports_lexical_vector_and_hybrid() {
    let runtime = tokio::runtime::Builder::new_multi_thread()
        .enable_all()
        .build()
        .unwrap();
    let (address, handle) = runtime.block_on(async {
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let address = listener.local_addr().unwrap();
        let app = Router::new().route("/v1/embeddings", post(mock_embeddings));
        let handle = tokio::spawn(async move {
            axum::serve(listener, app).await.unwrap();
        });
        (address, handle)
    });

    let dir = tempdir().unwrap();
    let home = dir.path().join("data");
    let home_arg = home.to_str().unwrap();
    cli(home_arg)
        .args(["create", "Demo", "--kind", "project"])
        .assert()
        .success();
    cli(home_arg)
        .args([
            "--brain",
            "demo",
            "remember",
            "Rust SQLite knowledge",
            "--title",
            "Rust SQLite",
        ])
        .assert()
        .success();
    cli(home_arg)
        .args([
            "--brain",
            "demo",
            "remember",
            "Python scripting",
            "--title",
            "Python",
        ])
        .assert()
        .success();
    write_mock_config(&home, address);
    cli(home_arg)
        .args(["--brain", "demo", "embeddings", "build", "--batch", "2"])
        .assert()
        .success();

    let responses = run_mcp(
        home_arg,
        &[
            ("none", json!({"query": "Rust"})),
            ("hybrid", json!({"query": "Rust"})),
            ("vector", json!({"query": "Rust"})),
            ("fuzzy", json!({"query": "Rust"})),
        ],
    );

    let tools = response(&responses, 2);
    let tools = tools["result"]["tools"].as_array().unwrap();
    let search = tools
        .iter()
        .find(|tool| tool["name"] == "brain_search")
        .expect("sin brain_search");
    assert!(search["inputSchema"]["properties"]["mode"].is_object());

    let lexical = hits(response(&responses, 3));
    assert_eq!(lexical[0]["slug"], "rust-sqlite");
    assert_eq!(lexical[0]["reason"], "lexical");

    let hybrid = hits(response(&responses, 4));
    let rust = hybrid
        .iter()
        .find(|hit| hit["slug"] == "rust-sqlite")
        .expect("sin Rust en hybrid");
    assert!(
        rust["reason"] == "hybrid" || rust["reason"] == "vector",
        "reason inesperado: {rust}"
    );
    assert!(rust["lexical_score"].is_number());

    let vector = hits(response(&responses, 5));
    assert!(vector.iter().all(|hit| hit["reason"] == "vector"));
    assert!(
        vector
            .iter()
            .any(|hit| hit["slug"] == "rust-sqlite" && hit["vector_score"].is_number())
    );

    let invalid = response(&responses, 6);
    assert!(
        invalid["error"]["message"]
            .as_str()
            .is_some_and(|message| message.contains("modo de búsqueda inválido"))
    );

    let no_index_dir = tempdir().unwrap();
    let no_index_home = no_index_dir.path().join("data");
    let no_index_arg = no_index_home.to_str().unwrap();
    cli(no_index_arg)
        .args(["create", "Demo", "--kind", "project"])
        .assert()
        .success();
    write_mock_config(&no_index_home, address);
    let responses = run_mcp(no_index_arg, &[("vector", json!({"query": "Rust"}))]);
    let missing = response(&responses, 3);
    assert!(
        missing["error"]["message"]
            .as_str()
            .is_some_and(|message| message.contains("no hay índice de embeddings"))
    );

    handle.abort();
}
