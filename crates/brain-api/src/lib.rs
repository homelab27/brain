//! API autenticada y buscador web de Brain sobre loopback.

use std::net::SocketAddr;
use std::path::PathBuf;
use std::str::FromStr;

use axum::{
    Extension, Json, Router,
    extract::{Path, Query, Request, State},
    http::{StatusCode, header::AUTHORIZATION},
    middleware::{self, Next},
    response::{IntoResponse, Response},
    routing::{delete, get, post},
};
use brain_core::{
    Brain, BrainError, ContextPack, ContextPackInfo, ContextRequest, ItemStatus, KnowledgeType,
    Priority, RelationOrigin, RelationType, Session, SessionStatus, SessionSummaryInput,
    constant_time_eq,
};
use brain_storage::{
    AutoRelateOptions, ItemDetails, NewItem, SearchOptions, Storage, UpdateDetails, UpdateItem,
};
use serde::Deserialize;
use serde_json::{Value, json};

mod web;

pub use web::{CommandHelp, serve_web, serve_web_with_help};

type ApiError = (StatusCode, Json<Value>);
type ApiResult<T> = Result<Json<T>, ApiError>;

#[derive(Clone)]
pub struct AppState {
    pub db_path: PathBuf,
    pub default_brain: Option<String>,
    pub token: String,
}

#[derive(Clone)]
struct AutoRelateSetting(Option<AutoRelateOptions>);

pub fn router(state: AppState) -> Router {
    router_with_auto_relate(state, None)
}

pub fn router_with_auto_relate(state: AppState, auto_relate: Option<AutoRelateOptions>) -> Router {
    let protected = Router::new()
        .route("/api/v1/brains", get(list_brains))
        .route(
            "/api/v1/brains/{brain}/items",
            get(list_items).post(create_item),
        )
        .route(
            "/api/v1/brains/{brain}/items/{key}",
            get(get_item).patch(update_item),
        )
        .route(
            "/api/v1/brains/{brain}/items/{key}/archive",
            post(archive_item),
        )
        .route("/api/v1/brains/{brain}/items/{key}/tags", post(add_tags))
        .route(
            "/api/v1/brains/{brain}/items/{key}/tags/{tag}",
            delete(remove_tag),
        )
        .route(
            "/api/v1/brains/{brain}/relations",
            get(list_relations).post(create_relation),
        )
        .route(
            "/api/v1/brains/{brain}/relations/{id}",
            delete(delete_relation),
        )
        .route("/api/v1/brains/{brain}/search", get(search))
        .route(
            "/api/v1/brains/{brain}/sessions",
            get(sessions).post(create_session),
        )
        .route("/api/v1/brains/{brain}/sessions/{id}", get(get_session))
        .route(
            "/api/v1/brains/{brain}/sessions/{id}/events",
            post(add_session_event),
        )
        .route(
            "/api/v1/brains/{brain}/sessions/{id}/summary",
            post(session_summary),
        )
        .route(
            "/api/v1/brains/{brain}/sessions/{id}/close",
            post(close_session),
        )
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
        .layer(Extension(AutoRelateSetting(auto_relate)))
        .layer(middleware::from_fn_with_state(state.clone(), authorize));
    Router::new()
        .route("/api/v1/health", get(health))
        .merge(protected)
        .with_state(state)
}

pub async fn serve(state: AppState, addr: SocketAddr) -> anyhow::Result<()> {
    serve_with_auto_relate(state, addr, None).await
}

pub async fn serve_with_auto_relate(
    state: AppState,
    addr: SocketAddr,
    auto_relate: Option<AutoRelateOptions>,
) -> anyhow::Result<()> {
    if !addr.ip().is_loopback() {
        anyhow::bail!("la API solo puede escuchar en loopback: {addr}");
    }
    let listener = tokio::net::TcpListener::bind(addr).await?;
    axum::serve(listener, router_with_auto_relate(state, auto_relate)).await?;
    Ok(())
}

async fn authorize(State(state): State<AppState>, request: Request, next: Next) -> Response {
    let authorized = request
        .headers()
        .get(AUTHORIZATION)
        .and_then(|value| value.to_str().ok())
        .and_then(|value| value.strip_prefix("Bearer "))
        .is_some_and(|token| constant_time_eq(token.as_bytes(), state.token.as_bytes()));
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
    search_items(&storage, &brain, query).map(Json)
}

