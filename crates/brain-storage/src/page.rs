//! Páginas markdown con frontmatter: modelo, parseo y serialización.

use std::collections::BTreeMap;
use std::time::{SystemTime, UNIX_EPOCH};

use brain_core::BrainError;
use serde::{Deserialize, Deserializer, Serialize};
use serde_yaml_ng::Value;

/// Tipos de página admitidos.
pub const PAGE_TYPES: &[&str] = &[
    "memory",
    "decision",
    "discovery",
    "correction",
    "wiki",
    "incidencia",
    "doc",
    "session",
];

pub const PAGE_STATUSES: &[&str] = &["active", "superseded", "archived"];

#[derive(Debug, Clone, Serialize, PartialEq)]
pub struct Relation {
    #[serde(rename = "type")]
    pub kind: String,
    pub target: String,
}

impl Relation {
    pub fn new(kind: impl Into<String>, target: impl Into<String>) -> Self {
        Self {
            kind: kind.into(),
            target: target.into(),
        }
    }
}

impl<'de> Deserialize<'de> for Relation {
    fn deserialize<D>(deserializer: D) -> Result<Self, D::Error>
    where
        D: Deserializer<'de>,
    {
        #[derive(Deserialize)]
        #[serde(untagged)]
        enum Repr {
            Simple(String),
            Typed {
                #[serde(rename = "type", default = "default_relation")]
                kind: String,
                target: String,
            },
        }
        match Repr::deserialize(deserializer)? {
            Repr::Simple(target) => Ok(Self {
                kind: default_relation(),
                target,
            }),
            Repr::Typed { kind, target } => Ok(Self { kind, target }),
        }
    }
}

fn default_relation() -> String {
    "related_to".into()
}

fn default_status() -> String {
    "active".into()
}

/// Página de la wiki: metadatos tipados en frontmatter YAML y cuerpo markdown.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct Page {
    pub id: String,
    pub title: String,
    #[serde(rename = "type")]
    pub kind: String,
    #[serde(default = "default_status")]
    pub status: String,
    #[serde(default)]
    pub summary: String,
    #[serde(default)]
    pub tags: Vec<String>,
    #[serde(default)]
    pub created: String,
    #[serde(default)]
    pub updated: String,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub related: Vec<Relation>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub sources: Vec<String>,
    #[serde(flatten)]
    pub extra: BTreeMap<String, Value>,
    #[serde(skip)]
    pub body: String,
}

impl Page {
    pub fn new(kind: &str, title: &str, body: &str, tags: Vec<String>) -> Self {
        let now = now_iso();
        Self {
            id: String::new(),
            title: title.trim().to_string(),
            kind: kind.to_string(),
            status: "active".into(),
            summary: first_line(body).chars().take(200).collect(),
            tags,
            created: now.clone(),
            updated: now,
            related: Vec::new(),
            sources: Vec::new(),
            extra: BTreeMap::new(),
            body: body.trim().to_string(),
        }
    }

    pub fn with_summary(mut self, summary: impl Into<String>) -> Self {
        self.summary = summary.into();
        self
    }

    pub fn with_extra(mut self, key: &str, value: impl Into<Value>) -> Self {
        self.extra.insert(key.to_string(), value.into());
        self
    }

    pub fn with_related(mut self, kind: &str, target: &str) -> Self {
        self.related.push(Relation::new(kind, target));
        self
    }
}

pub fn default_status_value() -> String {
    default_status()
}

/// Primera línea no vacía del cuerpo, recortada.
pub fn first_line(text: &str) -> String {
    text.lines()
        .map(str::trim)
        .find(|line| !line.is_empty())
        .unwrap_or("")
        .to_string()
}

/// Fecha y hora UTC en formato ISO-8601 sin dependencias externas.
pub fn now_iso() -> String {
    let seconds = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|duration| duration.as_secs() as i64)
        .unwrap_or(0);
    iso_from_unix(seconds)
}

