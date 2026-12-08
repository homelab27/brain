use std::net::{TcpListener, TcpStream};
use std::process::{Child, Command, Stdio};
use std::time::{Duration, Instant};

use assert_cmd::cargo::CommandCargoExt;
use reqwest::blocking::Client;
use reqwest::header::{ACCEPT, AUTHORIZATION, CONTENT_TYPE, ORIGIN};
use tempfile::TempDir;

const TOKEN: &str = "test-token";

fn free_port() -> u16 {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    listener.local_addr().unwrap().port()
}

fn start_server(home: &std::path::Path, port: u16) -> Child {
    let mut child = Command::cargo_bin("brain")
        .unwrap()
        .args([
            "--home",
            home.to_str().unwrap(),
            "mcp",
            "--http",
            "--bind",
            &format!("127.0.0.1:{port}"),
        ])
        .env("BRAIN_MCP_TOKEN", TOKEN)
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .unwrap();
    let started = Instant::now();
    while TcpStream::connect(("127.0.0.1", port)).is_err() {
        if started.elapsed() > Duration::from_secs(10) {
            let _ = child.kill();
            panic!("el servidor MCP HTTP no arrancó");
        }
        std::thread::sleep(Duration::from_millis(50));
    }
    child
}

fn post(
    client: &Client,
    port: u16,
    token: Option<&str>,
    session: Option<&str>,
    origin: Option<&str>,
    body: &str,
) -> reqwest::blocking::Response {
    let mut request = client
        .post(format!("http://127.0.0.1:{port}/"))
        .header(ACCEPT, "application/json, text/event-stream")
        .header(CONTENT_TYPE, "application/json")
        .body(body.to_string());
    if let Some(token) = token {
        request = request.header(AUTHORIZATION, format!("Bearer {token}"));
    }
    if let Some(session) = session {
        request = request.header("mcp-session-id", session);
    }
    if let Some(origin) = origin {
        request = request.header(ORIGIN, origin);
    }
    request.send().unwrap()
}

fn initialize(client: &Client, port: u16) -> String {
    let response = post(
        client,
        port,
        Some(TOKEN),
        None,
        None,
        r#"{"jsonrpc":"2.0","id":1,"method":"initialize","params":{"protocolVersion":"2025-11-25","capabilities":{},"clientInfo":{"name":"test","version":"1"}}}"#,
    );
    assert_eq!(response.status(), 200, "initialize falló");
    response
        .headers()
        .get("mcp-session-id")
        .and_then(|value| value.to_str().ok())
        .map(str::to_string)
        .unwrap_or_default()
}

#[test]
fn http_mcp_requires_token_and_serves_tools() {
    let temp = TempDir::new().unwrap();
    let home = temp.path().join("data");
    let status = Command::cargo_bin("brain")
        .unwrap()
        .args(["--home", home.to_str().unwrap(), "init"])
        .status()
        .unwrap();
    assert!(status.success());

    let port = free_port();
    let mut server = start_server(&home, port);
    let client = Client::builder()
        .timeout(Duration::from_secs(10))
        .build()
        .unwrap();

    let unauthorized = post(
        &client,
        port,
        None,
        None,
        None,
        r#"{"jsonrpc":"2.0","id":1,"method":"initialize","params":{}}"#,
    );
    assert_eq!(unauthorized.status(), 401);
    assert_eq!(unauthorized.headers()["www-authenticate"], "Bearer");

    let invalid = post(
        &client,
        port,
        Some("incorrecto"),
        None,
        None,
        r#"{"jsonrpc":"2.0","id":1,"method":"initialize","params":{}}"#,
    );
    assert_eq!(invalid.status(), 401);

    let session = initialize(&client, port);
    assert!(!session.is_empty(), "falta Mcp-Session-Id");

    let notification = post(
        &client,
        port,
        Some(TOKEN),
        Some(&session),
        None,
        r#"{"jsonrpc":"2.0","method":"notifications/initialized"}"#,
    );
    assert!(notification.status().is_success());

    let tools = post(
        &client,
        port,
        Some(TOKEN),
        Some(&session),
        None,
        r#"{"jsonrpc":"2.0","id":2,"method":"tools/list","params":{}}"#,
    );
    assert_eq!(tools.status(), 200);
    let body = tools.text().unwrap();
    assert!(body.contains("brain_search"), "sin brain_search: {body}");

    let forbidden = post(
        &client,
        port,
        Some(TOKEN),
        None,
        Some("https://evil.example"),
        r#"{"jsonrpc":"2.0","id":3,"method":"initialize","params":{"protocolVersion":"2025-11-25","capabilities":{},"clientInfo":{"name":"test","version":"1"}}}"#,
    );
    assert_eq!(forbidden.status(), 403);

    let _ = server.kill();
    let _ = server.wait();
}