fn search_items(
    storage: &Storage,
    brain: &str,
    query: SearchQuery,
) -> Result<Vec<Value>, ApiError> {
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
        .search_items(brain, &query.q, options)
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
    Ok(values)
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
    Extension(auto_relate): Extension<AutoRelateSetting>,
    Json(body): Json<RememberBody>,
) -> ApiResult<brain_core::KnowledgeItem> {
    let item = save_with_auto_relate(
        state.db_path.clone(),
        brain.clone(),
        auto_relate.0,
        move |storage| {
            let title = body.title.unwrap_or_else(|| "Memoria".to_string());
            let summary: String = body.text.chars().take(200).collect();
            let mut input = NewItem::new(KnowledgeType::Memory, &title, &body.text);
            input.summary = &summary;
            input.tags = body.tags.unwrap_or_default();
            storage.create_item(&brain, input).map_err(api_error)
        },
    )
    .await?;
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

#[derive(Debug, Deserialize)]
struct ItemBody {
    kind: String,
    title: String,
    #[serde(default)]
    summary: String,
    #[serde(default)]
    content: String,
    slug: Option<String>,
    status: Option<String>,
    priority: Option<String>,
    #[serde(default)]
    tags: Vec<String>,
    metadata: Option<Value>,
    rationale: Option<String>,
    #[serde(default)]
    alternatives: Vec<String>,
    consequences: Option<String>,
    context: Option<String>,
    solution: Option<String>,
    prevents: Option<String>,
    evidence: Option<String>,
    confidence: Option<f64>,
}

fn item_details<'a>(kind: KnowledgeType, body: &'a ItemBody) -> ItemDetails<'a> {
    match kind {
        KnowledgeType::Decision => ItemDetails::Decision {
            rationale: body.rationale.as_deref().unwrap_or(""),
            alternatives: &body.alternatives,
            consequences: body.consequences.as_deref().unwrap_or(""),
        },
        KnowledgeType::Correction => ItemDetails::Correction {
            context: body.context.as_deref().unwrap_or(""),
            solution: body.solution.as_deref().unwrap_or(""),
            prevents: body.prevents.as_deref().unwrap_or(""),
        },
        KnowledgeType::Discovery => ItemDetails::Discovery {
            evidence: body.evidence.as_deref().unwrap_or(""),
            confidence: body.confidence.unwrap_or(0.5),
        },
        _ => ItemDetails::None,
    }
}

async fn create_item(
    State(state): State<AppState>,
    Path(brain): Path<String>,
    Extension(auto_relate): Extension<AutoRelateSetting>,
    Json(body): Json<ItemBody>,
) -> ApiResult<brain_core::KnowledgeItem> {
    let item = save_with_auto_relate(
        state.db_path.clone(),
        brain.clone(),
        auto_relate.0,
        move |storage| {
            let kind = parse_value::<KnowledgeType>(&body.kind)?;
            let status = body
                .status
                .as_deref()
                .map(parse_value::<ItemStatus>)
                .transpose()?;
            let priority = body
                .priority
                .as_deref()
                .map(parse_value::<Priority>)
                .transpose()?;
            let mut input = NewItem::new(kind, &body.title, &body.content);
            input.summary = &body.summary;
            input.slug = body.slug.as_deref();
            input.status = status;
            input.priority = priority;
            input.tags = body.tags.clone();
            input.metadata = body.metadata.clone().unwrap_or_else(|| json!({}));
            input.details = item_details(kind, &body);
            storage.create_item(&brain, input).map_err(api_error)
        },
    )
    .await?;
    Ok(Json(item))
}

#[derive(Debug, Deserialize)]
struct ItemUpdateBody {
    expected_revision: Option<u32>,
    title: Option<String>,
    summary: Option<String>,
    content: Option<String>,
    status: Option<String>,
    priority: Option<String>,
    rationale: Option<String>,
    alternatives: Option<Vec<String>>,
    consequences: Option<String>,
    context: Option<String>,
    solution: Option<String>,
    prevents: Option<String>,
}

async fn update_item(
    State(state): State<AppState>,
    Path((brain, key)): Path<(String, String)>,
    Json(body): Json<ItemUpdateBody>,
) -> ApiResult<brain_core::KnowledgeItem> {
    let storage = storage(&state)?;
    let status = body
        .status
        .as_deref()
        .map(parse_value::<ItemStatus>)
        .transpose()?;
    let priority = body
        .priority
        .as_deref()
        .map(parse_value::<Priority>)
        .transpose()?;
    let item = storage
        .update_item(
            &brain,
            &key,
            UpdateItem {
                title: body.title.as_deref(),
                summary: body.summary.as_deref(),
                content: body.content.as_deref(),
                status,
                priority,
                expected_revision: body.expected_revision,
                details: UpdateDetails {
                    rationale: body.rationale.as_deref(),
                    alternatives: body.alternatives.as_deref(),
                    consequences: body.consequences.as_deref(),
                    context: body.context.as_deref(),
                    solution: body.solution.as_deref(),
                    prevents: body.prevents.as_deref(),
                },
            },
        )
        .map_err(api_error)?;
    Ok(Json(item))
}

