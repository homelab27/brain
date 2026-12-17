//! Servidor MCP de Brain sobre STDIO.

use std::net::SocketAddr;
use std::path::PathBuf;
use std::sync::Arc;

use anyhow::Result;
use axum::{
    Router,
    extract::State,
    http::{HeaderMap, StatusCode, header},
    response::{IntoResponse, Response},
    routing::any,
};
use brain_core::{
    BrainError, ContextRequest, GeneratedItem, ItemSource, ItemStatus, KnowledgeItem,
    KnowledgeType, Priority, RelationOrigin, RelationType, SessionStatus, SessionSummaryInput,
    constant_time_eq,
};
use brain_storage::{
    AutoRelateOptions, ItemDetails, NewItem, SearchOptions, Storage, UpdateDetails, UpdateItem,
};
use rmcp::{
    ErrorData as McpError, ServerHandler, ServiceExt,
    handler::server::{router::tool::ToolRouter, wrapper::Parameters},
    model::*,
    schemars, tool, tool_handler, tool_router,
    transport::streamable_http_server::{
        StreamableHttpServerConfig, StreamableHttpService, session::local::LocalSessionManager,
    },
};
use serde::Deserialize;
use serde_json::json;
use tower::ServiceExt as TowerServiceExt;

#[derive(Clone)]
pub struct BrainServer {
    #[allow(dead_code)]
    tool_router: ToolRouter<BrainServer>,
    db_path: PathBuf,
    default_brain: Option<String>,
    embeddings: EmbeddingsOptions,
    auto_relate: Option<AutoRelateOptions>,
}

#[derive(Clone, Debug)]
pub struct EmbeddingsOptions {
    pub mode: String,
    pub model: String,
    pub base_url: String,
    pub api_key_env: String,
    pub dimensions: u32,
}

impl EmbeddingsOptions {
    pub fn from_parts(
        mode: &str,
        model: &str,
        base_url: &str,
        api_key_env: &str,
        dimensions: u32,
    ) -> Self {
        Self {
            mode: mode.to_string(),
            model: model.to_string(),
            base_url: base_url.to_string(),
            api_key_env: api_key_env.to_string(),
            dimensions,
        }
    }

    fn client(&self) -> Result<brain_embeddings::EmbeddingConfig, String> {
        brain_embeddings::EmbeddingConfig::from_settings(
            &self.mode,
            &self.model,
            &self.base_url,
            &self.api_key_env,
            self.dimensions,
        )
        .map_err(|error| error.to_string())
    }
}

impl Default for EmbeddingsOptions {
    fn default() -> Self {
        Self::from_parts("disabled", "", "", "BRAIN_EMBEDDINGS_API_KEY", 0)
    }
}

#[derive(Debug, Deserialize, schemars::JsonSchema)]
pub struct SearchParams {
    pub query: String,
    pub brain: Option<String>,
    pub kind: Option<String>,
    pub status: Option<String>,
    #[serde(default)]
    pub tags: Vec<String>,
    #[serde(default = "default_limit")]
    pub limit: usize,
    /// Modo de búsqueda: lexical (BM25, por defecto), vector o hybrid.
    pub mode: Option<String>,
}

#[derive(Debug, Deserialize, schemars::JsonSchema)]
pub struct GetParams {
    pub item: String,
    pub brain: Option<String>,
}

#[derive(Debug, Deserialize, schemars::JsonSchema)]
pub struct RememberParams {
    pub text: String,
    pub title: Option<String>,
    pub summary: Option<String>,
    pub brain: Option<String>,
    #[serde(default)]
    pub tags: Vec<String>,
}

#[derive(Debug, Deserialize, schemars::JsonSchema)]
pub struct DecisionParams {
    pub title: String,
    pub rationale: Option<String>,
    pub brain: Option<String>,
    #[serde(default)]
    pub alternatives: Vec<String>,
    pub consequences: Option<String>,
}

#[derive(Debug, Deserialize, schemars::JsonSchema)]
pub struct DiscoveryParams {
    pub title: String,
    pub evidence: Option<String>,
    pub confidence: Option<f64>,
    pub brain: Option<String>,
}

#[derive(Debug, Deserialize, schemars::JsonSchema)]
pub struct CorrectionParams {
    pub title: String,
    pub context: Option<String>,
    pub solution: Option<String>,
    pub prevents: Option<String>,
    pub brain: Option<String>,
}

#[derive(Debug, Deserialize, schemars::JsonSchema)]
pub struct SessionStartParams {
    pub goal: String,
    pub brain: Option<String>,
    pub agent: Option<String>,
    pub client: Option<String>,
}

#[derive(Debug, Deserialize, schemars::JsonSchema)]
pub struct ScanParams {
    pub path: Option<String>,
    pub brain: Option<String>,
}

#[derive(Debug, Deserialize, schemars::JsonSchema)]
pub struct SymbolSearchParams {
    pub query: String,
    pub brain: Option<String>,
    pub limit: Option<usize>,
}

#[derive(Debug, Deserialize, schemars::JsonSchema)]
pub struct PrepareGenerationParams {
    pub kind: String,
    pub task: String,
    pub brain: Option<String>,
    pub budget_tokens: Option<u32>,
    pub include_code: Option<bool>,
}

#[derive(Debug, Deserialize, schemars::JsonSchema)]
pub struct SubmitGenerationParams {
    pub job: String,
    pub brain: Option<String>,
    pub items: Vec<SubmitItem>,
}

