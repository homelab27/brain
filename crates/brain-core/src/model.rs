use std::fmt;
use std::str::FromStr;

use serde::{Deserialize, Serialize};

use crate::BrainError;

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct Brain {
    pub id: String,
    pub slug: String,
    pub name: String,
    pub description: String,
    pub kind: BrainKind,
    pub status: BrainStatus,
    pub settings: serde_json::Value,
    pub created_at: String,
    pub updated_at: String,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum BrainKind {
    Project,
    Knowledge,
    Infrastructure,
    Personal,
    Research,
    Global,
    MultiRepo,
}

impl BrainKind {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Project => "project",
            Self::Knowledge => "knowledge",
            Self::Infrastructure => "infrastructure",
            Self::Personal => "personal",
            Self::Research => "research",
            Self::Global => "global",
            Self::MultiRepo => "multi_repo",
        }
    }
}

impl FromStr for BrainKind {
    type Err = String;

    fn from_str(value: &str) -> Result<Self, Self::Err> {
        match value.trim().to_ascii_lowercase().as_str() {
            "project" | "proyecto" => Ok(Self::Project),
            "knowledge" | "conocimiento" => Ok(Self::Knowledge),
            "infrastructure" | "infraestructura" => Ok(Self::Infrastructure),
            "personal" => Ok(Self::Personal),
            "research" | "investigacion" | "investigación" => Ok(Self::Research),
            "global" => Ok(Self::Global),
            "multi_repo" | "multirepo" | "multirepositorio" => Ok(Self::MultiRepo),
            other => Err(format!(
                "tipo de brain inválido: '{other}' (project, knowledge, infrastructure, personal, research, global, multi_repo)"
            )),
        }
    }
}

impl fmt::Display for BrainKind {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum BrainStatus {
    Active,
    Archived,
}

impl BrainStatus {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Active => "active",
            Self::Archived => "archived",
        }
    }
}

impl FromStr for BrainStatus {
    type Err = String;

    fn from_str(value: &str) -> Result<Self, Self::Err> {
        match value {
            "active" => Ok(Self::Active),
            "archived" => Ok(Self::Archived),
            other => Err(format!("estado de brain inválido: '{other}'")),
        }
    }
}

impl fmt::Display for BrainStatus {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

pub fn slugify(name: &str) -> Result<String, BrainError> {
    let mut slug = String::new();
    for ch in name.trim().chars() {
        if ch.is_ascii_alphanumeric() {
            slug.push(ch.to_ascii_lowercase());
        } else if !slug.is_empty() && !slug.ends_with('-') {
            slug.push('-');
        }
    }
    let slug = slug.trim_matches('-');
    let slug: String = slug.chars().take(64).collect();
    let slug = slug.trim_end_matches('-');
    if slug.is_empty() {
        return Err(BrainError::Invalid(
            "el nombre no produce un slug válido".into(),
        ));
    }
    validate_slug(slug)?;
    Ok(slug.to_string())
}

pub fn validate_slug(slug: &str) -> Result<(), BrainError> {
    if slug.is_empty() || slug.len() > 64 {
        return Err(BrainError::Invalid(
            "el slug debe tener entre 1 y 64 caracteres".into(),
        ));
    }
    if slug.starts_with('-') || slug.ends_with('-') || slug.contains("--") {
        return Err(BrainError::Invalid(
            "el slug no puede empezar/terminar con '-' ni contener '--'".into(),
        ));
    }
    if !slug
        .chars()
        .all(|ch| ch.is_ascii_lowercase() || ch.is_ascii_digit() || ch == '-')
    {
        return Err(BrainError::Invalid(
            "el slug solo admite minúsculas ASCII, dígitos y '-'".into(),
        ));
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn slugify_normalizes_names() {
        assert_eq!(slugify("Homelab 27").unwrap(), "homelab-27");
        assert_eq!(
            slugify("  Brain — local-first ").unwrap(),
            "brain-local-first"
        );
        assert_eq!(slugify("a--b__c").unwrap(), "a-b-c");
        assert!(slugify("---").is_err());
    }

    #[test]
    fn validate_slug_rejects_bad_values() {
        assert!(validate_slug("brain").is_ok());
        assert!(validate_slug("brain-2").is_ok());
        assert!(validate_slug("-brain").is_err());
        assert!(validate_slug("brain-").is_err());
        assert!(validate_slug("brain--x").is_err());
        assert!(validate_slug("Brain").is_err());
        assert!(validate_slug("").is_err());
    }

    #[test]
    fn kinds_and_statuses_parse() {
        assert_eq!("proyecto".parse::<BrainKind>().unwrap(), BrainKind::Project);
        assert_eq!(
            "multi_repo".parse::<BrainKind>().unwrap(),
            BrainKind::MultiRepo
        );
        assert!("otro".parse::<BrainKind>().is_err());
        assert_eq!(
            "archived".parse::<BrainStatus>().unwrap(),
            BrainStatus::Archived
        );
    }
}
