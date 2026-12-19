//! Buscador web local de solo lectura de Brain sobre los cerebros markdown.

pub mod web;

pub use web::{CommandHelp, serve_web, serve_web_with_help};