#[derive(Debug, Deserialize, schemars::JsonSchema)]
pub struct SubmitItem {
    pub kind: String,
    pub title: String,
    pub slug: Option<String>,
    #[serde(default)]
    pub summary: String,
    #[serde(default)]
    pub content: String,
    #[serde(default)]
    pub tags: Vec<String>,
    pub card_type: Option<String>,
    pub priority: Option<String>,
}

#[derive(Debug, Deserialize, schemars::JsonSchema)]
pub struct JobParams {
    pub job: String,
    pub brain: Option<String>,
}

#[derive(Debug, Deserialize, schemars::JsonSchema)]
pub struct DoctorParams {
    pub brain: Option<String>,
}

#[derive(Debug, Deserialize, schemars::JsonSchema)]
pub struct CuratorListParams {
    pub brain: Option<String>,
    pub status: Option<String>,
    pub limit: Option<usize>,
}

#[derive(Debug, Deserialize, schemars::JsonSchema)]
pub struct ContextParams {
    pub task: String,
    pub brain: Option<String>,
    pub budget_tokens: Option<u32>,
    pub branch: Option<String>,
    pub commit: Option<String>,
    pub include_code: Option<bool>,
    pub max_candidates: Option<usize>,
}

#[derive(Debug, Deserialize, schemars::JsonSchema)]
pub struct ImpactParams {
    pub target: String,
    pub brain: Option<String>,
    pub depth: Option<u32>,
    pub direction: Option<String>,
}

#[derive(Debug, Deserialize, schemars::JsonSchema)]
pub struct UpdateParams {
    pub item: String,
    pub expected_revision: Option<u32>,
    pub title: Option<String>,
    pub summary: Option<String>,
    pub content: Option<String>,
    pub status: Option<String>,
    pub priority: Option<String>,
    pub rationale: Option<String>,
    pub alternatives: Option<Vec<String>>,
    pub consequences: Option<String>,
    pub context: Option<String>,
    pub solution: Option<String>,
    pub prevents: Option<String>,
    pub brain: Option<String>,
}

#[derive(Debug, Deserialize, schemars::JsonSchema)]
pub struct RelateParams {
    pub source: String,
    pub target: String,
    pub relation: Option<String>,
    pub confidence: Option<f64>,
    pub origin: Option<String>,
    pub brain: Option<String>,
}

#[derive(Debug, Deserialize, schemars::JsonSchema)]
pub struct RelationsParams {
    pub item: String,
    pub brain: Option<String>,
}

#[derive(Debug, Deserialize, schemars::JsonSchema)]
pub struct RelationUpdateParams {
    pub id: String,
    pub relation_type: Option<String>,
    pub confidence: Option<f64>,
    pub brain: Option<String>,
}

#[derive(Debug, Deserialize, schemars::JsonSchema)]
pub struct RelationDeleteParams {
    pub id: String,
    pub brain: Option<String>,
}

#[derive(Debug, Deserialize, schemars::JsonSchema)]
pub struct SessionListParams {
    pub brain: Option<String>,
    pub status: Option<String>,
    pub limit: Option<usize>,
    pub offset: Option<usize>,
}

#[derive(Debug, Deserialize, schemars::JsonSchema)]
pub struct SessionGetParams {
    pub session: String,
    pub brain: Option<String>,
}

#[derive(Debug, Deserialize, schemars::JsonSchema)]
pub struct SessionSummaryParams {
    pub session: String,
    pub brain: Option<String>,
    pub goal: Option<String>,
    #[serde(default)]
    pub done: Vec<String>,
    #[serde(default)]
    pub discovered: Vec<String>,
    #[serde(default)]
    pub decided: Vec<String>,
    #[serde(default)]
    pub pending: Vec<String>,
    pub notes: Option<String>,
    pub close: Option<bool>,
}

#[derive(Debug, Deserialize, schemars::JsonSchema)]
pub struct SessionCloseParams {
    pub session: String,
    pub brain: Option<String>,
    pub goal: Option<String>,
    #[serde(default)]
    pub done: Vec<String>,
    #[serde(default)]
    pub discovered: Vec<String>,
    #[serde(default)]
    pub decided: Vec<String>,
    #[serde(default)]
    pub pending: Vec<String>,
    pub notes: Option<String>,
}

fn default_limit() -> usize {
    20
}

#[tool_router]
impl BrainServer {
    pub fn new(
        db_path: PathBuf,
        default_brain: Option<String>,
        embeddings: EmbeddingsOptions,
    ) -> Self {
        Self {
            tool_router: Self::tool_router(),
            db_path,
            default_brain,
            embeddings,
            auto_relate: None,
        }
    }

    pub fn with_auto_relate(mut self, options: Option<AutoRelateOptions>) -> Self {
        self.auto_relate = options;
        self
    }

    fn storage(&self) -> Result<Storage, McpError> {
        Storage::open(&self.db_path).map_err(internal)
    }

    fn brain(&self, requested: Option<String>) -> Result<String, McpError> {
        requested
            .or_else(|| self.default_brain.clone())
            .ok_or_else(|| {
                McpError::invalid_params("indica --brain o configura default_brain", None)
            })
    }

    #[tool(description = "Lista los brains disponibles")]
    fn brain_list(&self) -> Result<CallToolResult, McpError> {
        let storage = self.storage()?;
        let brains = storage.list_brains(true).map_err(internal)?;
        success_json(&brains)
    }