async fn archive_item(
    State(state): State<AppState>,
    Path((brain, key)): Path<(String, String)>,
) -> ApiResult<brain_core::KnowledgeItem> {
    let storage = storage(&state)?;
    let item = storage.archive_item(&brain, &key).map_err(api_error)?;
    Ok(Json(item))
}

#[derive(Debug, Deserialize)]
struct TagsBody {
    tags: Vec<String>,
}

async fn add_tags(
    State(state): State<AppState>,
    Path((brain, key)): Path<(String, String)>,
    Json(body): Json<TagsBody>,
) -> ApiResult<Vec<String>> {
    let storage = storage(&state)?;
    let mut names = Vec::new();
    for tag in body.tags {
        names = storage
            .add_item_tag(&brain, &key, &tag)
            .map_err(api_error)?;
    }
    if names.is_empty() {
        names = storage.get_item(&brain, &key).map_err(api_error)?.tags;
    }
    Ok(Json(names))
}

async fn remove_tag(
    State(state): State<AppState>,
    Path((brain, key, tag)): Path<(String, String, String)>,
) -> ApiResult<Vec<String>> {
    let storage = storage(&state)?;
    let names = storage
        .remove_item_tag(&brain, &key, &tag)
        .map_err(api_error)?;
    Ok(Json(names))
}

#[derive(Debug, Deserialize)]
struct RelationBody {
    source: String,
    target: String,
    relation: Option<String>,
    confidence: Option<f64>,
    origin: Option<String>,
}

async fn create_relation(
    State(state): State<AppState>,
    Path(brain): Path<String>,
    Json(body): Json<RelationBody>,
) -> ApiResult<brain_core::KnowledgeRelation> {
    let storage = storage(&state)?;
    let relation = match body.relation.as_deref() {
        Some(value) => parse_value::<RelationType>(value)?,
        None => RelationType::RelatedTo,
    };
    let origin = match body.origin.as_deref() {
        Some(value) => parse_value::<RelationOrigin>(value)?,
        None => RelationOrigin::Manual,
    };
    let relation = storage
        .add_relation(
            &brain,
            &body.source,
            &body.target,
            relation,
            body.confidence.unwrap_or(1.0),
            origin,
        )
        .map_err(api_error)?;
    Ok(Json(relation))
}

#[derive(Debug, Deserialize)]
struct RelationQuery {
    item: String,
}

async fn list_relations(
    State(state): State<AppState>,
    Path(brain): Path<String>,
    Query(query): Query<RelationQuery>,
) -> ApiResult<Vec<brain_core::KnowledgeRelation>> {
    let storage = storage(&state)?;
    let relations = storage
        .item_relations(&brain, &query.item)
        .map_err(api_error)?;
    Ok(Json(relations))
}

async fn delete_relation(
    State(state): State<AppState>,
    Path((brain, id)): Path<(String, String)>,
) -> ApiResult<Value> {
    let storage = storage(&state)?;
    storage.delete_relation(&brain, &id).map_err(api_error)?;
    Ok(Json(json!({"deleted": id})))
}

#[derive(Debug, Deserialize)]
struct SessionBody {
    goal: String,
    agent: Option<String>,
    client: Option<String>,
}

async fn create_session(
    State(state): State<AppState>,
    Path(brain): Path<String>,
    Json(body): Json<SessionBody>,
) -> ApiResult<Session> {
    let storage = storage(&state)?;
    let session = storage
        .start_session(
            &brain,
            &body.goal,
            body.agent.as_deref(),
            body.client.as_deref(),
        )
        .map_err(api_error)?;
    Ok(Json(session))
}

async fn get_session(
    State(state): State<AppState>,
    Path((brain, id)): Path<(String, String)>,
) -> ApiResult<Value> {
    let storage = storage(&state)?;
    let brain_id = storage.get_brain(&brain).map_err(api_error)?.id;
    let session = storage.get_session(&id).map_err(api_error)?;
    if session.brain_id != brain_id {
        return Err((
            StatusCode::NOT_FOUND,
            Json(json!({"error": "not_found", "message": "la sesión no pertenece al brain"})),
        ));
    }
    let events = storage.list_session_events(&id).map_err(api_error)?;
    let summaries = storage.session_summaries(&id).map_err(api_error)?;
    Ok(Json(json!({
        "session": session,
        "events": events,
        "summaries": summaries,
    })))
}

