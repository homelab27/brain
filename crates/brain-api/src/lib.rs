//! API local de Brain sobre loopback con token.

use std::net::SocketAddr;
use std::path::PathBuf;
use std::str::FromStr;

use axum::{
    Json, Router,
    extract::{Path, Query, Request, State},
    http::{StatusCode, header::AUTHORIZATION},
    middleware::{self, Next},
    response::{IntoResponse, Response},
    routing::{get, post},
};
use brain_core::{
    Brain, BrainError, ContextPack, ContextPackInfo, ContextRequest, ItemStatus, KnowledgeType,
    Session, SessionStatus,
};
use brain_storage::{NewItem, SearchOptions, Storage};
use serde::Deserialize;
use serde_json::{Value, json};
use tower_http::cors::CorsLayer;

type ApiError = (StatusCode, Json<Value>);
type ApiResult<T> = Result<Json<T>, ApiError>;

#[derive(Clone)]
pub struct AppState {
    pub db_path: PathBuf,
    pub default_brain: Option<String>,
    pub token: String,
}

pub fn router(state: AppState) -> Router {
    let protected = Router::new()
        .route("/api/v1/brains", get(list_brains))
        .route("/api/v1/brains/{brain}/items", get(list_items))
        .route("/api/v1/brains/{brain}/items/{key}", get(get_item))
        .route("/api/v1/brains/{brain}/search", get(search))
        .route("/api/v1/brains/{brain}/sessions", get(sessions))
        .route("/api/v1/brains/{brain}/remember", post(remember))
        .route("/api/v1/brains/{brain}/context", post(build_context))
        .route(
            "/api/v1/brains/{brain}/context/packs",
            get(list_context_packs),
        )
        .route(
            "/api/v1/brains/{brain}/context/packs/{id}",
            get(get_context_pack),
        )
        .layer(middleware::from_fn_with_state(state.clone(), authorize));
    Router::new()
        .route("/api/v1/health", get(health))
        .merge(protected)
        .layer(CorsLayer::permissive())
        .with_state(state)
}

pub async fn serve(state: AppState, addr: SocketAddr) -> anyhow::Result<()> {
    if !addr.ip().is_loopback() {
        anyhow::bail!("la API solo puede escuchar en loopback: {addr}");
    }
    let listener = tokio::net::TcpListener::bind(addr).await?;
    axum::serve(listener, router(state)).await?;
    Ok(())
}

async fn authorize(State(state): State<AppState>, request: Request, next: Next) -> Response {
    let authorized = request
        .headers()
        .get(AUTHORIZATION)
        .and_then(|value| value.to_str().ok())
        .and_then(|value| value.strip_prefix("Bearer "))
        .is_some_and(|token| token == state.token);
    if authorized {
        next.run(request).await
    } else {
        (
            StatusCode::UNAUTHORIZED,
            Json(json!({"error": "unauthorized", "message": "token Bearer requerido"})),
        )
            .into_response()
    }
}

async fn health() -> Json<Value> {
    Json(json!({"ok": true, "version": env!("CARGO_PKG_VERSION")}))
}

async fn list_brains(State(state): State<AppState>) -> ApiResult<Vec<Brain>> {
    let storage = storage(&state)?;
    let brains = storage.list_brains(true).map_err(api_error)?;
    Ok(Json(brains))
}

#[derive(Debug, Deserialize)]
struct ListQuery {
    kind: Option<String>,
    status: Option<String>,
    include_archived: Option<bool>,
    limit: Option<usize>,
}

async fn list_items(
    State(state): State<AppState>,
    Path(brain): Path<String>,
    Query(query): Query<ListQuery>,
) -> ApiResult<Vec<brain_core::KnowledgeItem>> {
    let storage = storage(&state)?;
    let kind = query
        .kind
        .as_deref()
        .map(parse_value::<KnowledgeType>)
        .transpose()?;
    let status = query
        .status
        .as_deref()
        .map(parse_value::<ItemStatus>)
        .transpose()?;
    let items = storage
        .list_items(
            &brain,
            kind,
            status,
            query.include_archived.unwrap_or(true),
            query.limit.unwrap_or(50),
        )
        .map_err(api_error)?;
    Ok(Json(items))
}

async fn get_item(
    State(state): State<AppState>,
    Path((brain, key)): Path<(String, String)>,
) -> ApiResult<brain_core::KnowledgeItem> {
    let storage = storage(&state)?;
    let item = storage.get_item(&brain, &key).map_err(api_error)?;
    Ok(Json(item))
}

#[derive(Debug, Deserialize)]
struct SearchQuery {
    q: String,
    kind: Option<String>,
    status: Option<String>,
    tags: Option<String>,
    limit: Option<usize>,
}