    #[tool(
        description = "Busca conocimiento en un brain: lexical (BM25, por defecto), vector o hybrid"
    )]
    async fn brain_search(
        &self,
        Parameters(params): Parameters<SearchParams>,
    ) -> Result<CallToolResult, McpError> {
        let storage = self.storage()?;
        let brain = self.brain(params.brain)?;
        let mode = parse_mode(params.mode.as_deref())?;
        let options = SearchOptions {
            kind: params
                .kind
                .as_deref()
                .map(parse_param::<KnowledgeType>)
                .transpose()?,
            status: params
                .status
                .as_deref()
                .map(parse_param::<ItemStatus>)
                .transpose()?,
            tags: params.tags,
            limit: params.limit,
        };

        match mode {
            SearchMode::Lexical => {
                let hits = storage
                    .search_items(&brain, &params.query, options)
                    .map_err(internal)?;
                let values: Vec<serde_json::Value> = hits
                    .iter()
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
                            "reason": "lexical",
                            "graph": false,
                        })
                    })
                    .collect();
                success_json(&values)
            }
            SearchMode::Vector => {
                let client = self
                    .embeddings
                    .client()
                    .map_err(|error| McpError::invalid_params(error, None))?;
                let profile = storage
                    .latest_embedding_profile(&brain)
                    .map_err(internal)?
                    .ok_or_else(|| {
                        McpError::invalid_params(
                            "no hay índice de embeddings; ejecuta brain embeddings build",
                            None,
                        )
                    })?;
                let vector = embed_query(client, params.query.clone()).await?;
                let hits = storage
                    .vector_search_filtered(&brain, &profile.id, &vector, &options)
                    .map_err(internal)?;
                let values: Vec<serde_json::Value> = hits
                    .iter()
                    .filter_map(|(id, score)| {
                        storage.get_item(&brain, id).ok().map(|item| {
                            json!({
                                "id": item.id,
                                "kind": item.kind.as_str(),
                                "slug": item.slug,
                                "title": item.title,
                                "summary": item.summary,
                                "status": item.status.as_str(),
                                "score": score,
                                "snippet": "",
                                "tags": item.tags,
                                "reason": "vector",
                                "graph": false,
                                "lexical_score": 0.0,
                                "vector_score": score,
                            })
                        })
                    })
                    .collect();
                success_json(&values)
            }
            SearchMode::Hybrid => {
                let profile_id = storage
                    .latest_embedding_profile(&brain)
                    .map_err(internal)?
                    .map(|profile| profile.id);
                let mut vector = None;
                let (effective_mode, warning) = match self.embeddings.mode.as_str() {
                    "local" | "remote" => match self.embeddings.client() {
                        Ok(client) => {
                            if profile_id.is_some() {
                                vector = Some(embed_query(client, params.query.clone()).await?);
                                ("hybrid", None)
                            } else {
                                (
                                    "hybrid_lexical_graph",
                                    Some(
                                        "sin índice de embeddings; se usa BM25 + grafo".to_string(),
                                    ),
                                )
                            }
                        }
                        Err(error) => ("hybrid_lexical_graph", Some(error)),
                    },
                    "agent" => (
                        "hybrid_lexical_graph_agent",
                        Some("el modo agent no aporta embeddings; se usa BM25 + grafo".to_string()),
                    ),
                    _ => (
                        "hybrid_lexical_graph",
                        Some("embeddings deshabilitados; se usa BM25 + grafo".to_string()),
                    ),
                };
                let hits = storage
                    .hybrid_search(
                        &brain,
                        &params.query,
                        vector.as_deref(),
                        profile_id.as_deref(),
                        options,
                        true,
                    )
                    .map_err(internal)?;
                let values: Vec<serde_json::Value> = hits
                    .iter()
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
                            "reason": hit.reason,
                            "graph": hit.graph,
                            "lexical_score": hit.lexical_score,
                            "vector_score": hit.vector_score,
                        })
                    })
                    .collect();
                match warning {
                    Some(warning) => success_json_with_note(
                        &values,
                        &format!("AVISO: {warning} (modo {effective_mode})"),
                    ),
                    None => success_json(&values),
                }
            }
        }
    }

    #[tool(description = "Obtiene un item de conocimiento por id o slug")]
    fn brain_get(
        &self,
        Parameters(params): Parameters<GetParams>,
    ) -> Result<CallToolResult, McpError> {
        let storage = self.storage()?;
        let brain = self.brain(params.brain)?;
        let item = storage.get_item(&brain, &params.item).map_err(internal)?;
        success_json(&item)
    }

    #[tool(description = "Guarda una memoria en el brain")]
    async fn brain_remember(
        &self,
        Parameters(params): Parameters<RememberParams>,
    ) -> Result<CallToolResult, McpError> {
        let RememberParams {
            text,
            title,
            summary,
            brain,
            tags,
        } = params;
        let brain = self.brain(brain)?;
        let item = save_with_auto_relate(
            self.db_path.clone(),
            brain.clone(),
            self.auto_relate.clone(),
            move |storage| {
                let title = title.unwrap_or_else(|| "Memoria".to_string());
                let summary = summary.unwrap_or_else(|| text.chars().take(200).collect());
                let mut input = NewItem::new(KnowledgeType::Memory, &title, &text);
                input.summary = &summary;
                input.tags = tags;
                input.source = ItemSource::Agent;
                storage.create_item(&brain, input).map_err(internal)
            },
        )
        .await?;
        success_json(&item)
    }

    #[tool(description = "Guarda una decisión técnica con alternativas y consecuencias")]
    async fn brain_decision(
        &self,
        Parameters(params): Parameters<DecisionParams>,
    ) -> Result<CallToolResult, McpError> {
        let DecisionParams {
            title,
            rationale,
            brain,
            alternatives,
            consequences,
        } = params;
        let brain = self.brain(brain)?;
        let item = save_with_auto_relate(
            self.db_path.clone(),
            brain.clone(),
            self.auto_relate.clone(),
            move |storage| {
                let rationale = rationale.unwrap_or_default();
                let consequences = consequences.unwrap_or_default();
                let summary: String = rationale.chars().take(200).collect();
                let mut input = NewItem::new(KnowledgeType::Decision, &title, &rationale);
                input.summary = &summary;
                input.source = ItemSource::Agent;
                input.details = ItemDetails::Decision {
                    rationale: &rationale,
                    alternatives: &alternatives,
                    consequences: &consequences,
                };
                storage.create_item(&brain, input).map_err(internal)
            },
        )
        .await?;
        success_json(&item)
    }

    #[tool(description = "Guarda un descubrimiento con evidencia y confianza")]
    async fn brain_discovery(
        &self,
        Parameters(params): Parameters<DiscoveryParams>,
    ) -> Result<CallToolResult, McpError> {
        let DiscoveryParams {
            title,
            evidence,
            confidence,
            brain,
        } = params;
        let brain = self.brain(brain)?;
        let item = save_with_auto_relate(
            self.db_path.clone(),
            brain.clone(),
            self.auto_relate.clone(),
            move |storage| {
                let evidence = evidence.unwrap_or_default();
                let summary: String = evidence.chars().take(200).collect();
                let mut input = NewItem::new(KnowledgeType::Discovery, &title, &evidence);
                input.summary = &summary;
                input.source = ItemSource::Agent;
                input.details = ItemDetails::Discovery {
                    evidence: &evidence,
                    confidence: confidence.unwrap_or(0.5),
                };
                storage.create_item(&brain, input).map_err(internal)
            },
        )
        .await?;
        success_json(&item)
    }

    #[tool(description = "Guarda una corrección con contexto y solución")]
    async fn brain_correction(
        &self,
        Parameters(params): Parameters<CorrectionParams>,
    ) -> Result<CallToolResult, McpError> {
        let CorrectionParams {
            title,
            context,
            solution,
            prevents,
            brain,
        } = params;
        let brain = self.brain(brain)?;
        let item = save_with_auto_relate(
            self.db_path.clone(),
            brain.clone(),
            self.auto_relate.clone(),
            move |storage| {
                let context = context.unwrap_or_default();
                let solution = solution.unwrap_or_default();
                let prevents = prevents.unwrap_or_default();
                let summary: String = solution.chars().take(200).collect();
                let mut input = NewItem::new(KnowledgeType::Correction, &title, &solution);
                input.summary = &summary;
                input.source = ItemSource::Agent;
                input.details = ItemDetails::Correction {
                    context: &context,
                    solution: &solution,
                    prevents: &prevents,
                };
                storage.create_item(&brain, input).map_err(internal)
            },
        )
        .await?;
        success_json(&item)
    }

    #[tool(description = "Actualiza un item con revisión optimista y campos tipados según su tipo")]
    fn brain_update(
        &self,
        Parameters(params): Parameters<UpdateParams>,
    ) -> Result<CallToolResult, McpError> {
        let storage = self.storage()?;
        let brain = self.brain(params.brain)?;
        let status = params
            .status
            .as_deref()
            .map(parse_param::<ItemStatus>)
            .transpose()?;
        let priority = params
            .priority
            .as_deref()
            .map(parse_param::<Priority>)
            .transpose()?;
        let input = UpdateItem {
            title: params.title.as_deref(),
            summary: params.summary.as_deref(),
            content: params.content.as_deref(),
            status,
            priority,
            expected_revision: params.expected_revision,
            details: UpdateDetails {
                rationale: params.rationale.as_deref(),
                alternatives: params.alternatives.as_deref(),
                consequences: params.consequences.as_deref(),
                context: params.context.as_deref(),
                solution: params.solution.as_deref(),
                prevents: params.prevents.as_deref(),
            },
        };
        let item = storage
            .update_item(&brain, &params.item, input)
            .map_err(update_error)?;
        success_json(&item)
    }

    #[tool(description = "Crea una relación tipada entre dos items del mismo brain")]
    fn brain_relate(
        &self,
        Parameters(params): Parameters<RelateParams>,
    ) -> Result<CallToolResult, McpError> {
        let storage = self.storage()?;
        let brain = self.brain(params.brain)?;
        let relation = match params.relation.as_deref() {
            Some(value) => parse_param::<RelationType>(value)?,
            None => RelationType::RelatedTo,
        };
        let origin = match params.origin.as_deref() {
            Some(value) => parse_param::<RelationOrigin>(value)?,
            None => RelationOrigin::Agent,
        };
        let relation = storage
            .add_relation(
                &brain,
                &params.source,
                &params.target,
                relation,
                params.confidence.unwrap_or(1.0),
                origin,
            )
            .map_err(internal)?;
        success_json(&relation)
    }

    #[tool(description = "Lista las relaciones de un item, en cualquier dirección")]
    fn brain_relations(
        &self,
        Parameters(params): Parameters<RelationsParams>,
    ) -> Result<CallToolResult, McpError> {
        let storage = self.storage()?;
        let brain = self.brain(params.brain)?;
        let relations = storage
            .item_relations(&brain, &params.item)
            .map_err(internal)?;
        success_json(&relations)
    }

    #[tool(description = "Actualiza el tipo o la confianza de una relación")]
    fn brain_relation_update(
        &self,
        Parameters(params): Parameters<RelationUpdateParams>,
    ) -> Result<CallToolResult, McpError> {
        let storage = self.storage()?;
        let brain = self.brain(params.brain)?;
        let relation_type = params
            .relation_type
            .as_deref()
            .map(parse_param::<RelationType>)
            .transpose()?;
        let relation = storage
            .update_relation(&brain, &params.id, relation_type, params.confidence)
            .map_err(internal)?;
        success_json(&relation)
    }

    #[tool(description = "Borra una relación y su arista del grafo")]
    fn brain_relation_delete(
        &self,
        Parameters(params): Parameters<RelationDeleteParams>,
    ) -> Result<CallToolResult, McpError> {
        let storage = self.storage()?;
        let brain = self.brain(params.brain)?;
        storage
            .delete_relation(&brain, &params.id)
            .map_err(internal)?;
        success_json(&json!({ "deleted": params.id }))
    }

    #[tool(description = "Escanea un repositorio y actualiza símbolos y chunks")]
    fn brain_scan(
        &self,
        Parameters(params): Parameters<ScanParams>,
    ) -> Result<CallToolResult, McpError> {
        let storage = self.storage()?;
        let brain = self.brain(params.brain)?;
        let root = params
            .path
            .map(PathBuf::from)
            .unwrap_or_else(|| std::env::current_dir().unwrap_or_else(|_| PathBuf::from(".")));
        let repository = storage
            .ensure_repository(&brain, &root, None)
            .map_err(internal)?;
        let hashes = storage.file_hashes(&repository.id).map_err(internal)?;
        let output = brain_scanner::scan(&root, &hashes).map_err(internal)?;
        let report = storage
            .store_scan(&brain, &root, &output.files, output.skipped)
            .map_err(internal)?;
        success_json(&report)
    }

    #[tool(description = "Busca símbolos de código por nombre")]
    fn brain_symbol_search(
        &self,
        Parameters(params): Parameters<SymbolSearchParams>,
    ) -> Result<CallToolResult, McpError> {
        let storage = self.storage()?;
        let brain = self.brain(params.brain)?;
        let hits = storage
            .search_symbols(&brain, &params.query, params.limit.unwrap_or(20))
            .map_err(internal)?;
        success_json(&hits)
    }

    #[tool(description = "Prepara un job de generación con contexto y schema")]
    fn generation_prepare(
        &self,
        Parameters(params): Parameters<PrepareGenerationParams>,
    ) -> Result<CallToolResult, McpError> {
        let storage = self.storage()?;
        let brain = self.brain(params.brain)?;
        let (job, context) = storage
            .prepare_generation(
                &brain,
                &params.kind,
                &params.task,
                params.budget_tokens.unwrap_or(6000),
                params.include_code.unwrap_or(true),
            )
            .map_err(internal)?;
        success_json(&json!({"job": job, "context": context}))
    }

    #[tool(description = "Entrega items generados para un job de generación")]
    fn generation_submit(
        &self,
        Parameters(params): Parameters<SubmitGenerationParams>,
    ) -> Result<CallToolResult, McpError> {
        let storage = self.storage()?;
        let brain = self.brain(params.brain)?;
        let items: Vec<GeneratedItem> = params
            .items
            .into_iter()
            .map(|item| GeneratedItem {
                kind: item.kind,
                title: item.title,
                slug: item.slug,
                summary: item.summary,
                content: item.content,
                tags: item.tags,
                card_type: item.card_type,
                priority: item.priority,
            })
            .collect();
        let job = storage
            .submit_generation(&brain, &params.job, &items)
            .map_err(internal)?;
        success_json(&job)
    }

    #[tool(description = "Consulta el estado de un job de generación")]
    fn generation_status(
        &self,
        Parameters(params): Parameters<JobParams>,
    ) -> Result<CallToolResult, McpError> {
        let storage = self.storage()?;
        let brain = self.brain(params.brain)?;
        let job = storage
            .get_generation_job(&brain, &params.job)
            .map_err(internal)?;
        success_json(&job)
    }

    #[tool(description = "Cancela un job de generación pendiente")]
    fn generation_cancel(
        &self,
        Parameters(params): Parameters<JobParams>,
    ) -> Result<CallToolResult, McpError> {
        let storage = self.storage()?;
        let brain = self.brain(params.brain)?;
        let job = storage
            .cancel_generation(&brain, &params.job)
            .map_err(internal)?;
        success_json(&job)
    }

    #[tool(description = "Ejecuta el Doctor y devuelve sus hallazgos")]
    fn doctor_run(
        &self,
        Parameters(params): Parameters<DoctorParams>,
    ) -> Result<CallToolResult, McpError> {
        let storage = self.storage()?;
        let brain = self.brain(params.brain)?;
        let report = storage.run_doctor(&brain).map_err(internal)?;
        success_json(&report)
    }

    #[tool(description = "Devuelve el último informe del Doctor")]
    fn doctor_report(
        &self,
        Parameters(params): Parameters<DoctorParams>,
    ) -> Result<CallToolResult, McpError> {
        let storage = self.storage()?;
        let brain = self.brain(params.brain)?;
        let report = storage.latest_doctor_report(&brain).map_err(internal)?;
        success_json(&report)
    }

    #[tool(description = "Ejecuta el Curator y genera propuestas de mantenimiento")]
    fn curator_run(
        &self,
        Parameters(params): Parameters<DoctorParams>,
    ) -> Result<CallToolResult, McpError> {
        let storage = self.storage()?;
        let brain = self.brain(params.brain)?;
        let proposals = storage.run_curator(&brain).map_err(internal)?;
        success_json(&proposals)
    }

    #[tool(description = "Lista las propuestas pendientes del Curator")]
    fn curator_proposals(
        &self,
        Parameters(params): Parameters<CuratorListParams>,
    ) -> Result<CallToolResult, McpError> {
        let storage = self.storage()?;
        let brain = self.brain(params.brain)?;
        let proposals = storage
            .list_curator_proposals(&brain, params.status.as_deref(), params.limit.unwrap_or(20))
            .map_err(internal)?;
        success_json(&proposals)
    }

    #[tool(description = "Construye un Context Pack acotado para una tarea")]
    fn brain_context(
        &self,
        Parameters(params): Parameters<ContextParams>,
    ) -> Result<CallToolResult, McpError> {
        let storage = self.storage()?;
        let brain = self.brain(params.brain)?;
        let pack = storage
            .build_context_pack(
                &brain,
                ContextRequest {
                    task: params.task,
                    budget_tokens: params.budget_tokens.unwrap_or(6000),
                    branch: params.branch,
                    commit: params.commit,
                    include_code: params.include_code.unwrap_or(true),
                    max_candidates: params.max_candidates.unwrap_or(40),
                },
            )
            .map_err(internal)?;
        success_json(&pack)
    }

    #[tool(description = "Analiza impacto o dependencias de un símbolo, archivo o módulo")]
    fn brain_impact(
        &self,
        Parameters(params): Parameters<ImpactParams>,
    ) -> Result<CallToolResult, McpError> {
        let storage = self.storage()?;
        let brain = self.brain(params.brain)?;
        let depth = params.depth.unwrap_or(3);
        let nodes = if params.direction.as_deref() == Some("dependencies") {
            storage.dependency_nodes(&brain, &params.target, depth)
        } else {
            storage.impact_nodes(&brain, &params.target, depth)
        }
        .map_err(internal)?;
        success_json(&nodes)
    }

    #[tool(description = "Inicia una sesión de trabajo en el brain")]
    fn brain_session_start(
        &self,
        Parameters(params): Parameters<SessionStartParams>,
    ) -> Result<CallToolResult, McpError> {
        let storage = self.storage()?;
        let brain = self.brain(params.brain)?;
        let session = storage
            .start_session(
                &brain,
                &params.goal,
                params.agent.as_deref(),
                params.client.as_deref(),
            )
            .map_err(internal)?;
        success_json(&session)
    }

    #[tool(description = "Lista sesiones del brain con estado y paginación")]
    fn brain_session_list(
        &self,
        Parameters(params): Parameters<SessionListParams>,
    ) -> Result<CallToolResult, McpError> {
        let storage = self.storage()?;
        let brain = self.brain(params.brain)?;
        let status = params
            .status
            .as_deref()
            .map(parse_param::<SessionStatus>)
            .transpose()?;
        let sessions = storage
            .list_sessions_page(
                &brain,
                status,
                params.limit.unwrap_or(20).min(200),
                params.offset.unwrap_or(0),
            )
            .map_err(internal)?;
        success_json(&sessions)
    }

    #[tool(description = "Obtiene una sesión con sus eventos y resúmenes")]
    fn brain_session_get(
        &self,
        Parameters(params): Parameters<SessionGetParams>,
    ) -> Result<CallToolResult, McpError> {
        let storage = self.storage()?;
        let brain = self.brain(params.brain)?;
        let brain_id = storage.get_brain(&brain).map_err(internal)?.id;
        let session = storage.get_session(&params.session).map_err(update_error)?;
        if session.brain_id != brain_id {
            return Err(McpError::invalid_params(
                "la sesión no pertenece al brain indicado",
                None,
            ));
        }
        let events = storage
            .list_session_events(&params.session)
            .map_err(internal)?;
        let summaries = storage
            .session_summaries(&params.session)
            .map_err(internal)?;
        success_json(&json!({
            "session": session,
            "events": events,
            "summaries": summaries,
        }))
    }

    #[tool(description = "Guarda el resumen de una sesión; close=false la mantiene abierta")]
    fn brain_session_summary(
        &self,
        Parameters(params): Parameters<SessionSummaryParams>,
    ) -> Result<CallToolResult, McpError> {
        let storage = self.storage()?;
        let brain = self.brain(params.brain)?;
        let brain_id = storage.get_brain(&brain).map_err(internal)?.id;
        let session = storage.get_session(&params.session).map_err(internal)?;
        if session.brain_id != brain_id {
            return Err(McpError::invalid_params(
                "la sesión no pertenece al brain indicado",
                None,
            ));
        }
        let close = params.close.unwrap_or(true);
        let summary = storage
            .record_session_summary(
                &params.session,
                SessionSummaryInput {
                    goal: params.goal.unwrap_or_default(),
                    done: params.done,
                    discovered: params.discovered,
                    decided: params.decided,
                    pending: params.pending,
                    notes: params.notes.unwrap_or_default(),
                },
                close,
            )
            .map_err(update_error)?;
        success_json(&summary)
    }

    #[tool(description = "Cierra una sesión de forma explícita e idempotente")]
    fn brain_session_close(
        &self,
        Parameters(params): Parameters<SessionCloseParams>,
    ) -> Result<CallToolResult, McpError> {
        let storage = self.storage()?;
        let brain = self.brain(params.brain)?;
        let brain_id = storage.get_brain(&brain).map_err(internal)?.id;
        let session = storage.get_session(&params.session).map_err(internal)?;
        if session.brain_id != brain_id {
            return Err(McpError::invalid_params(
                "la sesión no pertenece al brain indicado",
                None,
            ));
        }
        let summary = storage
            .close_session(
                &params.session,
                SessionSummaryInput {
                    goal: params.goal.unwrap_or_default(),
                    done: params.done,
                    discovered: params.discovered,
                    decided: params.decided,
                    pending: params.pending,
                    notes: params.notes.unwrap_or_default(),
                },
            )
            .map_err(update_error)?;
        success_json(&summary)
    }
}

