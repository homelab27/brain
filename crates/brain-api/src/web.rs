use std::{net::SocketAddr, path::PathBuf, sync::Arc};

use axum::{
    Json, Router,
    extract::{Path, Query, Request, State},
    http::{HeaderValue, StatusCode, header},
    middleware::{self, Next},
    response::{Html, IntoResponse, Response},
    routing::get,
};
use brain_core::{BrainError, BrainStatus, KnowledgeType};
use serde::{Deserialize, Serialize};

use super::{ApiError, ApiResult, SearchQuery, Storage, Value, api_error, json, search_items};

mod help;

pub use help::CommandHelp;

#[derive(Clone)]
struct WebState {
    db_path: PathBuf,
    default_brain: Option<String>,
    command_help: Arc<[CommandHelp]>,
}

pub async fn serve_web(
    db_path: PathBuf,
    default_brain: Option<String>,
    addr: SocketAddr,
) -> anyhow::Result<()> {
    serve_web_with_help(db_path, default_brain, addr, Vec::new()).await
}

pub async fn serve_web_with_help(
    db_path: PathBuf,
    default_brain: Option<String>,
    addr: SocketAddr,
    command_help: Vec<CommandHelp>,
) -> anyhow::Result<()> {
    if !addr.ip().is_loopback() {
        anyhow::bail!("la web solo puede escuchar en loopback: {addr}");
    }
    let listener = match tokio::net::TcpListener::bind(addr).await {
        Ok(listener) => listener,
        Err(err) => {
            free_port_from_previous_brain(addr).await?;
            let listener = tokio::net::TcpListener::bind(addr).await.map_err(|_| err)?;
            println!("Puerto ocupado por otra sesión de brain: proceso detenido y puerto liberado");
            listener
        }
    };
    let host = listener.local_addr()?.to_string();
    println!("Brain web en http://{host}");
    open_in_browser(&host);
    axum::serve(
        listener,
        router(
            WebState {
                db_path,
                default_brain,
                command_help: command_help.into(),
            },
            host,
        ),
    )
    .await?;
    Ok(())
}

/// Si el puerto está ocupado por un proceso `brain` previo, lo mata; si lo ocupa
/// otro proceso, devuelve error sin matar nada.
async fn free_port_from_previous_brain(addr: SocketAddr) -> anyhow::Result<()> {
    use tokio::net::TcpStream;

    if TcpStream::connect(addr).await.is_err() {
        // El bind falló pero el puerto no acepta conexiones: no hay nada que liberar.
        anyhow::bail!("no se puede escuchar en {addr}");
    }
    let port = addr.port();
    let lsof = std::process::Command::new("lsof")
        .args(["-ti", &format!("tcp:{port}"), "-sTCP:LISTEN"])
        .output()?;
    let stdout = String::from_utf8_lossy(&lsof.stdout).into_owned();
    let pids: Vec<&str> = stdout
        .lines()
        .map(str::trim)
        .filter(|l| !l.is_empty())
        .collect();
    if pids.is_empty() {
        anyhow::bail!("el puerto {port} lo ocupa un proceso que no es brain; usa otro puerto");
    }
    let all_brain = pids.iter().all(|&pid| {
        std::process::Command::new("ps")
            .args(["-p", pid, "-o", "comm="])
            .output()
            .map(|out| {
                String::from_utf8_lossy(&out.stdout)
                    .trim()
                    .trim_start_matches("-")
                    .rsplit('/')
                    .next()
                    .is_some_and(|comm| comm == "brain")
            })
            .unwrap_or(false)
    });
    if !all_brain {
        anyhow::bail!("el puerto {port} lo ocupa un proceso que no es brain; usa otro puerto");
    }
    for pid in pids {
        let status = std::process::Command::new("kill").arg(pid).status()?;
        if !status.success() {
            anyhow::bail!("no se pudo detener el proceso brain {pid}");
        }
    }
    // Espera breve a que el SO libere el puerto.
    tokio::time::sleep(std::time::Duration::from_millis(200)).await;
    Ok(())
}

fn open_in_browser(host: &str) {
    let url = format!("http://{host}");
    let ok = match std::env::consts::OS {
        "macos" => std::process::Command::new("open").arg(&url).spawn().is_ok(),
        "windows" => std::process::Command::new("cmd")
            .args(["/C", "start", "", &url])
            .spawn()
            .is_ok(),
        _ => std::process::Command::new("xdg-open")
            .arg(&url)
            .spawn()
            .is_ok(),
    };
    if !ok {
        println!("Abre {url} en tu navegador");
    }
}

