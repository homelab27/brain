use std::{
    collections::{BTreeSet, HashSet},
    io::IsTerminal,
    net::SocketAddr,
    path::PathBuf,
    sync::Arc,
};

use axum::{
    Json, Router,
    extract::{Path, Query, Request, State},
    http::{HeaderValue, StatusCode, header},
    middleware::{self, Next},
    response::{Html, IntoResponse, Response},
    routing::get,
};
use brain_core::BrainError;
use brain_storage::{BrainStore, PageFilter, SearchOptions};
use serde::Deserialize;
use serde_json::{Value, json};

mod help;

pub use help::CommandHelp;

type ApiError = (StatusCode, Json<Value>);
type ApiResult<T> = Result<Json<T>, ApiError>;

#[derive(Clone)]
struct WebState {
    brains_root: PathBuf,
    default_brain: Option<String>,
    command_help: Arc<[CommandHelp]>,
}

pub async fn serve_web(
    brains_root: PathBuf,
    default_brain: Option<String>,
    addr: SocketAddr,
) -> anyhow::Result<()> {
    serve_web_with_help(brains_root, default_brain, addr, Vec::new()).await
}

pub async fn serve_web_with_help(
    brains_root: PathBuf,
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
                brains_root,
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
    if !std::io::stdout().is_terminal() {
        return;
    }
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
            "/global.css",
            get(|| async {
                (
                    [(header::CONTENT_TYPE, "text/css; charset=utf-8")],
                    include_str!("../web/global.css"),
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
        .route("/brain-jar.png", get(jar))
        .route(
            "/fonts/licenses",
            get(|| async {
                concat!(
                    include_str!("../web/fonts/OFL-archivo.txt"),
                    "\n\n",
                    include_str!("../web/fonts/OFL-ibmplexmono.txt"),
                )
            }),
        )
        .route("/data/brains", get(brains))
        .route("/data/brains/{brain}/search", get(search))
        .route("/data/brains/{brain}/items", get(catalog))
        .route("/data/brains/{brain}/items/{item}", get(item))
        .route("/data/brains/{brain}/graph", get(graph))
        .layer(middleware::from_fn_with_state(host, local_browser))
        .with_state(state)
}

async fn jar() -> Response {
    (
        [(header::CONTENT_TYPE, "image/png")],
        &include_bytes!("../web/brain-jar.png")[..],
    )
        .into_response()
}

async fn font(Path(name): Path<String>) -> Response {
    let bytes: &[u8] = match name.as_str() {
        "archivo.woff2" => include_bytes!("../web/fonts/archivo.woff2"),
        "plex-400.woff2" => include_bytes!("../web/fonts/plex-400.woff2"),
        "plex-500.woff2" => include_bytes!("../web/fonts/plex-500.woff2"),
        "plex-600.woff2" => include_bytes!("../web/fonts/plex-600.woff2"),
        "plex-700.woff2" => include_bytes!("../web/fonts/plex-700.woff2"),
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
        HeaderValue::from_static(
            "default-src 'self'; img-src 'self' data:; base-uri 'none'; frame-ancestors 'none'; object-src 'none'; form-action 'self'",
        ),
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

fn api_error(error: BrainError) -> ApiError {
    let status = match &error {
        BrainError::NotFound(_) => StatusCode::NOT_FOUND,
        BrainError::Conflict(_) => StatusCode::CONFLICT,
        BrainError::Invalid(_) => StatusCode::BAD_REQUEST,
        BrainError::Storage(_) | BrainError::Io(_) => StatusCode::INTERNAL_SERVER_ERROR,
    };
    (
        status,
        Json(json!({"error": "brain", "message": error.to_string()})),
    )
}

fn open_active(store: &BrainStore, brain: &str) -> Result<brain_storage::BrainRepo, ApiError> {
    let repo = store.open(brain).map_err(api_error)?;
    if repo.meta.status != "active" {
        return Err(api_error(BrainError::NotFound(format!("brain '{brain}'"))));
    }
    Ok(repo)
}

async fn brains(State(state): State<WebState>) -> ApiResult<Value> {
    let store = BrainStore::new(state.brains_root.clone());
    let brains = store.list(false).map_err(api_error)?;
    let selected = brains
        .iter()
        .find(|brain| {
            state.default_brain.as_deref() == Some(brain.slug.as_str())
                || state.default_brain.as_deref() == Some(brain.name.as_str())
        })
        .map(|brain| brain.slug.clone());
    let entries: Vec<_> = brains
        .iter()
        .map(|brain| json!({"slug": brain.slug, "name": brain.name}))
        .collect();
    Ok(Json(json!({"brains": entries, "selected": selected})))
}

#[derive(Deserialize)]
struct SearchQuery {
    q: String,
    kind: Option<String>,
    status: Option<String>,
    tags: Option<String>,
    limit: Option<usize>,
}

async fn search(
    State(state): State<WebState>,
    Path(brain): Path<String>,
    Query(query): Query<SearchQuery>,
) -> ApiResult<Vec<Value>> {
    let store = BrainStore::new(state.brains_root.clone());
    let repo = open_active(&store, &brain)?;
    let options = SearchOptions {
        kind: query.kind,
        status: query.status,
        tags: query
            .tags
            .as_deref()
            .map(|tags| tags.split(',').map(str::trim).map(str::to_string).collect())
            .unwrap_or_default(),
        limit: query.limit.unwrap_or(20).min(50),
    };
    let hits = repo.search(&query.q, &options).map_err(api_error)?;
    Ok(Json(
        hits.into_iter()
            .map(|hit| {
                json!({
                    "id": hit.id,
                    "kind": hit.kind,
                    "slug": hit.slug,
                    "title": hit.title,
                    "summary": hit.summary,
                    "status": hit.status,
                    "score": hit.score,
                    "snippet": hit.snippet,
                    "tags": hit.tags,
                })
            })
            .collect(),
    ))
}

#[derive(Deserialize)]
struct CatalogQuery {
    kind: Option<String>,
}

async fn catalog(
    State(state): State<WebState>,
    Path(brain): Path<String>,
    Query(query): Query<CatalogQuery>,
) -> ApiResult<Vec<Value>> {
    let store = BrainStore::new(state.brains_root.clone());
    let repo = open_active(&store, &brain)?;
    let entries = repo
        .list_summaries(query.kind.as_deref())
        .map_err(api_error)?;
    Ok(Json(
        entries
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
            .collect(),
    ))
}

async fn item(
    State(state): State<WebState>,
    Path((brain, item)): Path<(String, String)>,
) -> ApiResult<Value> {
    let store = BrainStore::new(state.brains_root.clone());
    let repo = open_active(&store, &brain)?;
    let page = repo.get_page(&item).map_err(api_error)?;
    Ok(Json(json!({
        "kind": page.kind,
        "status": page.status,
        "title": page.title,
        "summary": page.summary,
        "content": page.body,
        "tags": page.tags,
        "slug": page.id,
    })))
}

#[derive(Deserialize)]
struct GraphQuery {
    status: Option<String>,
}

async fn graph(
    State(state): State<WebState>,
    Path(brain): Path<String>,
    Query(query): Query<GraphQuery>,
) -> ApiResult<Value> {
    let store = BrainStore::new(state.brains_root.clone());
    let repo = open_active(&store, &brain)?;
    // shortcut: filtrado solo por status; añadir tipo/tags si la web pide filtros de grafo.
    let include_all = match query.status.as_deref() {
        None | Some("") | Some("active") => false,
        Some("all") => true,
        Some(otro) => {
            return Err(api_error(BrainError::Invalid(format!(
                "status de grafo inválido: '{otro}'; usa active (por defecto) o all"
            ))));
        }
    };
    let pages = repo.list_pages(&PageFilter::default()).map_err(api_error)?;
    let mut selected: Vec<&brain_storage::Page> = pages
        .iter()
        .filter(|page| include_all || page.status == "active")
        .collect();
    selected.sort_by(|a, b| a.id.cmp(&b.id));
    let valid: HashSet<String> = selected.iter().map(|page| page.id.clone()).collect();
    let nodes: Vec<_> = selected
        .iter()
        .map(|page| {
            json!({
                "id": page.id,
                "kind": page.kind,
                "title": page.title,
                "status": page.status,
            })
        })
        .collect();
    let mut seen = BTreeSet::new();
    let mut edges: Vec<Value> = Vec::new();
    for page in &pages {
        if !include_all && page.status != "active" {
            continue;
        }
        let mut targets: Vec<(String, &str)> = page
            .related
            .iter()
            .map(|relation| (relation.target.clone(), relation.kind.as_str()))
            .collect();
        targets.extend(
            brain_storage::extract_wiki_links(&page.body)
                .into_iter()
                .map(|target| (target, "wiki_link")),
        );
        for (target, kind) in targets {
            // Dedup no dirigido: el SVG pinta aristas sin flechas.
            let mut pair = [page.id.clone(), target.clone()];
            pair.sort();
            if target == page.id
                || !valid.contains(&target)
                || !seen.insert((pair[0].clone(), pair[1].clone()))
            {
                continue;
            }
            edges.push(json!({"source": page.id, "target": target, "type": kind}));
        }
    }
    Ok(Json(json!({"nodes": nodes, "edges": edges})))
}

#[cfg(test)]
mod tests {
    use super::*;
    use axum::{body::Body, http::Request};
    use brain_storage::Page;
    use http_body_util::BodyExt;
    use tower::ServiceExt;

    const HOST: &str = "127.0.0.1:8788";

    fn setup() -> (Router, tempfile::TempDir) {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path().join("brains");
        let store = BrainStore::new(root.clone());
        let mut repo = store
            .create("Demo", Some("demo"), "knowledge", "", None, false)
            .unwrap();
        repo.create_page(
            Page::new("memory", "SQLite BM25", "contenido BM25", vec!["db".into()])
                .with_related("related_to", "otra-p-gina"),
            "ingest",
            "uno",
        )
        .unwrap();
        repo.create_page(
            Page::new("wiki", "Otra página", "texto", vec![]),
            "ingest",
            "dos",
        )
        .unwrap();
        let state = WebState {
            brains_root: root,
            default_brain: Some("demo".into()),
            command_help: vec![CommandHelp {
                command: "brain web".into(),
                help: "Usage: brain web [OPTIONS]".into(),
            }]
            .into(),
        };
        (router(state, HOST.into()), dir)
    }

    /// Setup con: relación a slug inexistente, auto-arista y página archivada con relación.
    fn setup_with_orphan() -> (Router, tempfile::TempDir) {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path().join("brains");
        let store = BrainStore::new(root.clone());
        let mut repo = store
            .create("Demo", Some("demo"), "knowledge", "", None, false)
            .unwrap();
        repo.create_page(
            Page::new("memory", "Huérfana", "contenido", vec![])
                .with_related("related_to", "fantasma")
                .with_related("related_to", "hu- rfana"),
            "ingest",
            "hu-rfana",
        )
        .unwrap();
        repo.create_page(
            Page::new("wiki", "Archivada", "texto", vec![]).with_related("related_to", "hu-rfana"),
            "ingest",
            "archivada",
        )
        .unwrap();
        repo.update_page("archivada", "archivada para el test", |page| {
            page.status = "archived".into();
            Ok(())
        })
        .unwrap();
        let state = WebState {
            brains_root: root,
            default_brain: Some("demo".into()),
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
    async fn web_serves_theme_stylesheet_and_local_fonts() {
        let (app, _dir) = setup();
        for (uri, content_type, needle) in [
            ("/", "text/html", "/global.css"),
            ("/", "text/html", "brain-jar.png"),
            ("/", "text/html", "incidencia"),
            ("/ayuda", "text/html", "/global.css"),
            ("/global.css", "text/css", "--wrench:"),
            ("/app.css", "text/css", "archivo.woff2"),
            ("/help.css", "text/css", ".help-layout"),
            ("/fonts/archivo.woff2", "font/woff2", ""),
            ("/fonts/plex-400.woff2", "font/woff2", ""),
            ("/brain-jar.png", "image/png", ""),
            ("/fonts/licenses", "text/plain", "SIL Open Font License"),
        ] {
            let response = app
                .clone()
                .oneshot(request(uri).body(Body::empty()).unwrap())
                .await
                .unwrap();
            assert_eq!(response.status(), StatusCode::OK, "{uri}");
            assert!(
                response.headers()[header::CONTENT_TYPE]
                    .to_str()
                    .unwrap()
                    .starts_with(content_type),
                "{uri}"
            );
            let body = response.into_body().collect().await.unwrap().to_bytes();
            if !needle.is_empty() {
                assert!(
                    std::str::from_utf8(&body).unwrap().contains(needle),
                    "{uri}"
                );
            }
        }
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
        assert!(html.contains(&format!("Versión {}</span>", env!("CARGO_PKG_VERSION"))));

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
    async fn catalog_lists_pages_and_filters_by_kind() {
        let (app, _dir) = setup();
        let catalog = get_json(&app, "/data/brains/demo/items").await;
        assert_eq!(catalog.as_array().unwrap().len(), 2);
        let filtered = get_json(&app, "/data/brains/demo/items?kind=wiki").await;
        assert_eq!(filtered.as_array().unwrap().len(), 1);
        assert_eq!(filtered[0]["kind"], "wiki");
    }

    #[tokio::test]
    async fn graph_devuelve_nodos_y_aristas() {
        let (app, _dir) = setup();
        let body = get_json(&app, "/data/brains/demo/graph").await;
        let nodes = body["nodes"].as_array().unwrap();
        assert_eq!(nodes.len(), 2);
        assert_eq!(nodes[0]["status"], "active");
        assert!(nodes.iter().any(|node| node["kind"] == "wiki"));
        let edges = body["edges"].as_array().unwrap();
        assert_eq!(edges.len(), 1);
        assert_eq!(edges[0]["source"], "sqlite-bm25");
        assert_eq!(edges[0]["target"], "otra-p-gina");
        assert_eq!(edges[0]["type"], "related_to");
    }

    #[tokio::test]
    async fn graph_devuelve_aristas_de_wiki_links() {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path().join("brains");
        let store = BrainStore::new(root.clone());
        let mut repo = store
            .create("Demo", Some("demo"), "knowledge", "", None, false)
            .unwrap();
        repo.create_page(
            Page::new("wiki", "Origen", "ver [[destino]]", vec![]),
            "ingest",
            "origen",
        )
        .unwrap();
        repo.create_page(
            Page::new("wiki", "Destino", "texto", vec![]),
            "ingest",
            "destino",
        )
        .unwrap();
        let state = WebState {
            brains_root: root,
            default_brain: Some("demo".into()),
            command_help: vec![CommandHelp {
                command: "brain web".into(),
                help: "Usage: brain web [OPTIONS]".into(),
            }]
            .into(),
        };
        let app = router(state, HOST.into());
        let body = get_json(&app, "/data/brains/demo/graph").await;
        let edges = body["edges"].as_array().unwrap();
        assert_eq!(edges.len(), 1);
        assert_eq!(edges[0]["source"], "origen");
        assert_eq!(edges[0]["target"], "destino");
        assert_eq!(edges[0]["type"], "wiki_link");
    }

    #[tokio::test]
    async fn graph_descarta_aristas_huerfanas_y_auto_aristas() {
        let (app, _dir) = setup_with_orphan();
        let body = get_json(&app, "/data/brains/demo/graph").await;
        // "hu-rfana" → "fantasma" (huérfana) y "hu-rfana" → "hu-rfana" (auto) caen;
        // queda la arista archivada → hu-rfana que pasa el filtro solo con status=all.
        assert_eq!(body["edges"].as_array().unwrap().len(), 0);
        let todo = get_json(&app, "/data/brains/demo/graph?status=all").await;
        assert_eq!(todo["edges"].as_array().unwrap().len(), 1);
    }

    #[tokio::test]
    async fn graph_filtra_por_status() {
        let (app, _dir) = setup_with_orphan();
        let activos = get_json(&app, "/data/brains/demo/graph").await;
        assert_eq!(activos["nodes"].as_array().unwrap().len(), 1);
        let todo = get_json(&app, "/data/brains/demo/graph?status=all").await;
        assert_eq!(todo["nodes"].as_array().unwrap().len(), 2);
    }

    #[tokio::test]
    async fn graph_rechaza_brain_inexistente() {
        let (app, _dir) = setup();
        let response = app
            .oneshot(
                request("/data/brains/nada/graph")
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(response.status(), StatusCode::NOT_FOUND);
    }

    #[tokio::test]
    async fn graph_rechaza_status_desconocido() {
        let (app, _dir) = setup();
        for query in ["?status=ALL", "?status=archived", "?status=nada"] {
            let response = app
                .clone()
                .oneshot(
                    request(&format!("/data/brains/demo/graph{query}"))
                        .body(Body::empty())
                        .unwrap(),
                )
                .await
                .unwrap();
            assert_eq!(response.status(), StatusCode::BAD_REQUEST, "{query}");
        }
    }

    #[tokio::test]
    async fn web_rejects_foreign_origins_and_write_routes() {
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
    async fn web_cannot_bind_to_non_loopback() {
        let result = serve_web(PathBuf::new(), None, "0.0.0.0:0".parse().unwrap()).await;
        assert!(
            result
                .unwrap_err()
                .to_string()
                .contains("solo puede escuchar en loopback")
        );
    }
}