#[tool_handler]
impl ServerHandler for BrainServer {
    fn get_info(&self) -> ServerConfig {
        ServerConfig::new(ServerCapabilities::builder().enable_tools().build())
            .with_server_info(Implementation::new("brain", env!("CARGO_PKG_VERSION")))
            .with_instructions(
                "Brain expone memoria y conocimiento local: brain_list, brain_search (mode: \
                 lexical|vector|hybrid), brain_get, brain_remember, brain_decision, \
                 brain_discovery, brain_correction, brain_update, brain_relate, brain_relations, \
                 brain_relation_update, brain_relation_delete, brain_scan, \
                 brain_symbol_search, brain_session_start, brain_session_list, \
                 brain_session_get, brain_session_summary y brain_session_close."
                    .to_string(),
            )
    }
}

pub fn serve(
    db_path: PathBuf,
    default_brain: Option<String>,
    embeddings: EmbeddingsOptions,
) -> Result<()> {
    serve_with_auto_relate(db_path, default_brain, embeddings, None)
}

pub fn serve_with_auto_relate(
    db_path: PathBuf,
    default_brain: Option<String>,
    embeddings: EmbeddingsOptions,
    auto_relate: Option<AutoRelateOptions>,
) -> Result<()> {
    let runtime = tokio::runtime::Builder::new_multi_thread()
        .enable_all()
        .build()?;
    runtime.block_on(async move {
        let service = BrainServer::new(db_path, default_brain, embeddings)
            .with_auto_relate(auto_relate)
            .serve(rmcp::transport::stdio())
            .await?;
        service.waiting().await?;
        anyhow::Ok(())
    })?;
    Ok(())
}

