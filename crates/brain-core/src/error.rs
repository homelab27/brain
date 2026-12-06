use thiserror::Error;

#[derive(Debug, Error)]
pub enum BrainError {
    #[error("error de almacenamiento: {0}")]
    Storage(String),
    #[error("no encontrado: {0}")]
    NotFound(String),
    #[error("conflicto: {0}")]
    Conflict(String),
    #[error("entrada inválida: {0}")]
    Invalid(String),
    #[error(transparent)]
    Io(#[from] std::io::Error),
}
