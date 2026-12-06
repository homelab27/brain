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

Fase 0 completada (2026-12-06): ADRs, workspace Cargo, esquema SQLite v1 con FTS5, fixtures y CI.

```bash
cargo test --workspace
cargo run -p brain-cli -- --home ~/.brain init
```

## Documentación

- [Prompt maestro](docs/Brain-Prompt-Maestro.md)
- Proyecto en Manager 2.0: https://manager.destroyer.me

El LLM es intercambiable; el harness es intercambiable; el conocimiento permanece bajo control del usuario.
