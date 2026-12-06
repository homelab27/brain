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

Fases 0-1 completadas (2026-12-06): workspace, esquema SQLite v1, registry de brains, configuración, seguridad y CLI.

```bash
cargo run -p brain-cli -- create "Homelab 27" --kind infrastructure
cargo run -p brain-cli -- list
cargo run -p brain-cli -- show homelab-27
```

Datos en `~/.brain/` (o `--home`/`BRAIN_HOME`): `brain.db`, `config.toml`, adjuntos, backups, exports, logs, cache, índices y plantillas.

## Documentación

- [Prompt maestro](docs/Brain-Prompt-Maestro.md)
- Proyecto en Manager 2.0: https://manager.destroyer.me

El LLM es intercambiable; el harness es intercambiable; el conocimiento permanece bajo control del usuario.