fn router(state: WebState, host: String) -> Router {
    Router::new()
        .route(
            "/",
            get(|| async {
                Html(
                    include_str!("../web/index.html")
                        .replace("{{version}}", env!("CARGO_PKG_VERSION")),
                )
            }),
        )
        .route(
            "/app.css",
            get(|| async {
                (
                    [(header::CONTENT_TYPE, "text/css; charset=utf-8")],
                    include_str!("../web/app.css"),
                )
            }),
        )
        .route(
            "/app.js",
            get(|| async {
                (
                    [(header::CONTENT_TYPE, "text/javascript; charset=utf-8")],
                    include_str!("../web/app.js"),
                )
            }),
        )
        .route("/ayuda", get(help::page))
        .route("/help.css", get(help::css))
        .route("/help.js", get(help::script))
        .route("/shell.js", get(help::shell_script))
        .route(
            "/data/help/commands",
            get(|State(state): State<WebState>| async move {
                Json(state.command_help.as_ref()).into_response()
            }),
        )
        .route(
            "/favicon.svg",
            get(|| async {
                (
                    [(header::CONTENT_TYPE, "image/svg+xml; charset=utf-8")],
                    include_str!("../web/favicon.svg"),
                )
            }),
        )
        .route("/fonts/{name}", get(font))
        .route(
            "/fonts/licenses",
            get(|| async {
                concat!(
                    include_str!("../web/fonts/OFL-bricolagegrotesque.txt"),
                    "\n\n",
                    include_str!("../web/fonts/OFL-geist.txt"),
                    "\n\n",
                    include_str!("../web/fonts/OFL-geistmono.txt"),
                )
            }),
        )
        .route("/data/brains", get(brains))
        .route("/data/brains/{brain}/search", get(search))
        .route("/data/brains/{brain}/items", get(catalog))
        .route("/data/brains/{brain}/items/{item}", get(item))
        .layer(middleware::from_fn_with_state(host, local_browser))
        .with_state(state)
}

async fn font(Path(name): Path<String>) -> Response {
    let bytes: &[u8] = match name.as_str() {
        "bricolage.woff2" => include_bytes!("../web/fonts/bricolage.woff2"),
        "geist.woff2" => include_bytes!("../web/fonts/geist.woff2"),
        "geist-mono.woff2" => include_bytes!("../web/fonts/geist-mono.woff2"),
        _ => return StatusCode::NOT_FOUND.into_response(),
    };
    ([(header::CONTENT_TYPE, "font/woff2")], bytes).into_response()
}

async fn local_browser(State(host): State<String>, request: Request, next: Next) -> Response {
    let headers = request.headers();
    let mut hosts = headers.get_all(header::HOST).iter();
    let authority = host.strip_suffix(":80").unwrap_or(&host);
    let origin = format!("http://{authority}");
    if hosts
        .next()
        .is_none_or(|value| value != host.as_str() && value != authority)
        || hosts.next().is_some()
        || headers
            .get_all(header::ORIGIN)
            .iter()
            .any(|value| value != origin.as_str())
        || headers
            .get_all("sec-fetch-site")
            .iter()
            .any(|value| value != "same-origin" && value != "none")
    {
        return StatusCode::FORBIDDEN.into_response();
    }

    let mut response = next.run(request).await;
    let headers = response.headers_mut();
    headers.insert(
        header::CONTENT_SECURITY_POLICY,
        HeaderValue::from_static("default-src 'self'; base-uri 'none'; frame-ancestors 'none'; object-src 'none'; form-action 'self'"),
    );
    headers.insert(
        header::X_CONTENT_TYPE_OPTIONS,
        HeaderValue::from_static("nosniff"),
    );
    headers.insert(header::CACHE_CONTROL, HeaderValue::from_static("no-store"));
    headers.insert(
        header::REFERRER_POLICY,
        HeaderValue::from_static("no-referrer"),
    );
    response
}

async fn lookup<T: Serialize + Send + 'static>(
    db_path: PathBuf,
    query: impl FnOnce(Storage) -> Result<T, ApiError> + Send + 'static,
) -> ApiResult<T> {
    let value = tokio::task::spawn_blocking(move || {
        let storage = Storage::open_read_only(&db_path).map_err(api_error)?;
        query(storage)
    })
    .await
    .map_err(|error| api_error(BrainError::Storage(error.to_string())))??;
    Ok(Json(value))
}

async fn brains(State(state): State<WebState>) -> ApiResult<Value> {
    lookup(state.db_path, move |storage| {
        let brains = storage.list_brains(false).map_err(api_error)?;
        let default = brains.iter().find(|brain| {
            state.default_brain.as_deref() == Some(brain.slug.as_str())
                || state.default_brain.as_deref() == Some(brain.id.as_str())
        });
        let entries: Vec<_> = brains
            .iter()
            .map(|brain| json!({"slug": brain.slug, "name": brain.name}))
            .collect();
        Ok(json!({"brains": entries, "selected": default.map(|brain| &brain.slug)}))
    })
    .await
}

