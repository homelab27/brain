//! Servidor MCP de Brain sobre STDIO, capa fina sobre los cerebros markdown.

use std::path::PathBuf;

use anyhow::Result;
use brain_core::BrainError;
use brain_storage::{BrainRepo, BrainStore, Page, PageFilter, PageSummary, SearchOptions};
use rmcp::{
    ErrorData as McpError, ServerHandler, ServiceExt,
    handler::server::{router::tool::ToolRouter, wrapper::Parameters},
    model::*,
    schemars, tool, tool_handler, tool_router,
    transport::stdio,
};
use serde::Deserialize;
use serde_json::{Value, json};
use serde_yaml_ng::Value as YamlValue;

#[derive(Clone)]
pub struct BrainServer {
    #[allow(dead_code)]
    tool_router: ToolRouter<BrainServer>,
    brains_root: PathBuf,
    default_brain: Option<String>,
}

#[derive(Debug, Deserialize, schemars::JsonSchema)]
pub struct BrainParam {
    pub brain: Option<String>,
}

#[derive(Debug, Deserialize, schemars::JsonSchema)]
pub struct ContextParams {
    /// Tarea o motivo de la consulta
    pub task: Option<String>,
    pub brain: Option<String>,
    pub budget_tokens: Option<usize>,
}

#[derive(Debug, Deserialize, schemars::JsonSchema)]
pub struct SearchParams {
    pub query: String,
    pub brain: Option<String>,
    pub kind: Option<String>,
    pub status: Option<String>,
    #[serde(default)]
    pub tags: Vec<String>,
    pub limit: Option<usize>,
}

#[derive(Debug, Deserialize, schemars::JsonSchema)]
pub struct GetParams {
    pub item: String,
    pub brain: Option<String>,
}

#[derive(Debug, Deserialize, schemars::JsonSchema)]
pub struct ListParams {
    pub brain: Option<String>,
    pub kind: Option<String>,
    pub status: Option<String>,
    #[serde(default)]
    pub tags: Vec<String>,
    pub limit: Option<usize>,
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
    #[serde(default)]
    pub tags: Vec<String>,
}

#[derive(Debug, Deserialize, schemars::JsonSchema)]
pub struct DiscoveryParams {
    pub title: String,
    pub evidence: Option<String>,
    pub confidence: Option<f64>,
    pub brain: Option<String>,
    #[serde(default)]
    pub tags: Vec<String>,
}

#[derive(Debug, Deserialize, schemars::JsonSchema)]
pub struct CorrectionParams {
    pub title: String,
    pub context: Option<String>,
    pub solution: Option<String>,
    pub prevents: Option<String>,
    pub brain: Option<String>,
    #[serde(default)]
    pub tags: Vec<String>,
}

#[derive(Debug, Deserialize, schemars::JsonSchema)]
pub struct UpdateParams {
    pub item: String,
    pub brain: Option<String>,
    pub title: Option<String>,
    pub summary: Option<String>,
    pub content: Option<String>,
    pub status: Option<String>,
    #[serde(default)]
    pub add_tags: Vec<String>,
    #[serde(default)]
    pub remove_tags: Vec<String>,
    pub rationale: Option<String>,
    #[serde(default)]
    pub alternatives: Vec<String>,
    pub consequences: Option<String>,
    pub context: Option<String>,
    pub solution: Option<String>,
    pub prevents: Option<String>,
    pub confidence: Option<f64>,
}

#[derive(Debug, Deserialize, schemars::JsonSchema)]
pub struct SessionStartParams {
    pub goal: String,
    pub brain: Option<String>,
}

#[derive(Debug, Deserialize, schemars::JsonSchema)]
pub struct SessionSummaryParams {
    pub brain: Option<String>,
    pub session: Option<String>,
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

#[tool_router]
impl BrainServer {
    pub fn new(brains_root: PathBuf, default_brain: Option<String>) -> Self {
        Self {
            tool_router: Self::tool_router(),
            brains_root,
            default_brain,
        }
    }

    fn store(&self) -> BrainStore {
        BrainStore::new(self.brains_root.clone())
    }

    fn repo(&self, requested: Option<String>) -> Result<BrainRepo, McpError> {
        let brain = requested
            .or_else(|| self.default_brain.clone())
            .ok_or_else(|| {
                McpError::invalid_params(
                    "indica el cerebro en el argumento brain (slug); si usas un solo cerebro, \
                     arranca con --brain <slug>",
                    None,
                )
            })?;
        self.store().open(&brain).map_err(tool_error)
    }