#[derive(Clone)]
struct HttpState {
    service: StreamableHttpService<BrainServer, LocalSessionManager>,
    token: Arc<String>,
}

/// Sirve MCP sobre HTTP con Bearer obligatorio. Escucha en la dirección
/// indicada y valida `Host` y `Origin` contra ella.
pub fn serve_http(
    db_path: PathBuf,
    default_brain: Option<String>,
    embeddings: EmbeddingsOptions,
    addr: SocketAddr,
    token: String,
) -> Result<()> {
    serve_http_with_auto_relate(db_path, default_brain, embeddings, None, addr, token)
}

pub fn serve_http_with_auto_relate(
    db_path: PathBuf,
    default_brain: Option<String>,
    embeddings: EmbeddingsOptions,
    auto_relate: Option<AutoRelateOptions>,
    addr: SocketAddr,
    token: String,
) -> Result<()> {
    let runtime = tokio::runtime::Builder::new_multi_thread()
        .enable_all()
        .build()?;
    runtime.block_on(async move {
        let config = StreamableHttpServerConfig::default()
            .with_allowed_hosts(allowed_hosts(addr))
            .with_allowed_origins(allowed_origins(addr));
        let service = StreamableHttpService::new(
            move || {
                Ok(
                    BrainServer::new(db_path.clone(), default_brain.clone(), embeddings.clone())
                        .with_auto_relate(auto_relate.clone()),
                )
            },
            Arc::new(LocalSessionManager::default()),
            config,
        );
        let state = HttpState {
            service,
            token: Arc::new(token),
        };
        let app = Router::new()
            .fallback(any(mcp_http_handler))
            .with_state(state);
        let listener = tokio::net::TcpListener::bind(addr).await?;
        axum::serve(listener, app).await?;
        anyhow::Ok(())
    })?;
    Ok(())
}

