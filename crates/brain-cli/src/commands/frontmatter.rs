use anyhow::Result;
use serde::{Deserialize, Serialize};

#[derive(Debug, Default, Clone, Serialize, Deserialize)]
pub struct FrontMatter {
    pub id: Option<String>,
    pub brain: Option<String>,
    #[serde(rename = "type")]
    pub kind: Option<String>,
    pub card_type: Option<String>,
    pub slug: Option<String>,
    pub title: Option<String>,
    pub summary: Option<String>,
    pub status: Option<String>,
    pub priority: Option<String>,
    pub scope: Option<String>,
    pub tags: Option<Vec<String>>,
    pub source: Option<String>,
    pub sources: Option<Vec<FrontSource>>,
    pub rationale: Option<String>,
    pub alternatives: Option<Vec<String>>,
    pub consequences: Option<String>,
    pub context: Option<String>,
    pub solution: Option<String>,
    pub prevents: Option<String>,
    pub evidence: Option<String>,
    pub confidence: Option<f64>,
    pub created_at: Option<String>,
    pub updated_at: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct FrontSource {
    pub kind: String,
    pub path: Option<String>,
    pub symbol: Option<String>,
    pub url: Option<String>,
    pub commit: Option<String>,
    pub start_line: Option<i64>,
    pub end_line: Option<i64>,
}

pub fn render(front_matter: &FrontMatter, body: &str) -> Result<String> {
    let yaml = serde_yaml_ng::to_string(front_matter)?;
    let yaml = yaml.trim_end();
    Ok(format!("---\n{yaml}\n---\n\n{body}\n"))
}

pub fn parse(text: &str) -> Result<(FrontMatter, &str)> {
    let Some(rest) = text.strip_prefix("---\n") else {
        return Ok((FrontMatter::default(), text));
    };
    let Some(end) = rest.find("\n---") else {
        return Ok((FrontMatter::default(), text));
    };
    let yaml = &rest[..end];
    let mut body = &rest[end + 4..];
    body = body.strip_prefix('\n').unwrap_or(body);
    let front_matter = serde_yaml_ng::from_str(yaml)?;
    Ok((front_matter, body))
}
