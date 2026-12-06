//! Dominio compartido de Brain.

use uuid::Uuid;

pub mod error;
pub mod knowledge;
pub mod model;
pub mod session;

pub use error::BrainError;
pub use knowledge::{
    CorrectionDetail, DecisionDetail, DiscoveryDetail, GraphNeighbor, GraphStats, ItemSource,
    ItemStatus, KnowledgeItem, KnowledgeRelation, KnowledgeRevision, KnowledgeSource,
    KnowledgeType, Priority, RelationOrigin, RelationType, ReviewRequest, ReviewStatus, Scope,
    SourceKind, Tag,
};
pub use model::{Brain, BrainKind, BrainStatus, slugify, validate_slug};
pub use session::{Session, SessionEvent, SessionStatus, SessionSummary, SessionSummaryInput};

/// Versión del esquema que espera esta compilación.
pub const SCHEMA_VERSION: u32 = 3;

/// Identificador ordenable (UUIDv7) para entidades y eventos.
pub fn new_id() -> String {
    Uuid::now_v7().to_string()
}
