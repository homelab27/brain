# Uso de Brain

## 1. Concepto

Brain es una wiki markdown local-first. Cada cerebro es un repositorio git con `AGENTS.md`, `raw/` y `wiki/` (`index.md`, `log.md`, `pages/`, `sessions/`, `attachments/`). Los ficheros markdown son la fuente de verdad; el CLI, el MCP, el hook, el buscador web y `.brain/index.sqlite` son capas derivadas y opcionales.

## 2. Crear y gestionar cerebros

```bash
brain init
brain create "Homelab 27" --slug homelab-27 --kind infrastructure --description "Infra del homelab"
brain list
brain show homelab-27
brain rename homelab-27 "Homelab 27 (casa)"
brain archive homelab-27
brain archive homelab-27 --undo
```

`--path <dir>` crea el repo en otro sitio y enlaza el slug en `~/.brain/brains/`. `--no-git` omite `git init`.

## 3. Guardar conocimiento

```bash
brain --brain homelab-27 remember "FTS5 permite BM25 en local" --title FTS5 --tag sqlite
brain --brain homelab-27 decision "Usar markdown como verdad" --rationale "..." \
  --alternative "SQLite canónico" --consequences "historial con git"
brain --brain homelab-27 discovery "El hook desbordaba presupuesto" --evidence "26 ítems omitidos" --confidence 0.9
brain --brain homelab-27 correction "Backup sin WAL falla" --context "..." --solution "..." --prevents "..."
```

Cada escritura actualiza la página, `wiki/index.md` y `wiki/log.md`. Si el cerebro es un repo git (tiene `.git`), también hace commit automático con identidad `Brain <brain@local>`; sin git no falla. También puedes crear o editar páginas markdown a mano siguiendo `AGENTS.md`; después ejecuta `brain doctor`.

| Tipo | Uso |
|---|---|
| `memory` | Hecho o aprendizaje puntual |
| `decision` | Decisión técnica con alternativas y consecuencias |
| `discovery` | Hallazgo con evidencia y confianza |
| `correction` | Error resuelto y cómo prevenirlo |
| `wiki` | Página de conocimiento general |
| `incidencia` | Incidencia operativa |
| `doc` | Documentación |
| `session` | Traspaso de sesión |

```bash
brain --brain homelab-27 items --kind decision --json
brain --brain homelab-27 get fts5
brain --brain homelab-27 update fts5 --add-tag busqueda --status active --relate supersedes:otra
brain --brain homelab-27 history fts5
brain --brain homelab-27 history fts5 --diff <rev> --limit 10
brain --brain homelab-27 links fts5 --json
```

`history <id>` lista los commits git que tocaron la página (hash corto, fecha, mensaje), con `--limit` (20 por defecto), `--diff <rev>` para ver un diff concreto y `--json`. En cerebros sin git devuelve lista vacía. `links <id>` lista las páginas que enlazan a `<id>` por `[[wiki-links]]` o `related` del frontmatter, sin duplicados ni auto-referencia.

## 4. Buscar y contexto acotado

```bash
brain --brain homelab-27 search "BM25" --kind memory --tag sqlite --limit 10
brain --brain homelab-27 search "hook" --json
brain --brain homelab-27 context --budget 3000
brain --brain homelab-27 context "migrar storage" --budget 2000
```

La búsqueda usa FTS5/BM25 sobre un índice derivado en `.brain/index.sqlite`. Si el índice falta o está obsoleto se reconstruye desde los markdown; puedes borrarlo sin perder nada.

El contexto se acota por presupuesto aproximado (4 caracteres por token): incluye `index.md`, las últimas entradas de `log.md` y la última sesión.

## 5. Doctor y esquema para agentes

```bash
brain --brain homelab-27 doctor
brain --brain homelab-27 doctor --json
```

`doctor` comprueba estructura del cerebro (ficheros y directorios esperados), frontmatter inválido, `id` distinto del nombre de fichero, fechas `created`/`updated` ISO-8601 y orden, `confidence` en `0..1`, páginas huérfanas sin entrada en `index.md`, entradas de índice rotas o duplicadas, secciones de índice de tipo desconocido, enlaces `[[slug]]` y `related` a páginas inexistentes, enlaces markdown relativos rotos, embeds `![[...]]` y adjuntos inexistentes o huérfanos, y formato de `log.md`. Además revisa el almacén: symlinks rotos en `~/.brain/brains/`, `brain.toml` inválidos, slug que no coincide con el directorio y `default_brain` inexistente o archivado. Devuelve código 1 si hay hallazgos.

