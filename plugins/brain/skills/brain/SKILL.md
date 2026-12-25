---
name: brain
description: "Trigger: usar Brain, buscar o guardar conocimiento, contexto de un proyecto, decisiones, sesiones o wiki. Guía CLI-first; MCP solo si no hay shell."
license: Apache-2.0
---

## Activación

Úsala siempre que la tarea pida leer, buscar, guardar o cerrar conocimiento en Brain.

## Regla

- Vía principal: CLI `brain` (`/Users/destroyer/.local/bin/brain` o `brain` en `PATH`).
- Usa `--brain <slug>` o la variable `BRAIN_DEFAULT`; si no sabes el cerebro, `brain list`.
- Los ficheros markdown son la verdad; el índice FTS y el MCP son capas finas.
- Nunca guardes secretos, tokens ni datos personales. Archivar o borrar exige confirmación.
- Para flags concretos: `brain <comando> --help` o `docs/GUIA.md`.

## Arranque

```bash
brain --brain <slug> context --budget 3000
brain --brain <slug> session start "objetivo"   # solo si hay trabajo con continuidad
```

## Búsqueda y lectura

```bash
brain --brain <slug> search "consulta" --kind <tipo> --status <estado> --tag <tag> --limit 20 --json
brain --brain <slug> get <id> --json
brain --brain <slug> items --kind <tipo> --status <estado> --tag <tag> --json
brain --brain <slug> history <id>
brain --brain <slug> links <id>
```

Busca antes de crear; si la página existe, actualízala con `edit` en vez de duplicar.

## Escritura

```bash
brain --brain <slug> remember "texto" --title "Título" --summary "resumen" --tag x
brain --brain <slug> decision "Título" --rationale "por qué" --alternative "otra" --consequences "impacto" --tag x
brain --brain <slug> discovery "Título" --evidence "evidencia" --confidence 0.9 --tag x
brain --brain <slug> correction "Título" --context "error" --solution "arreglo" --prevents "prevención" --tag x
brain --brain <slug> edit <id> --title "…" --summary "…" --content "…" --status active --add-tag x --relate tipo:target
brain --brain <slug> edit <id> --remove-tag x --confidence 0.8
```

`update` es el auto-update del binario, no edición de páginas: para páginas usa siempre `edit`. Relaciones con `--relate tipo:target` o enlaces `[[slug]]`/`related` en el markdown.

## Sesión, salud y cierre

```bash
brain --brain <slug> session summary --done "hecho" --discovered "…" --decided "…" --pending "…" --close
brain --brain <slug> doctor
brain --brain <slug> doctor --fix
brain --brain <slug> reindex
```

## Mapa de subcomandos

| Comando | Uso mínimo |
|---|---|
| `init` | Inicializa `~/.brain` |
| `create` | Crea cerebro en repo git: `create "Nombre" --slug <slug> --kind project` |
| `list` | Lista cerebros activos (`--all`, `--json`) |
| `show` | Muestra un cerebro (`show <slug>`) |
| `rename` | Cambia nombre visible (`rename <slug> "Nuevo"`) |
| `archive` | Archiva o reactiva (`archive <slug>` / `--undo`) |
| `remember` | Guarda memoria |
| `decision` | Guarda decisión técnica |
| `discovery` | Guarda descubrimiento con evidencia |
| `correction` | Guarda corrección |
| `get` | Lee página por id (`--json`) |
| `items` | Lista páginas (`--kind`, `--status`, `--tag`) |
| `edit` | Edita página existente |
| `search` | Busca con FTS/BM25 |
| `doctor` | Revisa salud (`--fix`, `--json`) |
| `reindex` | Reconstruye índice FTS |
| `history` | Historial git de una página (`--diff <rev>`) |
| `links` | Backlinks de una página |
| `context` | Contexto acotado (`--budget`) |
| `session` | `start <objetivo>` o `summary … --close` |
| `hook` | Hook de sesión (`start`/`stop`; lo llaman los agentes, no a mano) |
| `mcp` | Servidor MCP STDIO (fallback sin shell) |
| `web` | Visor web local de solo lectura (`--addr`) |
| `export` | Exporta SQLite 1.x (`--db <DB> --out <DIR>`) |
| `import` | Importa markdown (`<PATH> [--into <DIR>] [--dry-run]`) |
| `sync` | Sincroniza con remote git (`--pull`, `--push`, `--message`) |
| `update` | Auto-actualiza el binario (`--check`, `--yes`) |

## Fallback MCP (solo sin shell)

Si el agente no tiene terminal (Claude Desktop u otro cliente MCP), usa las tools `brain_*` equivalentes: `brain_context`, `brain_search`, `brain_get`, `brain_list`, `brain_remember`, `brain_decision`, `brain_discovery`, `brain_correction`, `brain_update` (equivalente a `brain edit`), `brain_doctor`, `brain_session_start`, `brain_session_summary`. Pasa `brain: "<slug>"` si el servidor arranca con `--no-default-brain`.