pub fn iso_from_unix(seconds: i64) -> String {
    let days = seconds.div_euclid(86_400);
    let secs_of_day = seconds.rem_euclid(86_400);
    let (year, month, day) = civil_from_days(days);
    format!(
        "{year:04}-{month:02}-{day:02}T{:02}:{:02}:{:02}Z",
        secs_of_day / 3600,
        (secs_of_day % 3600) / 60,
        secs_of_day % 60
    )
}

/// Algoritmo civil_from_days de Howard Hinnant.
fn civil_from_days(days_since_epoch: i64) -> (i64, u32, u32) {
    let z = days_since_epoch + 719_468;
    let era = if z >= 0 { z } else { z - 146_096 } / 146_097;
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let y = yoe + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let day = (doy - (153 * mp + 2) / 5 + 1) as u32;
    let month = if mp < 10 { mp + 3 } else { mp - 9 } as u32;
    (if month <= 2 { y + 1 } else { y }, month, day)
}

/// Serializa una página a markdown con frontmatter.
pub fn render_page(page: &Page) -> Result<String, BrainError> {
    let yaml = serde_yaml_ng::to_string(page).map_err(|error| {
        BrainError::Storage(format!("no se pudo serializar frontmatter: {error}"))
    })?;
    let mut out = String::from("---\n");
    out.push_str(yaml.trim_end());
    out.push_str("\n---\n\n");
    if !page.body.is_empty() {
        out.push_str(page.body.trim_end());
        out.push('\n');
    }
    Ok(out)
}

/// Parsea markdown con frontmatter YAML.
pub fn parse_page(text: &str) -> Result<Page, BrainError> {
    let Some(rest) = text.strip_prefix("---\n") else {
        return Err(BrainError::Invalid(
            "frontmatter ausente: el fichero debe empezar por '---'".into(),
        ));
    };
    let Some((yaml, body)) = rest.split_once("\n---") else {
        return Err(BrainError::Invalid("frontmatter sin cierre '---'".into()));
    };
    let body = body.strip_prefix('\n').unwrap_or(body);
    let mut page: Page = serde_yaml_ng::from_str(yaml)
        .map_err(|error| BrainError::Invalid(format!("frontmatter inválido: {error}")))?;
    page.body = body.trim_start_matches('\n').trim_end().to_string();
    if page.id.trim().is_empty() {
        return Err(BrainError::Invalid("frontmatter sin 'id'".into()));
    }
    if page.title.trim().is_empty() {
        return Err(BrainError::Invalid("frontmatter sin 'title'".into()));
    }
    Ok(page)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn roundtrip_page() {
        let mut page = Page::new(
            "decision",
            "Usar SQLite",
            "Cuerpo de la decisión",
            vec!["db".into()],
        )
        .with_summary("resumen");
        page.id = "usar-sqlite".into();
        page.related.push(Relation::new("supersedes", "otra"));
        page.extra
            .insert("rationale".into(), Value::String("simple".into()));
        let text = render_page(&page).unwrap();
        assert!(text.starts_with("---\n"));
        let parsed = parse_page(&text).unwrap();
        assert_eq!(parsed, page);
    }

    #[test]
    fn relation_accepts_string_or_map() {
        let yaml = "related:\n  - vieja\n  - type: supersedes\n    target: nueva\n";
        let page: Page =
            serde_yaml_ng::from_str(&format!("id: x\ntitle: X\ntype: wiki\n{yaml}")).unwrap();
        assert_eq!(page.related.len(), 2);
        assert_eq!(page.related[0].kind, "related_to");
        assert_eq!(page.related[1].kind, "supersedes");
    }

    #[test]
    fn rejects_missing_frontmatter() {
        assert!(parse_page("# solo markdown").is_err());
        assert!(parse_page("---\nid: x\n").is_err());
    }

    #[test]
    fn iso_dates() {
        assert_eq!(iso_from_unix(0), "1970-01-01T00:00:00Z");
        assert_eq!(iso_from_unix(1_700_000_000), "2023-11-14T22:13:20Z");
    }
}