async fn mcp_http_handler(
    State(state): State<HttpState>,
    headers: HeaderMap,
    request: axum::extract::Request,
) -> Response {
    if !bearer_matches(&headers, state.token.as_str()) {
        let mut response = (StatusCode::UNAUTHORIZED, "token requerido").into_response();
        response.headers_mut().insert(
            header::WWW_AUTHENTICATE,
            axum::http::HeaderValue::from_static("Bearer"),
        );
        return response;
    }
    match state.service.clone().oneshot(request).await {
        Ok(response) => {
            let (parts, body) = response.into_parts();
            Response::from_parts(parts, axum::body::Body::new(body))
        }
        Err(_) => StatusCode::INTERNAL_SERVER_ERROR.into_response(),
    }
}

fn bearer_matches(headers: &HeaderMap, expected: &str) -> bool {
    let Some(value) = headers
        .get(header::AUTHORIZATION)
        .and_then(|value| value.to_str().ok())
    else {
        return false;
    };
    let Some(token) = value.strip_prefix("Bearer ") else {
        return false;
    };
    constant_time_eq(token.as_bytes(), expected.as_bytes())
}

fn allowed_hosts(addr: SocketAddr) -> Vec<String> {
    let host = addr.ip().to_string();
    let mut hosts = vec![host.clone(), format!("{host}:{}", addr.port())];
    if addr.ip().is_loopback() {
        for alias in ["localhost", "127.0.0.1", "::1"] {
            hosts.push(alias.to_string());
            hosts.push(format!("{alias}:{}", addr.port()));
        }
    }
    hosts
}

