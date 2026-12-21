<p align="center">
  <img src="brain-logos/brain-serio-256.png" width="128" alt="Logo de Brain">
</p>

# Brain

Wiki markdown local-first, multiproyecto y multiagente. Cada cerebro es un repositorio git de ficheros markdown: cualquier agente los lee y escribe sin integración. Brain añade capas finas y opcionales encima: CLI, MCP sobre STDIO, hook de sesión acotado y buscador web de solo lectura.

## Stack

- Motor y CLI: Rust (workspace Cargo, 5 crates).
- Fuente de verdad: markdown + YAML frontmatter en repos git por cerebro.
- Búsqueda: índice FTS5 derivado y reconstruible (`.brain/index.sqlite`); sin embeddings.
- MCP: `rmcp` sobre STDIO.
- Web: Axum en loopback, solo lectura y sin token.

## Estado

Versión 2.5.0 (2026-12-21): añade el plugin nativo de DeepSeek Harness (`plugins/dsh-brain-local`), con contexto automático al iniciar sesión y recordatorio de cierre. Incluye de 2.4.0 `brain history` (historial y diff git de una página), `brain links` (backlinks) y auto-commit al escribir páginas en cerebros con git. Incluye el grafo de relaciones en Brain Web (2.3.0) y el sistema de diseño de gitmanual sobre el pivote markdown-first de 2.0.0 (`raw/`, wiki markdown, `AGENTS.md`, `index.md`, `log.md`, git). El almacén SQLite 1.x se exporta con `brain export`; el historial completo está en el [CHANGELOG](CHANGELOG.md) y la decisión en el [ADR 0020](docs/adr/0020-markdown-first.md).

```bash
brain init
brain create "Homelab 27" --slug homelab-27 --kind infrastructure
brain --brain homelab-27 remember "FTS5 permite BM25 en local" --title FTS5 --tag sqlite
brain --brain homelab-27 decision "Wiki markdown como verdad" --rationale "El agente la lee sin integración"
brain --brain homelab-27 search "BM25"
brain --brain homelab-27 context --budget 3000
brain --brain homelab-27 doctor
brain --brain homelab-27 session start "migrar storage"
brain --brain homelab-27 session summary --done "pruebas en verde" --pending "release"
brain --brain homelab-27 history fts5
brain --brain homelab-27 links fts5
brain --brain homelab-27 web
brain --brain homelab-27 mcp
brain export --db ~/.brain/brain.db --out ~/.brain/brains
```

## Estructura de un cerebro

Por defecto en `~/.brain/brains/<slug>/`:

```
AGENTS.md          esquema y protocolo para agentes
brain.toml         nombre, slug, tipo, estado
raw/               fuentes crudas inmutables
wiki/index.md      catálogo, una línea por página
wiki/log.md        registro append-only
wiki/pages/        páginas (memory, decision, discovery, correction, wiki, incidencia, doc)
wiki/sessions/     traspasos de sesión
wiki/attachments/  adjuntos
```

Las páginas son markdown con frontmatter YAML (`id`, `title`, `type`, `status`, `summary`, `tags`, `created`, `updated`, `related`, `sources` y campos por tipo). Las relaciones son enlaces `related` o `[[slug]]`.

## Plugin de Claude

Brain se instala como plugin (MCP, hook `SessionStart`/`Stop` y skills `brain-retomar`/`brain-cerrar`) desde el marketplace del repo:

```bash
claude plugin marketplace add homelab27/brain
claude plugin install brain@homelab27 --scope user
```

En Claude Desktop: `Customize > Plugins > Add > Add marketplace` con `homelab27/brain`. El hook de sesión inyecta `index.md`, las últimas entradas de `log.md` y la última sesión dentro de `--budget`. Detalles en [`plugins/brain/README.md`](plugins/brain/README.md).

## Plugin de DeepSeek Harness

`plugins/dsh-brain-local` es un bundle Cordis host-only para DSH 0.3.0-rc.4: inyecta el contexto de Brain en `agent/created` (si el proyecto declara `BRAIN_USE: local` en su `AGENTS.md`) y recuerda una vez al cerrar el turno si hubo trabajo sin escritura en Brain. No usa transcript. Instalación y configuración en [`plugins/dsh-brain-local/README.md`](plugins/dsh-brain-local/README.md).

Sin plugin, cualquier agente puede trabajar directamente sobre el repositorio markdown leyendo su `AGENTS.md`.

## Datos y respaldo

- `~/.brain/brains/<slug>/` — un repo git por cerebro; el historial y el remoto los gestiona git.
- `~/.brain/config.toml` — `default_brain`.
- `~/.brain/brain.db` — almacén SQLite legado 1.x; solo lectura para `brain export`, nunca lo borra la migración.
- `.brain/index.sqlite` dentro de cada cerebro — índice FTS derivado; borrable y reconstruible.

## Verificación

39 tests automatizados (`cargo test --workspace`) y CI en Linux/macOS. Guía completa en [`docs/USO.md`](docs/USO.md).

## Documentación

- [Guía de uso](docs/USO.md) — cerebros, páginas, búsqueda, contexto, sesiones, MCP, web y exportación.
- [Instalación por agente](docs/INSTALACION-AGENTES.md) — MCP, hooks e instrucciones de usuario y proyecto para Claude Code, Qoder, Codex, Qwen, OpenCode, CommandCode, dsh y GitHub Copilot.
- [ADR 0020](docs/adr/0020-markdown-first.md) — decisión markdown-first y sus consecuencias.
- [Claude Desktop](docs/claude-desktop.md) — un servidor MCP global, un cerebro por Project.
- [Agent Bridge](docs/agent-bridge.md) — retirada del instalador multi-harness y vía de integración vigente.
- [Release local](docs/release-local.md) — publicación de binarios desde tu Mac.
- [CHANGELOG](CHANGELOG.md) — historial de versiones.
- Proyecto en Manager 2.0: https://manager.destroyer.me

El LLM es intercambiable; el harness es intercambiable; el conocimiento son ficheros bajo tu control.
