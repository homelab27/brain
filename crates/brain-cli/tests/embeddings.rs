use std::fs;

use assert_cmd::Command;
use axum::{Json, Router, routing::post};
use predicates::prelude::*;
use predicates::str::contains;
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

#[test]
fn builds_index_and_searches_hybrid() {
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

    cli(home_arg)
        .args(["--brain", "demo", "embeddings", "build", "--batch", "2"])
        .assert()
        .success()
        .stdout(contains("Embeddings indexados: 2"));
    cli(home_arg)
        .args(["--brain", "demo", "embeddings", "status"])
        .assert()
        .success()
        .stdout(contains("2/2 indexados"));

    cli(home_arg)
        .args(["--brain", "demo", "search", "Rust", "--mode", "vector"])
        .assert()
        .success()
        .stdout(contains("Rust SQLite"));
    cli(home_arg)
        .args(["--brain", "demo", "search", "Rust", "--mode", "hybrid"])
        .assert()
        .success()
        .stdout(contains("Modo: hybrid"))
        .stdout(contains("Rust SQLite"));
    cli(home_arg)
        .args([
            "--brain", "demo", "search", "Rust", "--mode", "vector", "--kind", "wiki",
        ])
        .assert()
        .success()
        .stdout(contains("Sin resultados."));
    cli(home_arg)
        .args([
            "--brain", "demo", "search", "Rust", "--mode", "hybrid", "--kind", "wiki",
        ])
        .assert()
        .success()
        .stdout(contains("Modo: hybrid"))
        .stdout(contains("Rust SQLite").not());

    cli(home_arg)
        .args(["--brain", "demo", "embeddings", "clear", "--yes"])
        .assert()
        .success()
        .stdout(contains("Perfil de embeddings eliminado"));
    cli(home_arg)
        .args(["--brain", "demo", "search", "Rust", "--mode", "vector"])
        .assert()
        .failure()
        .stderr(contains("no hay índice de embeddings"));

    handle.abort();
}
