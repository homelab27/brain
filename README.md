# Brain

Infraestructura de conocimiento local-first, multiproyecto y multiagente. Centraliza memoria, documentación, conocimiento e inteligencia de código para que cualquier agente (Claude Code, Qoder, Qwen Code, OpenCode, Codex, Hermes…) trabaje sobre el mismo conocimiento.

## Stack

- Motor: Rust (workspace Cargo)
- Almacenamiento: SQLite + FTS5 (BM25)
- CLI/TUI: Clap + Ratatui
- MCP: rmcp (STDIO; Streamable HTTP opcional en loopback)
- Sin dependencia de servidor externo, Docker ni proveedor de IA

## Estado

Fases 0-14 completadas (2026-12-06): Brain local-first con Rust/SQLite, memoria, BM25, MCP, portabilidad, backups, wiki, cards, grafos, TUI, API, scanner, Git Sync, Context Engine, Doctor, Curator, auditoría, LLM, embeddings híbridos y Agent Bridge. `brain web` añade un buscador local en el navegador con ayuda integrada. Versión actual: 1.6.0; el historial completo está en el [CHANGELOG](CHANGELOG.md).

```bash
brain create "Homelab 27" --kind infrastructure
brain --brain homelab-27 remember "FTS5 permite BM25" --title FTS5
brain --brain homelab-27 repo add /ruta/al/repo
brain --brain homelab-27 scan /ruta/al/repo
brain --brain homelab-27 symbols scan --limit 10
brain --brain homelab-27 graph code-build
brain --brain homelab-27 graph impact hello --depth 3
brain --brain homelab-27 graph dependencies src/lib.rs
brain --brain homelab-27 sync /ruta/al/repo
brain --brain homelab-27 watch /ruta/al/repo --interval-sec 3
brain --brain homelab-27 daemon
brain --brain homelab-27 jobs list
brain --brain homelab-27 context build "migración de producción" --budget 6k
brain --brain homelab-27 context list
brain --brain homelab-27 doctor run
brain --brain homelab-27 curator run
brain --brain homelab-27 curator list
brain --brain homelab-27 audit list
brain llm status
brain --brain homelab-27 generate wiki "documentar la API"
brain --brain homelab-27 generate submit <job> --file items.json
brain --brain homelab-27 generate list
brain --brain homelab-27 embeddings build
brain --brain homelab-27 embeddings status
brain --brain homelab-27 search "SQLite" --mode hybrid
brain --brain homelab-27 embeddings clear --yes
brain agents list
brain agents detect .
brain agents install claude-code . --brain homelab-27 --instructions
brain agents uninstall claude-code .
brain --brain homelab-27 files
brain tui
brain web
brain serve --addr 127.0.0.1:8787
```

Los binarios precompilados del CLI para Apple Silicon e Intel se publican en [Releases](https://github.com/homelab27/brain/releases) al subir una etiqueta `v*`. También puedes publicarlos desde tu Mac con `scripts/release-local.sh` ([guía](docs/release-local.md)).

Para buscar desde el navegador, ejecuta `brain web` y abre [http://127.0.0.1:8788](http://127.0.0.1:8788). La web es de solo lectura y no pide token. La API de integraciones (`brain serve`) requiere `Authorization: Bearer <token>`.

Servidor MCP por STDIO:

```json
{"mcpServers":{"brain":{"command":"/ruta/a/brain","args":["--brain","homelab-27","mcp"]}}}
```

## Plugin de Claude

Brain se instala como plugin (MCP, hooks de sesión y skills) desde el marketplace del propio repo:

```bash
claude plugin marketplace add homelab27/brain
claude plugin install brain@homelab27 --scope user
```

En Claude Desktop: `Customize > Plugins > Add > Add marketplace` con `homelab27/brain`. La versión del plugin sigue la de Brain; al publicar una release, los clientes se actualizan con `/plugin marketplace update homelab27`. Detalles en [`plugins/brain/README.md`](plugins/brain/README.md). La vía manual `brain agents install claude ...` sigue disponible.

Datos en `~/.brain/` (o `--home`/`BRAIN_HOME`): `brain.db`, `config.toml`, adjuntos, backups, exports, logs, cache, índices y plantillas.

## Verificación

115 tests automatizados (`cargo test --workspace`) y CI en Linux/macOS.

## Documentación

- [Guía de uso](docs/USO.md) — CLI, TUI, web, API, MCP, backups y migraciones.
- [Prompt maestro](docs/Brain-Prompt-Maestro.md) — visión de producto y principios.
- [ADRs](docs/adr/) — 19 decisiones de arquitectura con contexto y alternativas.
- [Agent Bridge](docs/agent-bridge.md) — integración por harness y limitaciones.
- [Release local](docs/release-local.md) — publicación de binarios desde tu Mac.
- [CHANGELOG](CHANGELOG.md) — historial de versiones.
- Proyecto en Manager 2.0: https://manager.destroyer.me

El LLM es intercambiable; el harness es intercambiable; el conocimiento permanece bajo control del usuario.