Cada cerebro incluye un `AGENTS.md` con la estructura, el formato de página, las operaciones (ingest, query, doctor, sesión) y las reglas para agentes. Las contradicciones y conceptos que falten los revisa el agente.

## 6. Sesiones y hooks

```bash
brain --brain homelab-27 session start "migrar storage"
brain --brain homelab-27 session summary --done "pruebas en verde" --pending "release" --close
brain --brain homelab-27 hook start --budget 3000
brain --brain homelab-27 hook stop < hook-input.json
```

El hook `start` imprime JSON con `hookSpecificOutput.additionalContext` (formato Claude) o `additionalContext` (`--format copilot`). El hook `stop` (alias `end`) lee por stdin el JSON del harness con `transcript_path`/`transcriptPath` y `stop_hook_active` (Claude Code, Qoder, Codex, Qwen, CommandCode y GitHub Copilot). Reconoce transcripts Claude (`type: assistant`), Codex (`response_item` con `message`/`function_call`/`custom_tool_call`) y Copilot (`events.jsonl` con `assistant.message`/`tool.execution_start`). Si la sesión tuvo al menos 3 mensajes de asistente o editó ficheros, no escribió en Brain (MCP, CLI o markdown) y no es un reintento (`stop_hook_active`), devuelve `decision: block` una sola vez con la instrucción de guardar o responder «nada que guardar». En el resto de casos devuelve `{}`. OpenCode solo dispone de hook de contexto (`ctx.session.hook("context")`); en harnesses sin hooks, el protocolo de `AGENTS.md` y MCP sigue siendo presión por prompt.

Para GitHub Copilot CLI, el hook de usuario vive en `~/.copilot/hooks/brain.json` (o `$COPILOT_HOME/hooks/brain.json`); para Copilot en la nube, en `.github/hooks/brain.json` de la rama por defecto:

```json
{
  "version": 1,
  "hooks": {
    "SessionStart": [
      {
        "type": "command",
        "bash": "'/Users/destroyer/.local/bin/brain' --brain 'brain' hook start --format copilot",
        "timeoutSec": 20
      }
    ],
    "Stop": [
      {
        "type": "command",
        "bash": "'/Users/destroyer/.local/bin/brain' --brain 'brain' hook stop --format copilot",
        "timeoutSec": 10
      }
    ]
  }
}
```

## 7. MCP sobre STDIO

```json
{"mcpServers":{"brain":{"command":"/ruta/a/brain","args":["--brain","homelab-27","mcp"]}}}
```

Tools: `brain_context`, `brain_search`, `brain_get`, `brain_list`, `brain_remember`, `brain_decision`, `brain_discovery`, `brain_correction`, `brain_update`, `brain_doctor`, `brain_session_start` y `brain_session_summary`. Todas aceptan `brain` opcional. Con `brain mcp --no-default-brain` se ignora `--brain`/`default_brain` y `brain` es obligatorio en cada llamada; es el modo para Claude Desktop con un único servidor global y un cerebro por Project. Ver [`claude-desktop.md`](claude-desktop.md).

## 8. Web de solo lectura

```bash
brain web
brain --brain homelab-27 web --addr 127.0.0.1:8788
```

Abre `http://127.0.0.1:8788`: catálogo, búsqueda y detalle sin token. Solo escucha en loopback y rechaza orígenes externos. `/ayuda` sirve la guía y la referencia del CLI.

La interfaz usa el sistema de diseño de gitmanual: `global.css` como base y capas `app.css`/`help.css`, con fuentes Archivo e IBM Plex Mono servidas localmente desde `/fonts/` (licencias OFL en `/fonts/licenses`). La portada incluye búsqueda global en cabecera, catálogo por tipo en tarjetas o tabla y detalle en diálogo; el tema claro/oscuro se conserva.

## 9. Exportar SQLite legado (1.x)

```bash
brain export --db ~/.brain/brain.db --out ~/.brain/brains
brain --brain homelab-27 export --db ~/.brain/brain.db --out ~/.brain/brains --no-git
```

Exporta cerebros, ítems (tipos antiguos `card`, `specification` y `rule` pasan a `wiki` conservando `legacy_type`), etiquetas, relaciones, detalles por tipo, fuentes, sesiones y adjuntos. Omite ítems borrados y no exporta embeddings, grafo de código, jobs, doctor/curator ni context packs. `brain.db` no se modifica ni se borra. Por defecto inicializa git y hace commit inicial.

## 10. Verificación y release

```bash
cargo fmt --all --check
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace
scripts/release-local.sh
```

El plugin `plugins/brain` publica MCP, hooks y skills; su versión debe coincidir con `Cargo.toml`.
