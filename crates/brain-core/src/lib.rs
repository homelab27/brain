//! Dominio compartido de Brain.

pub mod error;
pub mod model;

pub use error::BrainError;
pub use model::{Brain, BrainKind, BrainStatus, slugify, validate_slug};

/// Versión del formato de conocimiento que espera esta compilación.
pub const SCHEMA_VERSION: u32 = 1;

/// Identificador ordenable (UUIDv7) para entidades y eventos.
pub fn new_id() -> String {
    uuid::Uuid::now_v7().to_string()
}