async fn search(
    State(state): State<AppState>,
    Path(brain): Path<String>,
    Query(query): Query<SearchQuery>,
) -> ApiResult<Vec<Value>> {
    let storage = storage(&state)?;
    let options = SearchOptions {
        kind: query
            .kind
            .as_deref()
            .map(parse_value::<KnowledgeType>)
            .transpose()?,
        status: query
            .status
            .as_deref()
            .map(parse_value::<ItemStatus>)
            .transpose()?,
        tags: query
            .tags
            .as_deref()
            .map(|tags| tags.split(',').map(str::trim).map(str::to_string).collect())
            .unwrap_or_default(),
        limit: query.limit.unwrap_or(20),
    };
    let hits = storage
        .search_items(&brain, &query.q, options)
        .map_err(api_error)?;
    let values = hits
        .into_iter()
        .map(|hit| {
            json!({
                "id": hit.id,
                "kind": hit.kind.as_str(),
                "slug": hit.slug,
                "title": hit.title,
                "summary": hit.summary,
                "status": hit.status.as_str(),
                "score": hit.score,
                "snippet": hit.snippet,
                "tags": hit.tags,
            })
        })
        .collect();
    Ok(Json(values))
}

#[derive(Debug, Deserialize)]
struct SessionQuery {
    status: Option<String>,
    limit: Option<usize>,
}

async fn sessions(
    State(state): State<AppState>,
    Path(brain): Path<String>,
    Query(query): Query<SessionQuery>,
) -> ApiResult<Vec<Session>> {
    let storage = storage(&state)?;
    let status = query
        .status
        .as_deref()
        .map(parse_value::<SessionStatus>)
        .transpose()?;
    let sessions = storage
        .list_sessions(&brain, status, query.limit.unwrap_or(50))
        .map_err(api_error)?;
    Ok(Json(sessions))
}

#[derive(Debug, Deserialize)]
struct RememberBody {
    text: String,
    title: Option<String>,
    tags: Option<Vec<String>>,
}

async fn remember(
    State(state): State<AppState>,
    Path(brain): Path<String>,
    Json(body): Json<RememberBody>,
) -> ApiResult<brain_core::KnowledgeItem> {
    let storage = storage(&state)?;
    let title = body.title.unwrap_or_else(|| "Memoria".to_string());
    let summary: String = body.text.chars().take(200).collect();
    let mut input = NewItem::new(KnowledgeType::Memory, &title, &body.text);
    input.summary = &summary;
    input.tags = body.tags.unwrap_or_default();
    let item = storage.create_item(&brain, input).map_err(api_error)?;
    Ok(Json(item))
}

#[derive(Debug, Deserialize)]
struct ContextBody {
    task: String,
    budget_tokens: Option<u32>,
    branch: Option<String>,
    commit: Option<String>,
    include_code: Option<bool>,
    max_candidates: Option<usize>,
}

async fn build_context(
    State(state): State<AppState>,
    Path(brain): Path<String>,
    Json(body): Json<ContextBody>,
) -> ApiResult<ContextPack> {
    let storage = storage(&state)?;
    let pack = storage
        .build_context_pack(
            &brain,
            ContextRequest {
                task: body.task,
                budget_tokens: body.budget_tokens.unwrap_or(6000),
                branch: body.branch,
                commit: body.commit,
                include_code: body.include_code.unwrap_or(true),
                max_candidates: body.max_candidates.unwrap_or(40),
            },
        )
        .map_err(api_error)?;
    Ok(Json(pack))
}

#[derive(Debug, Deserialize)]
struct ContextListQuery {
    limit: Option<usize>,
}

async fn list_context_packs(
    State(state): State<AppState>,
    Path(brain): Path<String>,
    Query(query): Query<ContextListQuery>,
) -> ApiResult<Vec<ContextPackInfo>> {
    let storage = storage(&state)?;
    let packs = storage
        .list_context_packs(&brain, query.limit.unwrap_or(20))
        .map_err(api_error)?;
    Ok(Json(packs))
}

async fn get_context_pack(
    State(state): State<AppState>,
    Path((brain, id)): Path<(String, String)>,
) -> ApiResult<ContextPack> {
    let storage = storage(&state)?;
    let pack = storage.get_context_pack(&brain, &id).map_err(api_error)?;
    Ok(Json(pack))
}

fn storage(state: &AppState) -> Result<Storage, ApiError> {
    Storage::open(&state.db_path).map_err(api_error)
}

fn parse_value<T>(value: &str) -> Result<T, ApiError>
where
    T: FromStr<Err = String>,
{
    value.parse().map_err(|error: String| {
        (
            StatusCode::BAD_REQUEST,
            Json(json!({"error": "invalid", "message": error})),
        )
    })
}