fn allowed_origins(addr: SocketAddr) -> Vec<String> {
    let port = addr.port();
    if addr.ip().is_loopback() {
        vec![
            format!("http://127.0.0.1:{port}"),
            format!("http://localhost:{port}"),
        ]
    } else {
        Vec::new()
    }
}

#[derive(Clone, Copy)]
enum SearchMode {
    Lexical,
    Vector,
    Hybrid,
}

fn parse_mode(value: Option<&str>) -> Result<SearchMode, McpError> {
    match value.unwrap_or("lexical").to_lowercase().as_str() {
        "lexical" => Ok(SearchMode::Lexical),
        "vector" => Ok(SearchMode::Vector),
        "hybrid" => Ok(SearchMode::Hybrid),
        other => Err(McpError::invalid_params(
            format!("modo de búsqueda inválido: {other} (lexical, vector, hybrid)"),
            None,
        )),
    }
}

async fn save_with_auto_relate<F>(
    db_path: PathBuf,
    brain: String,
    auto_relate: Option<AutoRelateOptions>,
    build: F,
) -> Result<KnowledgeItem, McpError>
where
    F: FnOnce(&Storage) -> Result<KnowledgeItem, McpError> + Send + 'static,
{
    tokio::task::spawn_blocking(move || {
        let storage = Storage::open(&db_path).map_err(internal)?;
        let item = build(&storage)?;
        if let Some(options) = auto_relate
            && let Err(error) = storage.auto_relate_new_item(&brain, &item.id, &options)
        {
            eprintln!("auto-relate: {error}");
        }
        Ok(item)
    })
    .await
    .map_err(|error| McpError::internal_error(format!("tarea de guardado falló: {error}"), None))?
}