fn require_active_brain(storage: &Storage, brain: &str) -> Result<(), ApiError> {
    let entry = storage.get_brain(brain).map_err(api_error)?;
    if entry.status != BrainStatus::Active {
        return Err(api_error(BrainError::NotFound(format!("brain '{brain}'"))));
    }
    Ok(())
}

async fn search(
    State(state): State<WebState>,
    Path(brain): Path<String>,
    Query(mut query): Query<SearchQuery>,
) -> ApiResult<Vec<Value>> {
    lookup(state.db_path, move |storage| {
        require_active_brain(&storage, &brain)?;
        query.limit = Some(50);
        search_items(&storage, &brain, query)
    })
    .await
}

#[derive(Deserialize)]
struct CatalogQuery {
    kind: Option<KnowledgeType>,
}

async fn catalog(
    State(state): State<WebState>,
    Path(brain): Path<String>,
    Query(query): Query<CatalogQuery>,
) -> ApiResult<Vec<Value>> {
    lookup(state.db_path, move |storage| {
        require_active_brain(&storage, &brain)?;
        let entries = storage
            .list_item_summaries(&brain, query.kind)
            .map_err(api_error)?;
        Ok(entries
            .into_iter()
            .map(|entry| {
                json!({
                    "id": entry.id,
                    "kind": entry.kind,
                    "slug": entry.slug,
                    "title": entry.title,
                    "summary": entry.summary,
                    "status": entry.status,
                })
            })
            .collect())
    })
    .await
}

async fn item(
    State(state): State<WebState>,
    Path((brain, item)): Path<(String, String)>,
) -> ApiResult<Value> {
    lookup(state.db_path, move |storage| {
        require_active_brain(&storage, &brain)?;
        let entry = storage.get_item(&brain, &item).map_err(api_error)?;
        Ok(json!({
            "kind": entry.kind,
            "status": entry.status,
            "title": entry.title,
            "summary": entry.summary,
            "content": entry.content,
            "tags": entry.tags,
            "slug": entry.slug,
        }))
    })
    .await
}

#[cfg(test)]
mod tests {
    use super::*;
    use axum::{body::Body, http::Request};
    use brain_storage::{NewBrain, NewItem};
    use http_body_util::BodyExt;
    use tower::ServiceExt;

    const HOST: &str = "127.0.0.1:8788";

    fn setup() -> (Router, tempfile::TempDir) {
        let (state, dir) = crate::tests::setup();
        let state = WebState {
            db_path: state.db_path,
            default_brain: state.default_brain,
            command_help: vec![CommandHelp {
                command: "brain web".into(),
                help: "Usage: brain web [OPTIONS]".into(),
            }]
            .into(),
        };
        (router(state, HOST.into()), dir)
    }

    fn request(uri: &str) -> axum::http::request::Builder {
        Request::builder().uri(uri).header(header::HOST, HOST)
    }

    async fn get_json(app: &Router, uri: &str) -> Value {
        let response = app
            .clone()
            .oneshot(request(uri).body(Body::empty()).unwrap())
            .await
            .unwrap();
        assert_eq!(response.status(), StatusCode::OK);
        assert_eq!(response.headers()[header::CACHE_CONTROL], "no-store");
        let body = response.into_body().collect().await.unwrap().to_bytes();
        serde_json::from_slice(&body).unwrap()
    }

    #[tokio::test]
    async fn browser_can_search_and_open_items_without_a_token() {
        let (app, _dir) = setup();
        let page = app
            .clone()
            .oneshot(request("/").body(Body::empty()).unwrap())
            .await
            .unwrap();
        assert_eq!(page.status(), StatusCode::OK);
        assert!(page.headers().contains_key(header::CONTENT_SECURITY_POLICY));
        let body = page.into_body().collect().await.unwrap().to_bytes();
        let html = std::str::from_utf8(&body).unwrap();
        assert!(html.contains(&format!(" - {}</div>", env!("CARGO_PKG_VERSION"))));

        let brains = get_json(&app, "/data/brains").await;
        assert_eq!(brains["selected"], "demo");
        assert_eq!(brains["brains"][0]["slug"], "demo");

        let hits = get_json(&app, "/data/brains/demo/search?q=BM25&kind=memory").await;
        let id = hits[0]["id"].as_str().unwrap();
        let item = get_json(&app, &format!("/data/brains/demo/items/{id}")).await;
        assert_eq!(item["content"], "contenido BM25");
        let filtered = get_json(&app, "/data/brains/demo/search?q=BM25&kind=wiki").await;
        assert_eq!(filtered, json!([]));
    }