fn api_error(error: BrainError) -> ApiError {
    let (status, code) = match &error {
        BrainError::NotFound(_) => (StatusCode::NOT_FOUND, "not_found"),
        BrainError::Conflict(_) => (StatusCode::CONFLICT, "conflict"),
        BrainError::Invalid(_) => (StatusCode::BAD_REQUEST, "invalid"),
        BrainError::Storage(_) | BrainError::Io(_) => {
            (StatusCode::INTERNAL_SERVER_ERROR, "internal")
        }
    };
    (
        status,
        Json(json!({"error": code, "message": error.to_string()})),
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use axum::body::Body;
    use axum::http::Request as HttpRequest;
    use brain_storage::NewBrain;
    use http_body_util::BodyExt;
    use tempfile::tempdir;
    use tower::ServiceExt;

    fn setup() -> (AppState, tempfile::TempDir) {
        let dir = tempdir().unwrap();
        let db_path = dir.path().join("brain.db");
        let storage = Storage::open(&db_path).unwrap();
        storage.create_brain(NewBrain::new("Demo")).unwrap();
        storage
            .create_item(
                "demo",
                NewItem::new(KnowledgeType::Memory, "Memoria", "contenido BM25"),
            )
            .unwrap();
        (
            AppState {
                db_path,
                default_brain: Some("demo".into()),
                token: "secret".into(),
            },
            dir,
        )
    }

    async fn call(
        app: Router,
        method: &str,
        uri: &str,
        token: Option<&str>,
        body: Option<Value>,
    ) -> (StatusCode, Value) {
        let mut builder = HttpRequest::builder().method(method).uri(uri);
        if let Some(token) = token {
            builder = builder.header(AUTHORIZATION, format!("Bearer {token}"));
        }
        let request = match body {
            Some(body) => builder
                .header("content-type", "application/json")
                .body(Body::from(body.to_string()))
                .unwrap(),
            None => builder.body(Body::empty()).unwrap(),
        };
        let response = app.oneshot(request).await.unwrap();
        let status = response.status();
        let bytes = response.into_body().collect().await.unwrap().to_bytes();
        let value = serde_json::from_slice(&bytes).unwrap_or(Value::Null);
        (status, value)
    }

    #[tokio::test]
    async fn health_is_public_and_data_requires_token() {
        let (state, _dir) = setup();
        let app = router(state);

        let (status, body) = call(app.clone(), "GET", "/api/v1/health", None, None).await;
        assert_eq!(status, StatusCode::OK);
        assert_eq!(body["ok"], true);

        let (status, _) = call(app.clone(), "GET", "/api/v1/brains", None, None).await;
        assert_eq!(status, StatusCode::UNAUTHORIZED);

        let (status, body) = call(app, "GET", "/api/v1/brains", Some("secret"), None).await;
        assert_eq!(status, StatusCode::OK);
        assert_eq!(body[0]["slug"], "demo");
    }

    #[tokio::test]
    async fn search_and_remember_work() {
        let (state, _dir) = setup();
        let app = router(state);

        let (status, body) = call(
            app.clone(),
            "GET",
            "/api/v1/brains/demo/search?q=BM25",
            Some("secret"),
            None,
        )
        .await;
        assert_eq!(status, StatusCode::OK);
        assert_eq!(body[0]["slug"], "memoria");

        let (status, body) = call(
            app.clone(),
            "POST",
            "/api/v1/brains/demo/remember",
            Some("secret"),
            Some(json!({"text": "nueva memoria", "title": "Nueva memoria", "tags": ["api"]})),
        )
        .await;
        assert_eq!(status, StatusCode::OK);
        assert_eq!(body["slug"], "nueva-memoria");

        let (status, _) = call(
            app.clone(),
            "GET",
            "/api/v1/brains/demo/items/does-not-exist",
            Some("secret"),
            None,
        )
        .await;
        assert_eq!(status, StatusCode::NOT_FOUND);

        let (status, pack) = call(
            app.clone(),
            "POST",
            "/api/v1/brains/demo/context",
            Some("secret"),
            Some(json!({"task": "BM25", "budget_tokens": 3000, "include_code": false})),
        )
        .await;
        assert_eq!(status, StatusCode::OK);
        assert_eq!(pack["over_budget"], false);
        assert!(!pack["knowledge"].as_array().unwrap().is_empty());

        let (status, packs) = call(
            app,
            "GET",
            "/api/v1/brains/demo/context/packs",
            Some("secret"),
            None,
        )
        .await;
        assert_eq!(status, StatusCode::OK);
        assert_eq!(packs.as_array().unwrap().len(), 1);
    }
}
