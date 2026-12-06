//! Cliente LLM para proveedores compatibles con OpenAI Chat Completions.

use std::time::Duration;

use anyhow::{Context, Result, bail};
use brain_core::{ContextPack, GeneratedItem};
use serde_json::{Value, json};

pub struct RemoteConfig {
    pub base_url: String,
    pub model: String,
    pub api_key: Option<String>,
    pub provider: Option<String>,
}

pub fn generate_items(
    config: &RemoteConfig,
    task: &str,
    kind: &str,
    context: &ContextPack,
) -> Result<Vec<GeneratedItem>> {
    let url = format!("{}/chat/completions", config.base_url.trim_end_matches('/'));
    let payload = json!({
        "model": config.model,
        "temperature": 0.2,
        "messages": [
            {
                "role": "system",
                "content": "Eres un generador de conocimiento técnico. Devuelve únicamente JSON válido."
            },
            {
                "role": "user",
                "content": build_prompt(task, kind, context)
            }
        ]
    });
    let client = reqwest::blocking::Client::builder()
        .timeout(Duration::from_secs(120))
        .build()?;
    let mut request = client.post(&url).json(&payload);
    if let Some(api_key) = &config.api_key {
        request = request.bearer_auth(api_key);
    }
    let response = request.send().with_context(|| {
        format!(
            "no se pudo conectar con {}",
            config.provider.as_deref().unwrap_or("el proveedor LLM")
        )
    })?;
    let status = response.status();
    let body = response.text()?;
    if !status.is_success() {
        bail!(
            "el LLM devolvió {}: {}",
            status,
            body.chars().take(500).collect::<String>()
        );
    }
    let value: Value = serde_json::from_str(&body).context("la respuesta del LLM no es JSON")?;
    let content = value
        .pointer("/choices/0/message/content")
        .and_then(Value::as_str)
        .ok_or_else(|| anyhow::anyhow!("respuesta sin choices[0].message.content"))?;
    parse_items(content)
}

pub fn parse_items(content: &str) -> Result<Vec<GeneratedItem>> {
    let cleaned = strip_fences(content);
    let value: Value = serde_json::from_str(&cleaned).with_context(|| {
        format!(
            "el contenido no es JSON: {}",
            cleaned.chars().take(300).collect::<String>()
        )
    })?;
    let items_value = if value.is_array() {
        value
    } else {
        value
            .get("items")
            .cloned()
            .ok_or_else(|| anyhow::anyhow!("se esperaba un array JSON o {{\"items\": [...]}}"))?
    };
    let items: Vec<GeneratedItem> =
        serde_json::from_value(items_value).context("schema de items inválido")?;
    validate(&items)?;
    Ok(items)
}

fn validate(items: &[GeneratedItem]) -> Result<()> {
    if items.is_empty() {
        bail!("el LLM no generó items");
    }
    if items.len() > 50 {
        bail!("el LLM generó demasiados items ({})", items.len());
    }
    for item in items {
        if !matches!(item.kind.as_str(), "wiki" | "card") {
            bail!("tipo generado no soportado: {}", item.kind);
        }
        if item.title.trim().is_empty() {
            bail!("item sin título");
        }
        if item.content.trim().is_empty() && item.summary.trim().is_empty() {
            bail!("item sin contenido: {}", item.title);
        }
    }
    Ok(())
}

fn strip_fences(content: &str) -> String {
    let trimmed = content.trim();
    if let Some(rest) = trimmed
        .strip_prefix("```json")
        .or_else(|| trimmed.strip_prefix("```"))
        && let Some(end) = rest.rfind("```")
    {
        return rest[..end].trim().to_string();
    }
    trimmed.to_string()
}

fn build_prompt(task: &str, kind: &str, context: &ContextPack) -> String {
    let mut sources = String::new();
    for item in &context.constraints {
        sources.push_str(&format!(
            "- RESTRICCIÓN [{}] {}: {}\n",
            item.status, item.title, item.summary
        ));
        if !item.content.is_empty() {
            sources.push_str(&format!(
                "{}\n",
                item.content.chars().take(800).collect::<String>()
            ));
        }
    }
    for item in &context.knowledge {
        sources.push_str(&format!(
            "- [{}] {}: {}\n",
            item.kind, item.title, item.summary
        ));
        if !item.content.is_empty() {
            sources.push_str(&format!(
                "{}\n",
                item.content.chars().take(1200).collect::<String>()
            ));
        }
    }
    for item in &context.code {
        sources.push_str(&format!(
            "- CÓDIGO {} {} ({})\n",
            item.title,
            item.summary,
            item.path.clone().unwrap_or_default()
        ));
    }
    format!(
        "Tarea: {task}\n\nGenera documentación de tipo {kind} para el brain.\n\
         Devuelve SOLO un array JSON de objetos con campos: kind (\"{kind}\"), title, \
         slug (opcional), summary, content (Markdown), tags (array), card_type (solo cards), \
         priority (critical|high|normal|low).\n\
         Máximo 10 items. No inventes hechos que no estén en las fuentes; si falta evidencia, \
         indícalo en content.\n\nFuentes:\n{sources}"
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use axum::{Json, Router, routing::post};
    use brain_core::ContextPack;

    async fn mock_completion() -> Json<Value> {
        Json(json!({
            "choices": [{
                "message": {
                    "content": "```json\n[{\"kind\":\"wiki\",\"title\":\"Doc\",\"summary\":\"resumen\",\"content\":\"contenido\"}]\n```"
                }
            }]
        }))
    }

    #[test]
    fn parses_provider_completion() {
        let runtime = tokio::runtime::Builder::new_multi_thread()
            .enable_all()
            .build()
            .unwrap();
        let (address, handle) = runtime.block_on(async {
            let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
            let address = listener.local_addr().unwrap();
            let app = Router::new().route("/v1/chat/completions", post(mock_completion));
            let handle = tokio::spawn(async move {
                axum::serve(listener, app).await.unwrap();
            });
            (address, handle)
        });
        let config = RemoteConfig {
            base_url: format!("http://{address}/v1"),
            model: "test".into(),
            api_key: None,
            provider: None,
        };
        let pack = ContextPack {
            id: "pack".into(),
            brain: "demo".into(),
            task: "tarea".into(),
            branch: None,
            commit: None,
            budget_tokens: 1000,
            estimated_tokens: 0,
            over_budget: false,
            constraints: Vec::new(),
            knowledge: Vec::new(),
            code: Vec::new(),
            excluded: Vec::new(),
            warnings: Vec::new(),
            created_at: String::new(),
        };
        let items = generate_items(&config, "tarea", "wiki", &pack).unwrap();
        assert_eq!(items.len(), 1);
        assert_eq!(items[0].title, "Doc");
        handle.abort();
    }
}
