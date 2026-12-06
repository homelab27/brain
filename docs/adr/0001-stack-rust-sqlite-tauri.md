# ADR-001: Stack Rust, SQLite y Tauri

- Estado: aceptado
- Fecha: 2026-12-06

## Contexto

Brain debe ser local-first, ligero, portable y utilizable desde cualquier agente. El plan detallado contemplaba Go + Wails, pero la instrucción final del proyecto fija Rust como motor.

## Decisión

- Motor y dominio en Rust estable (edición 2024), workspace Cargo modular.
- SQLite empaquetado con `rusqlite` y FTS5 con BM25.
- Escritorio con Tauri + React + TypeScript; CLI con Clap; TUI con Ratatui.
- Asincronía con Tokio; API local opcional con Axum; MCP con `rmcp`.
- Análisis sintáctico con Tree-sitter; serialización con Serde.

## Consecuencias

- Un único dominio compartido por Desktop, CLI, TUI, API y MCP.
- SQLite embebido: sin Docker ni PostgreSQL.
- macOS Apple Silicon como objetivo inicial; Linux y Windows después.
- El rendimiento se medirá con fixtures y presupuestos, sin presuponerlo.