#[derive(Debug, Deserialize)]
struct SessionEventBody {
    kind: String,
    #[serde(default)]
    payload: Value,
}

async fn add_session_event(
    State(state): State<AppState>,
    Path((brain, id)): Path<(String, String)>,
    Json(body): Json<SessionEventBody>,
) -> ApiResult<brain_core::SessionEvent> {
    let storage = storage(&state)?;
    ensure_session_brain(&storage, &brain, &id)?;
    let event = storage
        .add_session_event(&id, &body.kind, body.payload)
        .map_err(api_error)?;
    Ok(Json(event))
}

#[derive(Debug, Deserialize)]
struct SessionSummaryBody {
    goal: Option<String>,
    #[serde(default)]
    done: Vec<String>,
    #[serde(default)]
    discovered: Vec<String>,
    #[serde(default)]
    decided: Vec<String>,
    #[serde(default)]
    pending: Vec<String>,
    notes: Option<String>,
    close: Option<bool>,
}

async fn session_summary(
    State(state): State<AppState>,
    Path((brain, id)): Path<(String, String)>,
    Json(body): Json<SessionSummaryBody>,
) -> ApiResult<brain_core::SessionSummary> {
    let storage = storage(&state)?;
    ensure_session_brain(&storage, &brain, &id)?;
    let summary = storage
        .record_session_summary(
            &id,
            SessionSummaryInput {
                goal: body.goal.unwrap_or_default(),
                done: body.done,
                discovered: body.discovered,
                decided: body.decided,
                pending: body.pending,
                notes: body.notes.unwrap_or_default(),
            },
            body.close.unwrap_or(true),
        )
        .map_err(api_error)?;
    Ok(Json(summary))
}

async fn close_session(
    State(state): State<AppState>,
    Path((brain, id)): Path<(String, String)>,
    Json(body): Json<SessionSummaryBody>,
) -> ApiResult<brain_core::SessionSummary> {
    let storage = storage(&state)?;
    ensure_session_brain(&storage, &brain, &id)?;
    let summary = storage
        .close_session(
            &id,
            SessionSummaryInput {
                goal: body.goal.unwrap_or_default(),
                done: body.done,
                discovered: body.discovered,
                decided: body.decided,
                pending: body.pending,
                notes: body.notes.unwrap_or_default(),
            },
        )
        .map_err(api_error)?;
    Ok(Json(summary))
}

fn ensure_session_brain(storage: &Storage, brain: &str, session: &str) -> Result<(), ApiError> {
    let brain_id = storage.get_brain(brain).map_err(api_error)?.id;
    let session = storage.get_session(session).map_err(api_error)?;
    if session.brain_id != brain_id {
        return Err((
            StatusCode::NOT_FOUND,
            Json(json!({"error": "not_found", "message": "la sesión no pertenece al brain"})),
        ));
    }
    Ok(())
}

fn storage(state: &AppState) -> Result<Storage, ApiError> {
    Storage::open(&state.db_path).map_err(api_error)
}

