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

Fases 0-4 completadas (2026-12-06): workspace, esquema SQLite v3, brains, memoria, sesiones, búsqueda BM25, MCP, import/export, backups, wiki manual, Knowledge Cards con revisión y grafo.

```bash
brain create "Homelab 27" --kind infrastructure
brain --brain homelab-27 wiki create "Arquitectura" --content "Vista general"
brain --brain homelab-27 card create "Protección" --card-type constraint --priority critical --content "No borrar datos"
brain --brain homelab-27 card review proteccion --by qoder
brain --brain homelab-27 card approve proteccion --by destroyer
brain --brain homelab-27 relate arquitectura produccion --relation documents
brain --brain homelab-27 graph sync
brain --brain homelab-27 graph neighbors arquitectura --depth 2
```

Servidor MCP por STDIO:

```json
{"mcpServers":{"brain":{"command":"/ruta/a/brain","args":["--brain","homelab-27","mcp"]}}}
```

Datos en `~/.brain/` (o `--home`/`BRAIN_HOME`): `brain.db`, `config.toml`, adjuntos, backups, exports, logs, cache, índices y plantillas.

## Documentación

- [Prompt maestro](docs/Brain-Prompt-Maestro.md)
- Proyecto en Manager 2.0: https://manager.destroyer.me

El LLM es intercambiable; el harness es intercambiable; el conocimiento permanece bajo control del usuario.