    #[tokio::test]
    async fn help_serves_the_guide_and_the_cli_reference_without_a_token() {
        let (app, _dir) = setup();
        let response = app
            .clone()
            .oneshot(request("/ayuda").body(Body::empty()).unwrap())
            .await
            .unwrap();
        assert_eq!(response.status(), StatusCode::OK);
        assert!(
            response
                .headers()
                .contains_key(header::CONTENT_SECURITY_POLICY)
        );
        let body = response.into_body().collect().await.unwrap().to_bytes();
        let html = std::str::from_utf8(&body).unwrap();
        assert!(html.contains("href=\"#guia-15\""));
        assert!(html.contains("id=\"guia-15\""));
        assert!(html.contains("<h3>API de integraciones</h3>"));
        assert!(html.contains("<table>"));
        assert!(html.contains("brain --brain homelab-27 search"));
        assert!(!html.contains("{{guide"));

        let commands = get_json(&app, "/data/help/commands").await;
        assert_eq!(commands[0]["command"], "brain web");
        assert_eq!(commands[0]["help"], "Usage: brain web [OPTIONS]");
    }

    #[tokio::test]
    async fn catalog_includes_all_visible_records_and_can_filter_by_type() {
        let (app, dir) = setup();
        let storage = Storage::open(&dir.path().join("brain.db")).unwrap();
        storage.create_brain(NewBrain::new("Otro")).unwrap();
        storage
            .create_item(
                "otro",
                NewItem::new(KnowledgeType::Wiki, "Otro", "Otro brain"),
            )
            .unwrap();
        for index in 0..50 {
            storage
                .create_item(
                    "demo",
                    NewItem::new(
                        KnowledgeType::Wiki,
                        &format!("Página {index}"),
                        &format!("Contenido {index}"),
                    ),
                )
                .unwrap();
        }
        let decision = storage
            .create_item(
                "demo",
                NewItem::new(KnowledgeType::Decision, "Decisión", "Contenido archivado"),
            )
            .unwrap();
        storage.archive_item("demo", &decision.id).unwrap();

        let catalog = get_json(&app, "/data/brains/demo/items").await;
        assert_eq!(catalog.as_array().unwrap().len(), 52);
        assert!(catalog[0].get("content").is_none());
        let filtered = get_json(&app, "/data/brains/demo/items?kind=decision").await;
        assert_eq!(filtered[0]["id"], decision.id);
        assert_eq!(filtered[0]["status"], "archived");
        assert_eq!(filtered.as_array().unwrap().len(), 1);
        let detail = get_json(&app, &format!("/data/brains/demo/items/{}", decision.id)).await;
        assert_eq!(detail["content"], "Contenido archivado");
    }

    #[tokio::test]
    async fn web_rejects_foreign_browser_origins_and_has_no_write_routes() {
        let (app, _dir) = setup();
        let uri = "/data/brains/demo/search?q=BM25";
        for (request, expected) in [
            (
                Request::builder()
                    .uri(uri)
                    .header(header::HOST, "example.test"),
                StatusCode::FORBIDDEN,
            ),
            (
                request(uri).header(header::ORIGIN, "http://example.test"),
                StatusCode::FORBIDDEN,
            ),
            (
                request(uri).header("sec-fetch-site", "same-site"),
                StatusCode::FORBIDDEN,
            ),
            (request(uri).method("POST"), StatusCode::METHOD_NOT_ALLOWED),
            (request("/api/v1/brains"), StatusCode::NOT_FOUND),
        ] {
            let response = app
                .clone()
                .oneshot(request.body(Body::empty()).unwrap())
                .await
                .unwrap();
            assert_eq!(response.status(), expected);
        }
    }

    #[tokio::test]
    async fn free_port_refuses_non_brain_process() {
        // Ocupa un puerto con un proceso que NO es brain (un listener TCP propio).
        let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let addr: SocketAddr = listener.local_addr().unwrap();
        let result = free_port_from_previous_brain(addr).await;
        assert!(
            result
                .unwrap_err()
                .to_string()
                .contains("un proceso que no es brain")
        );
    }

    #[tokio::test]
    async fn web_cannot_bind_to_a_non_loopback_address() {
        let result = serve_web(PathBuf::new(), None, "0.0.0.0:0".parse().unwrap()).await;
        assert!(
            result
                .unwrap_err()
                .to_string()
                .contains("solo puede escuchar en loopback")
        );
    }
}
