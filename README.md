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

Versión 3.0.0 (2026-12-23): `brain edit <id>` edita páginas y `brain update` queda solo para auto-actualizar el binario. Ruptura: `brain update <id>` ya no edita páginas; usa `brain edit <id>`. Versión 2.10.0 (2026-12-23): `brain update` auto-actualiza el binario desde las releases de GitHub (`--check` consulta sin instalar, exit 10 si hay novedad; `--yes` descarga el asset del target, verifica SHA256SUMS.txt, conserva backup e instala atómicamente; sin TTY exige `--yes`). `brain reindex` reconstruye de forma forzada el índice FTS desde el markdown (reutiliza `rebuild_index` de `doctor --fix`) e imprime las páginas indexadas. `brain doctor --fix` repara de forma segura e idempotente lo que `doctor` detecta (reconstruye el índice FTS, añade entradas de huérfanas a `index.md` y elimina duplicados), registra cada reparación en `wiki/log.md` y sale con 1 si quedan hallazgos (enlaces rotos, adjuntos, frontmatter). `brain import` importa Markdown externo (Obsidian, Notion u otro cerebro) con frontmatter tolerante, `--dry-run`, `--kind`, `--into` y colisiones de id renombradas sin sobrescribir; `brain sync` commitea y sincroniza con un remote git propio (`--remote`, `--push`, `--pull`, `--message`), con `merge --abort` si hay conflicto. Incluye el arnés de pruebas `scripts/test-cli.sh` que recorre todos los comandos CLI sobre un cerebro temporal y se ejecuta antes de compilar en CI, Release y `release-local.sh`; documentación unificada en [`docs/GUIA.md`](docs/GUIA.md), centrada solo en Brain local. Incluye el plugin nativo de DeepSeek Harness (`plugins/dsh-brain-local`, 2.7.0), con contexto automático al iniciar sesión y recordatorio de cierre; de 2.4.0, `brain history` (historial y diff git de una página), `brain links` (backlinks) y auto-commit al escribir páginas en cerebros con git. Incluye el grafo de relaciones en Brain Web (2.3.0) y el sistema de diseño de gitmanual sobre el pivote markdown-first de 2.0.0 (`raw/`, wiki markdown, `AGENTS.md`, `index.md`, `log.md`, git). El almacén SQLite 1.x se exporta con `brain export`; el historial completo está en el [CHANGELOG](CHANGELOG.md). Para agentes con shell, la vía recomendada es la skill `brain` + CLI (`brain edit`, `search`, `context`, `session`…); `brain skills install --scope user|project` instala las skills embebidas y MCP queda como fallback para clientes sin shell.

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
brain --brain homelab-27 import ./notas-md
brain --brain homelab-27 sync --remote git@github.com:usuario/cerebro.git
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

39 tests Rust (`cargo test --workspace`) y 13 del plugin DSH (`node --test` en `plugins/dsh-brain-local`), con CI en Linux/macOS. Guía completa en [`docs/GUIA.md`](docs/GUIA.md).

## Documentación

- [Guía completa](docs/GUIA.md) — **documento canónico**: modelo de datos, cada comando del CLI, búsqueda, doctor, sesiones, MCP, web, hooks, plugins, instalación por agente, migración 1.x→2.x, operación, desarrollo, releases y solución de problemas.
- [CHANGELOG](CHANGELOG.md) — historial de versiones.

El LLM es intercambiable; el harness es intercambiable; el conocimiento son ficheros bajo tu control.
