use std::{net::SocketAddr, path::PathBuf};

use axum::{
    Json, Router,
    extract::{Path, Query, Request, State},
    http::{HeaderValue, StatusCode, header},
    middleware::{self, Next},
    response::{Html, IntoResponse, Response},
    routing::get,
};
use brain_core::{BrainError, BrainStatus};
use serde::Serialize;

use super::{ApiError, ApiResult, SearchQuery, Storage, Value, api_error, json, search_items};

#[derive(Clone)]
struct WebState {
    db_path: PathBuf,
    default_brain: Option<String>,
}

pub async fn serve_web(
    db_path: PathBuf,
    default_brain: Option<String>,
    addr: SocketAddr,
) -> anyhow::Result<()> {
    if !addr.ip().is_loopback() {
        anyhow::bail!("la web solo puede escuchar en loopback: {addr}");
    }
    let listener = tokio::net::TcpListener::bind(addr).await?;
    let host = listener.local_addr()?.to_string();
    println!("Brain web en http://{host}");
    axum::serve(
        listener,
        router(
            WebState {
                db_path,
                default_brain,
            },
            host,
        ),
    )
    .await?;
    Ok(())
}

fn router(state: WebState, host: String) -> Router {
    Router::new()
        .route(
            "/",
            get(|| async { Html(include_str!("../web/index.html")) }),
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
    use http_body_util::BodyExt;
    use tower::ServiceExt;

    const HOST: &str = "127.0.0.1:8788";

    fn setup() -> (Router, tempfile::TempDir) {
        let (state, dir) = crate::tests::setup();
        let state = WebState {
            db_path: state.db_path,
            default_brain: state.default_brain,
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
