# Brain

Infraestructura de conocimiento local-first, multiproyecto y multiagente. Centraliza memoria, documentación, conocimiento e inteligencia de código para que cualquier agente (Claude Code, Qoder, Qwen Code, OpenCode, Codex, Hermes…) trabaje sobre el mismo conocimiento.

## Stack

- Motor: Rust (workspace Cargo)
- Almacenamiento: SQLite + FTS5 (BM25)
- Escritorio: Tauri + React + TypeScript
- CLI/TUI: Clap + Ratatui
- MCP: rmcp (STDIO; Streamable HTTP opcional en loopback)
- Sin dependencia de servidor externo, Docker ni proveedor de IA

## Estado

Fase 0 pendiente: ADRs, esqueleto del workspace, esquema SQLite y CI.

## Documentación

- [Prompt maestro](docs/Brain-Prompt-Maestro.md)
- Proyecto en Manager 2.0: https://manager.destroyer.me

El LLM es intercambiable; el harness es intercambiable; el conocimiento permanece bajo control del usuario.
