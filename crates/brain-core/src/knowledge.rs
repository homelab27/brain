use serde::{Deserialize, Serialize};

macro_rules! string_enum {
    (
        $(#[$meta:meta])*
        $name:ident { $($variant:ident => $text:literal),+ $(,)? }
    ) => {
        #[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
        $(#[$meta])*
        pub enum $name {
            $($variant),+
        }

        impl $name {
            pub fn as_str(self) -> &'static str {
                match self {
                    $(Self::$variant => $text),+
                }
            }
        }

        impl std::str::FromStr for $name {
            type Err = String;

            fn from_str(value: &str) -> Result<Self, Self::Err> {
                match value.trim() {
                    $($text => Ok(Self::$variant),)+
                    other => Err(format!(
                        "valor inválido para {}: '{}'",
                        stringify!($name),
                        other
                    )),
                }
            }
        }

        impl std::fmt::Display for $name {
            fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
                f.write_str(self.as_str())
            }
        }
    };
}

string_enum!(
    #[serde(rename_all = "snake_case")]
    KnowledgeType {
        Wiki => "wiki",
        Card => "card",
        Specification => "specification",
        Memory => "memory",
        Decision => "decision",
        Discovery => "discovery",
        Correction => "correction",
        Rule => "rule",
    }
);

string_enum!(
    #[serde(rename_all = "snake_case")]
    ItemStatus {
        Draft => "draft",
        PendingReview => "pending_review",
        Verified => "verified",
        Active => "active",
        Accepted => "accepted",
        Proposed => "proposed",
        Deprecated => "deprecated",
        Superseded => "superseded",
        Archived => "archived",
    }
);

string_enum!(
    #[serde(rename_all = "snake_case")]
    Priority {
        Critical => "critical",
        High => "high",
        Normal => "normal",
        Low => "low",
    }
);

string_enum!(
    #[serde(rename_all = "snake_case")]
    ItemSource {
        Manual => "manual",
        Scan => "scan",
        Agent => "agent",
        Import => "import",
        Curator => "curator",
        Doctor => "doctor",
    }
);

string_enum!(
    #[serde(rename_all = "snake_case")]
    Scope {
        Brain => "brain",
        Project => "project",
        Workspace => "workspace",
        Global => "global",
    }
);

string_enum!(
    #[serde(rename_all = "snake_case")]
    RelationType {
        RelatedTo => "related_to",
        Supersedes => "supersedes",
        Contradicts => "contradicts",
        DerivedFrom => "derived_from",
        GovernedBy => "governed_by",
        DocumentedBy => "documented_by",
        Solves => "solves",
        Documents => "documents",
        Supports => "supports",
    }
);

string_enum!(
    #[serde(rename_all = "snake_case")]
    RelationOrigin {
        Manual => "manual",
        Scan => "scan",
        Agent => "agent",
        Curator => "curator",
        Doctor => "doctor",
    }
);

string_enum!(
    #[serde(rename_all = "snake_case")]
    SourceKind {
        File => "file",
        Symbol => "symbol",
        Commit => "commit",
        Url => "url",
        Session => "session",
        Decision => "decision",
        Card => "card",
    }
);

string_enum!(
    #[serde(rename_all = "snake_case")]
    ReviewStatus {
        Pending => "pending",
        Approved => "approved",
        Rejected => "rejected",
    }
);

#[allow(clippy::derivable_impls)]
impl Default for Priority {
    fn default() -> Self {
        Self::Normal
    }
}

#[allow(clippy::derivable_impls)]
impl Default for Scope {
    fn default() -> Self {
        Self::Brain
    }
}

#[allow(clippy::derivable_impls)]
impl Default for ItemSource {
    fn default() -> Self {
        Self::Manual
    }
}

impl KnowledgeType {
    pub fn default_status(self) -> ItemStatus {
        match self {
            Self::Decision => ItemStatus::Accepted,
            Self::Memory | Self::Discovery | Self::Correction => ItemStatus::Active,
            _ => ItemStatus::Draft,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct KnowledgeItem {
    pub id: String,
    pub brain_id: String,
    pub kind: KnowledgeType,
    pub card_type: Option<String>,
    pub slug: String,
    pub title: String,
    pub summary: String,
    pub content: String,
    pub status: ItemStatus,
    pub priority: Priority,
    pub scope: Scope,
    pub language: Option<String>,
    pub branch: Option<String>,
    pub commit_hash: Option<String>,
    pub revision: u32,
    pub author: Option<String>,
    pub source: ItemSource,
    pub metadata: serde_json::Value,
    pub content_hash: String,
    pub created_at: String,
    pub updated_at: String,
    pub deleted_at: Option<String>,
    pub tags: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct KnowledgeRevision {
    pub id: String,
    pub item_id: String,
    pub revision: u32,
    pub title: String,
    pub summary: String,
    pub content: String,
    pub metadata: serde_json::Value,
    pub author: Option<String>,
    pub created_at: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct KnowledgeSource {
    pub id: String,
    pub item_id: String,
    pub kind: SourceKind,
    pub path: Option<String>,
    pub symbol: Option<String>,
    pub start_line: Option<i64>,
    pub end_line: Option<i64>,
    pub commit_hash: Option<String>,
    pub content_hash: Option<String>,
    pub url: Option<String>,
    pub metadata: serde_json::Value,
    pub created_at: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct KnowledgeRelation {
    pub id: String,
    pub brain_id: String,
    pub source_id: String,
    pub target_id: String,
    pub relation_type: RelationType,
    pub confidence: f64,
    pub origin: RelationOrigin,
    pub metadata: serde_json::Value,
    pub created_at: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct Tag {
    pub id: String,
    pub brain_id: String,
    pub name: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct DecisionDetail {
    pub item_id: String,
    pub rationale: String,
    pub alternatives: serde_json::Value,
    pub consequences: String,
    pub superseded_by: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct CorrectionDetail {
    pub item_id: String,
    pub context: String,
    pub solution: String,
    pub prevents: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct DiscoveryDetail {
    pub item_id: String,
    pub evidence: String,
    pub confidence: f64,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct ReviewRequest {
    pub id: String,
    pub brain_id: String,
    pub item_id: Option<String>,
    pub status: ReviewStatus,
    pub requested_by: Option<String>,
    pub resolved_by: Option<String>,
    pub resolved_at: Option<String>,
    pub notes: String,
    pub created_at: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct GraphNeighbor {
    pub id: String,
    pub title: String,
    pub kind: KnowledgeType,
    pub relation: String,
    pub depth: u32,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct GraphStats {
    pub nodes: i64,
    pub edges: i64,
}