async fn save_with_auto_relate<F>(
    db_path: PathBuf,
    brain: String,
    auto_relate: Option<AutoRelateOptions>,
    build: F,
) -> Result<brain_core::KnowledgeItem, ApiError>
where
    F: FnOnce(&Storage) -> Result<brain_core::KnowledgeItem, ApiError> + Send + 'static,
{
    tokio::task::spawn_blocking(move || {
        let storage = Storage::open(&db_path).map_err(api_error)?;
        let item = build(&storage)?;
        if let Some(options) = auto_relate
            && let Err(error) = storage.auto_relate_new_item(&brain, &item.id, &options)
        {
            eprintln!("auto-relate: {error}");
        }
        Ok(item)
    })
    .await
    .map_err(|error| {
        (
            StatusCode::INTERNAL_SERVER_ERROR,
            Json(json!({
                "error": "internal",
                "message": format!("tarea de guardado falló: {error}")
            })),
        )
    })?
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

    pub(super) fn setup() -> (AppState, tempfile::TempDir) {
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

        let (status, _) = call(
            app.clone(),
            "GET",
            "/api/v1/brains",
            Some("incorrecto"),
            None,
        )
        .await;
        assert_eq!(status, StatusCode::UNAUTHORIZED);

        let (status, body) = call(app, "GET", "/api/v1/brains", Some("secret"), None).await;
        assert_eq!(status, StatusCode::OK);
        assert_eq!(body[0]["slug"], "demo");
    }

    #[tokio::test]
    async fn writes_items_relations_sessions_and_tags() {
        let (state, _dir) = setup();
        let app = router(state);

        let (status, item) = call(
            app.clone(),
            "POST",
            "/api/v1/brains/demo/items",
            Some("secret"),
            Some(json!({
                "kind": "decision",
                "title": "Usar X",
                "content": "cuerpo",
                "rationale": "porque",
                "alternatives": ["a"],
                "consequences": "c"
            })),
        )
        .await;
        assert_eq!(status, StatusCode::OK);
        assert_eq!(item["revision"], 1);

        let (status, updated) = call(
            app.clone(),
            "PATCH",
            "/api/v1/brains/demo/items/usar-x",
            Some("secret"),
            Some(json!({"expected_revision": 1, "rationale": "nueva razón"})),
        )
        .await;
        assert_eq!(status, StatusCode::OK);
        assert_eq!(updated["revision"], 2);

        let (status, _) = call(
            app.clone(),
            "PATCH",
            "/api/v1/brains/demo/items/usar-x",
            Some("secret"),
            Some(json!({"expected_revision": 1, "content": "otro"})),
        )
        .await;
        assert_eq!(status, StatusCode::CONFLICT);

        let (status, tags) = call(
            app.clone(),
            "POST",
            "/api/v1/brains/demo/items/usar-x/tags",
            Some("secret"),
            Some(json!({"tags": ["api", "brain"]})),
        )
        .await;
        assert_eq!(status, StatusCode::OK);
        assert!(tags.as_array().unwrap().iter().any(|tag| tag == "api"));

        let (status, tags) = call(
            app.clone(),
            "DELETE",
            "/api/v1/brains/demo/items/usar-x/tags/api",
            Some("secret"),
            None,
        )
        .await;
        assert_eq!(status, StatusCode::OK);
        assert!(!tags.as_array().unwrap().iter().any(|tag| tag == "api"));

        let (status, relation) = call(
            app.clone(),
            "POST",
            "/api/v1/brains/demo/relations",
            Some("secret"),
            Some(json!({"source": "memoria", "target": "usar-x"})),
        )
        .await;
        assert_eq!(status, StatusCode::OK);
        let relation_id = relation["id"].as_str().unwrap().to_string();

        let (status, relations) = call(
            app.clone(),
            "GET",
            "/api/v1/brains/demo/relations?item=memoria",
            Some("secret"),
            None,
        )
        .await;
        assert_eq!(status, StatusCode::OK);
        assert_eq!(relations.as_array().unwrap().len(), 1);

        let (status, _) = call(
            app.clone(),
            "DELETE",
            &format!("/api/v1/brains/demo/relations/{relation_id}"),
            Some("secret"),
            None,
        )
        .await;
        assert_eq!(status, StatusCode::OK);

        let (status, session) = call(
            app.clone(),
            "POST",
            "/api/v1/brains/demo/sessions",
            Some("secret"),
            Some(json!({"goal": "probar escritura"})),
        )
        .await;
        assert_eq!(status, StatusCode::OK);
        let session_id = session["id"].as_str().unwrap().to_string();

        let (status, event) = call(
            app.clone(),
            "POST",
            &format!("/api/v1/brains/demo/sessions/{session_id}/events"),
            Some("secret"),
            Some(json!({"kind": "note", "payload": {"text": "uno"}})),
        )
        .await;
        assert_eq!(status, StatusCode::OK);
        assert_eq!(event["seq"], 1);

        let (status, _) = call(
            app.clone(),
            "POST",
            &format!("/api/v1/brains/demo/sessions/{session_id}/summary"),
            Some("secret"),
            Some(json!({"done": ["avance"], "close": false})),
        )
        .await;
        assert_eq!(status, StatusCode::OK);

        let (status, detail) = call(
            app.clone(),
            "GET",
            &format!("/api/v1/brains/demo/sessions/{session_id}"),
            Some("secret"),
            None,
        )
        .await;
        assert_eq!(status, StatusCode::OK);
        assert_eq!(detail["session"]["status"], "open");
        assert_eq!(detail["events"].as_array().unwrap().len(), 1);

        let (status, _) = call(
            app.clone(),
            "POST",
            &format!("/api/v1/brains/demo/sessions/{session_id}/close"),
            Some("secret"),
            Some(json!({"pending": ["seguir"]})),
        )
        .await;
        assert_eq!(status, StatusCode::OK);

        let (status, archived) = call(
            app,
            "POST",
            "/api/v1/brains/demo/items/usar-x/archive",
            Some("secret"),
            None,
        )
        .await;
        assert_eq!(status, StatusCode::OK);
        assert_eq!(archived["status"], "archived");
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