    #[tool(
        description = "Devuelve contexto acotado del cerebro: índice, log reciente y última sesión"
    )]
    fn brain_context(
        &self,
        Parameters(params): Parameters<ContextParams>,
    ) -> Result<CallToolResult, McpError> {
        let repo = self.repo(params.brain)?;
        let budget = params.budget_tokens.unwrap_or(3000);
        let mut context = repo.context(budget).map_err(tool_error)?;
        if let Some(task) = params.task.filter(|task| !task.trim().is_empty()) {
            context = format!("# Tarea\n\n{}\n\n{context}", task.trim());
        }
        Ok(text_result(context))
    }

    #[tool(description = "Busca conocimiento con BM25 en el índice FTS derivado")]
    fn brain_search(
        &self,
        Parameters(params): Parameters<SearchParams>,
    ) -> Result<CallToolResult, McpError> {
        let repo = self.repo(params.brain)?;
        let options = SearchOptions {
            kind: params.kind,
            status: params.status,
            tags: params.tags,
            limit: params.limit.unwrap_or(20),
        };
        let hits = repo.search(&params.query, &options).map_err(tool_error)?;
        json_result(&hits)
    }

    #[tool(description = "Obtiene una página por id con su frontmatter y contenido")]
    fn brain_get(
        &self,
        Parameters(params): Parameters<GetParams>,
    ) -> Result<CallToolResult, McpError> {
        let repo = self.repo(params.brain)?;
        let page = repo.get_page(&params.item).map_err(tool_error)?;
        json_result(&page_json(&page))
    }

    #[tool(description = "Lista páginas del cerebro con filtros opcionales")]
    fn brain_list(
        &self,
        Parameters(params): Parameters<ListParams>,
    ) -> Result<CallToolResult, McpError> {
        let repo = self.repo(params.brain)?;
        let filter = PageFilter {
            kind: params.kind,
            status: params.status,
            tags: params.tags,
        };
        let pages = repo.list_pages(&filter).map_err(tool_error)?;
        let limit = params.limit.unwrap_or(100);
        let summaries: Vec<PageSummary> = pages.iter().take(limit).map(PageSummary::from).collect();
        json_result(&summaries)
    }

    #[tool(description = "Guarda una memoria como página markdown")]
    fn brain_remember(
        &self,
        Parameters(params): Parameters<RememberParams>,
    ) -> Result<CallToolResult, McpError> {
        let mut repo = self.repo(params.brain)?;
        let title = params
            .title
            .unwrap_or_else(|| clip_line(&params.text, 60, "Memoria"));
        let summary = params
            .summary
            .unwrap_or_else(|| clip_line(&params.text, 200, ""));
        let page = Page::new("memory", &title, &params.text, params.tags).with_summary(summary);
        let page = repo
            .create_page(page, "ingest", &format!("remember — {title}"))
            .map_err(tool_error)?;
        json_result(&page_json(&page))
    }

    #[tool(description = "Guarda una decisión técnica con alternativas y consecuencias")]
    fn brain_decision(
        &self,
        Parameters(params): Parameters<DecisionParams>,
    ) -> Result<CallToolResult, McpError> {
        let mut repo = self.repo(params.brain)?;
        let rationale = params.rationale.unwrap_or_default();
        let consequences = params.consequences.unwrap_or_default();
        let mut page = Page::new("decision", &params.title, &rationale, params.tags);
        if page.summary.is_empty() {
            let fallback = if !consequences.trim().is_empty() {
                consequences.as_str()
            } else {
                params.title.as_str()
            };
            page.summary = clip_line(fallback, 200, "");
        }
        if !params.alternatives.is_empty() {
            page.extra.insert(
                "alternatives".into(),
                YamlValue::Sequence(
                    params
                        .alternatives
                        .into_iter()
                        .map(YamlValue::String)
                        .collect(),
                ),
            );
        }
        if !consequences.trim().is_empty() {
            page.extra
                .insert("consequences".into(), YamlValue::String(consequences));
        }
        let page = repo
            .create_page(page, "ingest", &format!("decision — {}", params.title))
            .map_err(tool_error)?;
        json_result(&page_json(&page))
    }

    #[tool(description = "Guarda un descubrimiento con evidencia y confianza")]
    fn brain_discovery(
        &self,
        Parameters(params): Parameters<DiscoveryParams>,
    ) -> Result<CallToolResult, McpError> {
        let mut repo = self.repo(params.brain)?;
        let evidence = params.evidence.unwrap_or_default();
        let mut page = Page::new("discovery", &params.title, &evidence, params.tags);
        if page.summary.is_empty() {
            page.summary = clip_line(&params.title, 200, "");
        }
        page.extra.insert(
            "confidence".into(),
            YamlValue::Number(serde_yaml_ng::Number::from(
                params.confidence.unwrap_or(0.5),
            )),
        );
        let page = repo
            .create_page(page, "ingest", &format!("discovery — {}", params.title))
            .map_err(tool_error)?;
        json_result(&page_json(&page))
    }

    #[tool(description = "Guarda una corrección con contexto, solución y prevención")]
    fn brain_correction(
        &self,
        Parameters(params): Parameters<CorrectionParams>,
    ) -> Result<CallToolResult, McpError> {
        let mut repo = self.repo(params.brain)?;
        let solution = params.solution.unwrap_or_default();
        let mut page = Page::new("correction", &params.title, &solution, params.tags);
        if page.summary.is_empty() {
            page.summary = clip_line(&params.title, 200, "");
        }
        if let Some(context) = params.context.filter(|value| !value.trim().is_empty()) {
            page.extra
                .insert("context".into(), YamlValue::String(context));
        }
        if let Some(prevents) = params.prevents.filter(|value| !value.trim().is_empty()) {
            page.extra
                .insert("prevents".into(), YamlValue::String(prevents));
        }
        let page = repo
            .create_page(page, "ingest", &format!("correction — {}", params.title))
            .map_err(tool_error)?;
        json_result(&page_json(&page))
    }

    #[tool(description = "Actualiza una página existente y registra el cambio en índice y log")]
    fn brain_update(
        &self,
        Parameters(params): Parameters<UpdateParams>,
    ) -> Result<CallToolResult, McpError> {
        let mut repo = self.repo(params.brain)?;
        let id = params.item.clone();
        let page = repo
            .update_page(
                &params.item,
                &format!("update — {}", params.item),
                |page| {
                    if let Some(title) = params.title {
                        page.title = title;
                    }
                    if let Some(summary) = params.summary {
                        page.summary = summary;
                    }
                    if let Some(content) = params.content {
                        page.body = content;
                    }
                    if let Some(status) = params.status {
                        if !brain_storage::PAGE_STATUSES.contains(&status.as_str()) {
                            return Err(BrainError::Invalid(format!(
                                "estado inválido: '{status}'"
                            )));
                        }
                        page.status = status;
                    }
                    for tag in params.add_tags {
                        if !page.tags.iter().any(|item| item.eq_ignore_ascii_case(&tag)) {
                            page.tags.push(tag);
                        }
                    }
                    page.tags.retain(|tag| {
                        !params
                            .remove_tags
                            .iter()
                            .any(|r| r.eq_ignore_ascii_case(tag))
                    });
                    if let Some(text) = params.rationale.or(params.solution) {
                        page.body = text;
                    }
                    if !params.alternatives.is_empty() {
                        page.extra.insert(
                            "alternatives".into(),
                            YamlValue::Sequence(
                                params
                                    .alternatives
                                    .into_iter()
                                    .map(YamlValue::String)
                                    .collect(),
                            ),
                        );
                    }
                    if let Some(consequences) = params.consequences {
                        page.extra
                            .insert("consequences".into(), YamlValue::String(consequences));
                    }
                    if let Some(context) = params.context {
                        page.extra
                            .insert("context".into(), YamlValue::String(context));
                    }
                    if let Some(prevents) = params.prevents {
                        page.extra
                            .insert("prevents".into(), YamlValue::String(prevents));
                    }
                    if let Some(confidence) = params.confidence {
                        page.extra.insert(
                            "confidence".into(),
                            YamlValue::Number(serde_yaml_ng::Number::from(confidence)),
                        );
                    }
                    Ok(())
                },
            )
            .map_err(tool_error)?;
        let _ = id;
        json_result(&page_json(&page))
    }

    #[tool(
        description = "Ejecuta el doctor mecánico: índice, enlaces, relaciones, frontmatter, fechas, adjuntos, log y almacén"
    )]
    fn brain_doctor(
        &self,
        Parameters(params): Parameters<BrainParam>,
    ) -> Result<CallToolResult, McpError> {
        let repo = self.repo(params.brain)?;
        let mut findings = repo.doctor().map_err(tool_error)?;
        findings.extend(
            self.store()
                .doctor(self.default_brain.as_deref())
                .map_err(tool_error)?,
        );
        json_result(&findings)
    }

    #[tool(description = "Abre una sesión de trabajo en el cerebro")]
    fn brain_session_start(
        &self,
        Parameters(params): Parameters<SessionStartParams>,
    ) -> Result<CallToolResult, McpError> {
        let mut repo = self.repo(params.brain)?;
        let page = repo.start_session(&params.goal).map_err(tool_error)?;
        json_result(&json!({"id": page.id, "title": page.title, "status": page.status}))
    }

    #[tool(description = "Guarda el resumen de una sesión; close=true la archiva")]
    fn brain_session_summary(
        &self,
        Parameters(params): Parameters<SessionSummaryParams>,
    ) -> Result<CallToolResult, McpError> {
        let mut repo = self.repo(params.brain)?;
        let mut markdown = String::new();
        for (label, entries) in [
            ("Hecho", params.done),
            ("Descubierto", params.discovered),
            ("Decidido", params.decided),
            ("Pendiente", params.pending),
        ] {
            if !entries.is_empty() {
                markdown.push_str(&format!("### {label}\n\n"));
                for entry in entries {
                    markdown.push_str(&format!("- {entry}\n"));
                }
                markdown.push('\n');
            }
        }
        if let Some(notes) = params.notes.filter(|notes| !notes.trim().is_empty()) {
            markdown.push_str("### Notas\n\n");
            markdown.push_str(notes.trim());
            markdown.push('\n');
        }
        if markdown.trim().is_empty() {
            markdown = "Sesión sin resumen.\n".into();
        }
        let page = repo
            .summarize_session(
                params.session.as_deref(),
                &markdown,
                params.close.unwrap_or(false),
            )
            .map_err(tool_error)?;
        json_result(&page_json(&page))
    }
}