async fn embed_query(
    client: brain_embeddings::EmbeddingConfig,
    query: String,
) -> Result<Vec<f32>, McpError> {
    let embedded = tokio::task::spawn_blocking(move || {
        let mut vectors =
            brain_embeddings::embed_texts(&client, &[query]).map_err(|error| error.to_string())?;
        vectors
            .pop()
            .ok_or_else(|| "el proveedor no devolvió embedding para la consulta".to_string())
    })
    .await
    .map_err(|error| internal(format!("la tarea de embeddings falló: {error}")))?;
    embedded.map_err(|error| {
        McpError::internal_error(format!("el proveedor de embeddings falló: {error}"), None)
    })
}

fn success_json<T: serde::Serialize>(value: &T) -> Result<CallToolResult, McpError> {
    let text = serde_json::to_string_pretty(value).map_err(internal)?;
    Ok(CallToolResult::success(vec![ContentBlock::text(text)]))
}

fn success_json_with_note<T: serde::Serialize>(
    value: &T,
    note: &str,
) -> Result<CallToolResult, McpError> {
    let text = serde_json::to_string_pretty(value).map_err(internal)?;
    Ok(CallToolResult::success(vec![
        ContentBlock::text(text),
        ContentBlock::text(note.to_string()),
    ]))
}

fn parse_param<T>(value: &str) -> Result<T, McpError>
where
    T: std::str::FromStr<Err = String>,
{
    value
        .parse()
        .map_err(|error: String| McpError::invalid_params(error, None))
}

fn internal(error: impl std::fmt::Display) -> McpError {
    McpError::internal_error(error.to_string(), None)
}

fn update_error(error: BrainError) -> McpError {
    match error {
        BrainError::Conflict(message) => McpError::invalid_params(message, None),
        other => internal(other),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_search_modes() {
        assert!(matches!(parse_mode(None).unwrap(), SearchMode::Lexical));
        assert!(matches!(
            parse_mode(Some("LEXICAL")).unwrap(),
            SearchMode::Lexical
        ));
        assert!(matches!(
            parse_mode(Some("Vector")).unwrap(),
            SearchMode::Vector
        ));
        assert!(matches!(
            parse_mode(Some("hybrid")).unwrap(),
            SearchMode::Hybrid
        ));
        assert!(parse_mode(Some("fuzzy")).is_err());
    }

    #[test]
    fn validates_embedding_options() {
        assert!(EmbeddingsOptions::default().client().is_err());
        let local = EmbeddingsOptions::from_parts("local", "model", "http://x", "", 0);
        let client = local.client().unwrap();
        assert!(client.api_key.is_none());
        assert!(client.dimensions.is_none());
        assert!(
            EmbeddingsOptions::from_parts(
                "remote",
                "model",
                "http://x",
                "BRAIN_TEST_MCP_MISSING_KEY_7C1A",
                0
            )
            .client()
            .is_err()
        );
        let remote = EmbeddingsOptions::from_parts("remote", "model", "http://x", "PATH", 2);
        let client = remote.client().unwrap();
        assert!(client.api_key.is_some());
        assert_eq!(client.dimensions, Some(2));
    }
}
