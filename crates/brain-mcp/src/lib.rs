//! Servidor MCP de Brain sobre STDIO.

use std::path::PathBuf;

use anyhow::Result;
use brain_core::{
    ContextRequest, GeneratedItem, ItemSource, ItemStatus, KnowledgeType, SessionSummaryInput,
};
use brain_storage::{ItemDetails, NewItem, SearchOptions, Storage};
use rmcp::{
    ErrorData as McpError, ServerHandler, ServiceExt,
    handler::server::{router::tool::ToolRouter, wrapper::Parameters},
    model::*,
    schemars, tool, tool_handler, tool_router,
};
use serde::Deserialize;
use serde_json::json;

#[derive(Clone)]
pub struct BrainServer {
    #[allow(dead_code)]
    tool_router: ToolRouter<BrainServer>,
    db_path: PathBuf,
    default_brain: Option<String>,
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
}

fn default_limit() -> usize {
    20
}

#[tool_router]
impl BrainServer {
    pub fn new(db_path: PathBuf, default_brain: Option<String>) -> Self {
        Self {
            tool_router: Self::tool_router(),
            db_path,
            default_brain,
        }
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

    #[tool(description = "Busca conocimiento con BM25 dentro de un brain")]
    fn brain_search(
        &self,
        Parameters(params): Parameters<SearchParams>,
    ) -> Result<CallToolResult, McpError> {
        let storage = self.storage()?;
        let brain = self.brain(params.brain)?;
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
        let hits = storage
            .search_items(&brain, &params.query, options)
            .map_err(internal)?;
        let values: Vec<serde_json::Value> = hits
            .iter()
            .map(|hit| {
                serde_json::json!({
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
        success_json(&values)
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
    fn brain_remember(
        &self,
        Parameters(params): Parameters<RememberParams>,
    ) -> Result<CallToolResult, McpError> {
        let storage = self.storage()?;
        let brain = self.brain(params.brain)?;
        let title = params.title.unwrap_or_else(|| "Memoria".to_string());
        let summary = params
            .summary
            .unwrap_or_else(|| params.text.chars().take(200).collect());
        let mut input = NewItem::new(KnowledgeType::Memory, &title, &params.text);
        input.summary = &summary;
        input.tags = params.tags;
        input.source = ItemSource::Agent;
        let item = storage.create_item(&brain, input).map_err(internal)?;
        success_json(&item)
    }

    #[tool(description = "Guarda una decisión técnica con alternativas y consecuencias")]
    fn brain_decision(
        &self,
        Parameters(params): Parameters<DecisionParams>,
    ) -> Result<CallToolResult, McpError> {
        let storage = self.storage()?;
        let brain = self.brain(params.brain)?;
        let rationale = params.rationale.unwrap_or_default();
        let consequences = params.consequences.unwrap_or_default();
        let summary: String = rationale.chars().take(200).collect();
        let mut input = NewItem::new(KnowledgeType::Decision, &params.title, &rationale);
        input.summary = &summary;
        input.source = ItemSource::Agent;
        input.details = ItemDetails::Decision {
            rationale: &rationale,
            alternatives: &params.alternatives,
            consequences: &consequences,
        };
        let item = storage.create_item(&brain, input).map_err(internal)?;
        success_json(&item)
    }

    #[tool(description = "Guarda un descubrimiento con evidencia y confianza")]
    fn brain_discovery(
        &self,
        Parameters(params): Parameters<DiscoveryParams>,
    ) -> Result<CallToolResult, McpError> {
        let storage = self.storage()?;
        let brain = self.brain(params.brain)?;
        let evidence = params.evidence.unwrap_or_default();
        let summary: String = evidence.chars().take(200).collect();
        let mut input = NewItem::new(KnowledgeType::Discovery, &params.title, &evidence);
        input.summary = &summary;
        input.source = ItemSource::Agent;
        input.details = ItemDetails::Discovery {
            evidence: &evidence,
            confidence: params.confidence.unwrap_or(0.5),
        };
        let item = storage.create_item(&brain, input).map_err(internal)?;
        success_json(&item)
    }

    #[tool(description = "Guarda una corrección con contexto y solución")]
    fn brain_correction(
        &self,
        Parameters(params): Parameters<CorrectionParams>,
    ) -> Result<CallToolResult, McpError> {
        let storage = self.storage()?;
        let brain = self.brain(params.brain)?;
        let context = params.context.unwrap_or_default();
        let solution = params.solution.unwrap_or_default();
        let prevents = params.prevents.unwrap_or_default();
        let summary: String = solution.chars().take(200).collect();
        let mut input = NewItem::new(KnowledgeType::Correction, &params.title, &solution);
        input.summary = &summary;
        input.source = ItemSource::Agent;
        input.details = ItemDetails::Correction {
            context: &context,
            solution: &solution,
            prevents: &prevents,
        };
        let item = storage.create_item(&brain, input).map_err(internal)?;
        success_json(&item)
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

    #[tool(description = "Cierra una sesión con resumen goal/done/discovered/decided/pending")]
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
            .map_err(internal)?;
        success_json(&summary)
    }
}

#[tool_handler]
impl ServerHandler for BrainServer {
    fn get_info(&self) -> ServerConfig {
        ServerConfig::new(ServerCapabilities::builder().enable_tools().build())
            .with_server_info(Implementation::new("brain", env!("CARGO_PKG_VERSION")))
            .with_instructions(
                "Brain expone memoria y conocimiento local: brain_list, brain_search, brain_get, \
                 brain_remember, brain_decision, brain_discovery, brain_correction, \
                 brain_scan, brain_symbol_search, brain_session_start y brain_session_summary."
                    .to_string(),
            )
    }
}

pub fn serve(db_path: PathBuf, default_brain: Option<String>) -> Result<()> {
    let runtime = tokio::runtime::Builder::new_multi_thread()
        .enable_all()
        .build()?;
    runtime.block_on(async move {
        let service = BrainServer::new(db_path, default_brain)
            .serve(rmcp::transport::stdio())
            .await?;
        service.waiting().await?;
        anyhow::Ok(())
    })?;
    Ok(())
}

fn success_json<T: serde::Serialize>(value: &T) -> Result<CallToolResult, McpError> {
    let text = serde_json::to_string_pretty(value).map_err(internal)?;
    Ok(CallToolResult::success(vec![ContentBlock::text(text)]))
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