#[tool_handler]
impl ServerHandler for BrainServer {
    fn get_info(&self) -> ServerConfig {
        ServerConfig::new(ServerCapabilities::builder().enable_tools().build())
            .with_server_info(Implementation::new("brain", env!("CARGO_PKG_VERSION")))
            .with_instructions(
                "Brain expone una wiki markdown local-first: brain_context, brain_search, \
                 brain_get, brain_list, brain_remember, brain_decision, brain_discovery, \
                 brain_correction, brain_update, brain_doctor, brain_session_start y \
                 brain_session_summary. La fuente de verdad son los ficheros markdown del repo; \
                 este servidor es una capa fina sobre ellos. Todas las tools aceptan el argumento \
                 opcional brain (slug del cerebro). Si el servidor arranca con \
                 --no-default-brain, pasa brain en cada llamada; en Claude Desktop Projects \
                 declara BRAIN_SLUG: <slug> en las instrucciones y usa brain: \"<slug>\"."
                    .to_string(),
            )
    }
}

pub fn serve(brains_root: PathBuf, default_brain: Option<String>) -> Result<()> {
    let runtime = tokio::runtime::Builder::new_multi_thread()
        .enable_all()
        .build()?;
    runtime.block_on(async move {
        let service = BrainServer::new(brains_root, default_brain)
            .serve(stdio())
            .await?;
        service.waiting().await?;
        anyhow::Ok(())
    })?;
    Ok(())
}

fn tool_error(error: BrainError) -> McpError {
    match &error {
        BrainError::Invalid(_) | BrainError::NotFound(_) | BrainError::Conflict(_) => {
            McpError::invalid_params(error.to_string(), None)
        }
        BrainError::Storage(_) | BrainError::Io(_) => {
            McpError::internal_error(error.to_string(), None)
        }
    }
}

fn text_result(text: String) -> CallToolResult {
    CallToolResult::success(vec![ContentBlock::text(text)])
}

fn json_result<T: serde::Serialize>(value: &T) -> Result<CallToolResult, McpError> {
    let text = serde_json::to_string_pretty(value)
        .map_err(|error| McpError::internal_error(error.to_string(), None))?;
    Ok(text_result(text))
}

fn page_json(page: &Page) -> Value {
    let mut value = serde_json::to_value(page).unwrap_or_else(|_| json!({}));
    if let Some(object) = value.as_object_mut() {
        object.insert("content".into(), json!(page.body));
    }
    value
}

fn clip_line(text: &str, max_chars: usize, fallback: &str) -> String {
    let line = text
        .lines()
        .map(str::trim)
        .find(|line| !line.is_empty())
        .unwrap_or(fallback);
    line.chars().take(max_chars).collect()
}
