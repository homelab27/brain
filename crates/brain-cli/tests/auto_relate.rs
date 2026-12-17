use std::fs;

use assert_cmd::Command;
use axum::{Json, Router, routing::post};
use predicates::str::contains;
use serde_json::{Value, json};
use tempfile::tempdir;

fn cli(home: &str) -> Command {
    let mut command = Command::cargo_bin("brain").unwrap();
    command.args(["--home", home]);
    command
}

async fn mock_embeddings(Json(body): Json<Value>) -> Json<Value> {
    let count = body
        .get("input")
        .and_then(Value::as_array)
        .map_or(0, Vec::len);
    let data: Vec<Value> = (0..count)
        .map(|_| json!({"embedding": [1.0, 0.0]}))
        .collect();
    Json(json!({"data": data}))
}

fn update_config(home: &str, update: impl FnOnce(&mut toml::value::Table)) {
    let config_path = std::path::Path::new(home).join("config.toml");
    let mut value: toml::Value =
        toml::from_str(&fs::read_to_string(&config_path).unwrap()).unwrap();
    update(value.as_table_mut().unwrap());
    fs::write(&config_path, toml::to_string(&value).unwrap()).unwrap();
}

fn write_embeddings(home: &str, address: std::net::SocketAddr) {
    update_config(home, |table| {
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
    });
}

fn start_mock() -> (std::net::SocketAddr, tokio::runtime::Runtime) {
    let runtime = tokio::runtime::Builder::new_multi_thread()
        .enable_all()
        .build()
        .unwrap();
    let address = runtime.block_on(async {
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let address = listener.local_addr().unwrap();
        let app = Router::new().route("/v1/embeddings", post(mock_embeddings));
        tokio::spawn(async move {
            axum::serve(listener, app).await.unwrap();
        });
        address
    });
    (address, runtime)
}

#[test]
fn cli_relates_new_item_when_enabled() {
    let (address, _runtime) = start_mock();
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
            "Rust SQLite",
            "--title",
            "Primera",
        ])
        .assert()
        .success();

    write_embeddings(home_arg, address);
    cli(home_arg)
        .args(["--brain", "demo", "embeddings", "build", "--batch", "2"])
        .assert()
        .success()
        .stdout(contains("Embeddings indexados: 1"));
    update_config(home_arg, |table| {
        let mut auto_relate = toml::value::Table::new();
        auto_relate.insert("enabled".into(), toml::Value::Boolean(true));
        table.insert("auto_relate".into(), toml::Value::Table(auto_relate));
    });

    cli(home_arg)
        .args([
            "--brain",
            "demo",
            "remember",
            "Rust SQLite plus",
            "--title",
            "Segunda",
        ])
        .assert()
        .success()
        .stdout(contains("Memoria guardada: segunda"));
    cli(home_arg)
        .args(["--brain", "demo", "relations", "segunda"])
        .assert()
        .success()
        .stdout(contains("related_to"))
        .stdout(contains("conf=1.00"));
}

#[test]
fn cli_relates_by_shared_tag_without_embeddings_config() {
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
            "Rust SQLite",
            "--title",
            "Primera",
            "--tag",
            "rust",
        ])
        .assert()
        .success();
    update_config(home_arg, |table| {
        let mut auto_relate = toml::value::Table::new();
        auto_relate.insert("enabled".into(), toml::Value::Boolean(true));
        table.insert("auto_relate".into(), toml::Value::Table(auto_relate));
    });
    cli(home_arg)
        .args([
            "--brain",
            "demo",
            "remember",
            "Rust SQLite plus",
            "--title",
            "Segunda",
            "--tag",
            "rust",
        ])
        .assert()
        .success()
        .stdout(contains("Memoria guardada: segunda"));
    cli(home_arg)
        .args(["--brain", "demo", "relations", "segunda"])
        .assert()
        .success()
        .stdout(contains("related_to"))
        .stdout(contains("conf=0.60"));
}

#[test]
fn cli_backfill_relates_existing_items() {
    let (address, _runtime) = start_mock();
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
            "Rust SQLite",
            "--title",
            "Primera",
        ])
        .assert()
        .success();
    cli(home_arg)
        .args([
            "--brain",
            "demo",
            "remember",
            "Rust SQLite plus",
            "--title",
            "Segunda",
        ])
        .assert()
        .success();
    write_embeddings(home_arg, address);
    cli(home_arg)
        .args(["--brain", "demo", "embeddings", "build", "--batch", "2"])
        .assert()
        .success()
        .stdout(contains("Embeddings indexados: 2"));
    cli(home_arg)
        .args(["--brain", "demo", "auto-relate", "backfill"])
        .assert()
        .success()
        .stdout(contains(
            "Backfill completado: 2 items, 1 relaciones, 0 propuestas",
        ));
    cli(home_arg)
        .args(["--brain", "demo", "relations", "segunda"])
        .assert()
        .success()
        .stdout(contains("related_to"));
}

#[test]
fn cli_does_not_relate_when_disabled_by_default() {
    let (address, _runtime) = start_mock();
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
            "Rust SQLite",
            "--title",
            "Primera",
        ])
        .assert()
        .success();
    write_embeddings(home_arg, address);
    cli(home_arg)
        .args(["--brain", "demo", "embeddings", "build", "--batch", "2"])
        .assert()
        .success();
    cli(home_arg)
        .args([
            "--brain",
            "demo",
            "remember",
            "Rust SQLite plus",
            "--title",
            "Segunda",
        ])
        .assert()
        .success()
        .stdout(contains("Memoria guardada: segunda"));
    cli(home_arg)
        .args(["--brain", "demo", "relations", "segunda"])
        .assert()
        .success()
        .stdout(contains("Sin relaciones."));
}
