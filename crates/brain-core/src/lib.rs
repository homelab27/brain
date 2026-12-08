//! Dominio compartido de Brain.

use uuid::Uuid;

pub mod context;
pub mod embeddings;
pub mod error;
pub mod generation;
pub mod governance;
pub mod graph;
pub mod knowledge;
pub mod model;
pub mod scan;
pub mod session;
pub mod sync;

pub use context::{
    ContextExclusion, ContextItem, ContextPack, ContextPackInfo, ContextRequest, estimate_tokens,
};
pub use embeddings::{EmbeddingProfileInfo, EmbeddingStats, HybridHit};
pub use error::BrainError;
pub use generation::{GeneratedItem, GenerationJob};
pub use governance::{AuditEvent, CuratorProposal, DoctorFinding, DoctorReport};
pub use graph::{CodeGraphStats, CommitGraphStats, CommitInfo, GraphImpactNode};
pub use knowledge::{
    CorrectionDetail, DecisionDetail, DiscoveryDetail, GraphNeighbor, GraphStats, ItemSource,
    ItemStatus, KnowledgeItem, KnowledgeRelation, KnowledgeRevision, KnowledgeSource,
    KnowledgeType, Priority, RelationOrigin, RelationType, ReviewRequest, ReviewStatus, Scope,
    SourceKind, Tag,
};
pub use model::{Brain, BrainKind, BrainStatus, slugify, validate_slug};
pub use scan::{
    CodeFileInfo, Repository, ScanChunk, ScanFile, ScanReport, ScanStats, ScanSymbol, SymbolHit,
};
pub use session::{Session, SessionEvent, SessionStatus, SessionSummary, SessionSummaryInput};
pub use sync::{JobInfo, ScanSnapshotInfo, SyncReport};

/// Versión del esquema que espera esta compilación.
pub const SCHEMA_VERSION: u32 = 6;

/// Identificador ordenable (UUIDv7) para entidades y eventos.
pub fn new_id() -> String {
    Uuid::now_v7().to_string()
}
