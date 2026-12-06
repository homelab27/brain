//! Cliente de embeddings compatible con OpenAI.

use std::time::Duration;

use anyhow::{Context, Result, bail};
use serde_json::{Value, json};

pub struct EmbeddingConfig {
    pub base_url: String,
    pub model: String,
    pub api_key: Option<String>,
    pub dimensions: Option<usize>,
}

pub fn embed_texts(config: &EmbeddingConfig, texts: &[String]) -> Result<Vec<Vec<f32>>> {
    if texts.is_empty() {
        return Ok(Vec::new());
    }
    let url = format!("{}/embeddings", config.base_url.trim_end_matches('/'));
    let payload = json!({
        "model": config.model,
        "input": texts
    });
    let client = reqwest::blocking::Client::builder()
        .timeout(Duration::from_secs(120))
        .build()?;
    let mut request = client.post(&url).json(&payload);
    if let Some(api_key) = &config.api_key {
        request = request.bearer_auth(api_key);
    }
    let response = request
        .send()
        .context("no se pudo conectar con el proveedor de embeddings")?;
    let status = response.status();
    let body = response.text()?;
    if !status.is_success() {
        bail!(
            "el proveedor de embeddings devolvió {}: {}",
            status,
            body.chars().take(500).collect::<String>()
        );
    }
    let value: Value =
        serde_json::from_str(&body).context("la respuesta de embeddings no es JSON")?;
    let data = value
        .get("data")
        .and_then(Value::as_array)
        .ok_or_else(|| anyhow::anyhow!("respuesta sin campo data"))?;
    if data.len() != texts.len() {
        bail!(
            "se esperaban {} embeddings y llegaron {}",
            texts.len(),
            data.len()
        );
    }
    let mut vectors = Vec::with_capacity(data.len());
    let mut dimensions = None;
    for item in data {
        let embedding = item
            .get("embedding")
            .and_then(Value::as_array)
            .ok_or_else(|| anyhow::anyhow!("embedding sin array"))?;
        let vector: Vec<f32> = embedding
            .iter()
            .map(|value| {
                value
                    .as_f64()
                    .map(|number| number as f32)
                    .ok_or_else(|| anyhow::anyhow!("valor de embedding inválido"))
            })
            .collect::<Result<_>>()?;
        if let Some(expected) = dimensions {
            if vector.len() != expected {
                bail!("dimensiones inconsistentes en la respuesta de embeddings");
            }
        } else {
            dimensions = Some(vector.len());
        }
        if let Some(expected) = config.dimensions
            && vector.len() != expected
        {
            bail!(
                "el embedding tiene {} dimensiones y se esperaban {}",
                vector.len(),
                expected
            );
        }
        vectors.push(vector);
    }
    Ok(vectors)
}

pub fn cosine(left: &[f32], right: &[f32]) -> f32 {
    if left.len() != right.len() || left.is_empty() {
        return 0.0;
    }
    let mut dot = 0.0;
    let mut left_norm = 0.0;
    let mut right_norm = 0.0;
    for (a, b) in left.iter().zip(right.iter()) {
        dot += a * b;
        left_norm += a * a;
        right_norm += b * b;
    }
    if left_norm == 0.0 || right_norm == 0.0 {
        return 0.0;
    }
    dot / (left_norm.sqrt() * right_norm.sqrt())
}

#[cfg(test)]
mod tests {
    use super::*;
    use axum::{Json, Router, routing::post};

    async fn mock_embeddings() -> Json<Value> {
        Json(json!({
            "data": [
                {"embedding": [1.0, 0.0]},
                {"embedding": [0.0, 1.0]}
            ]
        }))
    }

    #[test]
    fn embeds_and_scores() {
        let runtime = tokio::runtime::Builder::new_multi_thread()
            .enable_all()
            .build()
            .unwrap();
        let (address, handle) = runtime.block_on(async {
            let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
            let address = listener.local_addr().unwrap();
            let app = Router::new().route("/v1/embeddings", post(mock_embeddings));
            let handle = tokio::spawn(async move {
                axum::serve(listener, app).await.unwrap();
            });
            (address, handle)
        });
        let config = EmbeddingConfig {
            base_url: format!("http://{address}/v1"),
            model: "test".into(),
            api_key: None,
            dimensions: Some(2),
        };
        let vectors = embed_texts(&config, &["uno".into(), "dos".into()]).unwrap();
        assert_eq!(vectors, vec![vec![1.0, 0.0], vec![0.0, 1.0]]);
        assert!((cosine(&vectors[0], &vectors[0]) - 1.0).abs() < 1e-6);
        assert!((cosine(&vectors[0], &vectors[1])).abs() < 1e-6);
        handle.abort();
    }
}
