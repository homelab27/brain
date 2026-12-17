# Brain — Guía de uso

Brain es una infraestructura de conocimiento local-first. Todo vive en SQLite bajo tu control; la IA y los embeddings son opcionales.

## 1. Requisitos

- Rust estable ≥ 1.88 para el núcleo y la CLI.
- Git opcional para Commit Graph, Sync y watcher.
- macOS Apple Silicon como objetivo inicial; Linux y Windows como portabilidad.

## 2. Compilar e instalar

```bash
cargo build --release -p brain-cli
./target/release/brain --help
```

Opcional: copia `target/release/brain` a un directorio del `PATH`.

Alternativa sin compilar: descarga el CLI precompilado para Apple Silicon (`aarch64-apple-darwin`) o Intel (`x86_64-apple-darwin`) desde [Releases](https://github.com/homelab27/brain/releases).

Datos por defecto en `~/.brain/` (configurable con `--home` o `BRAIN_HOME`):

```text
brain.db  config.toml  attachments/  backups/  exports/  logs/  cache/  indexes/  templates/
```

## 3. Brains

```bash
brain init
brain create "Homelab 27" --kind infrastructure
brain list [--all] [--json]
brain show homelab-27 [--json]
```

`--brain <slug>` (global) o `BRAIN_DEFAULT` eligen el brain para el resto de comandos. También puedes fijar `default_brain` en `config.toml`.

Usa `brain rename homelab-27 "Homelab Principal"` para cambiar el nombre visible. `brain archive homelab-27` lo oculta del listado activo y conserva sus datos. Para eliminar el brain y su contenido, `brain delete <brain>` requiere la confirmación explícita `--yes`.

## 4. Configuración

`~/.brain/config.toml`:

```toml
data_dir = "/Users/tu-usuario/.brain"
default_brain = "homelab-27"
backup_retention_days = 30
telemetry = false

[llm]
mode = "disabled"        # disabled | agent | local | remote
provider = "ollama"
model = "llama3.2"
base_url = "http://127.0.0.1:11434/v1"
api_key_env = "BRAIN_LLM_API_KEY"

[embeddings]
mode = "disabled"        # disabled | local | remote
provider = "ollama"
model = "nomic-embed-text"
base_url = "http://127.0.0.1:11434/v1"
api_key_env = "BRAIN_EMBEDDINGS_API_KEY"
dimensions = 0           # 0 = inferir del proveedor
```

Las API keys nunca se guardan: solo se leen de la variable de entorno indicada.

## 5. Memoria y conocimiento

```bash
brain --brain homelab-27 remember "FTS5 permite BM25 en SQLite" --title FTS5 --tag sqlite
brain --brain homelab-27 decision "Usar SQLite" --rationale "Local y rápido" \
  --alternative "PostgreSQL" --consequences "Un único archivo"
brain --brain homelab-27 discovery "Tree-sitter funciona" --evidence "prueba" --confidence 0.8
brain --brain homelab-27 correction "No borrar producción" --context "incidente" \
  --solution "soft delete" --prevents "pérdida de datos"
```

Búsqueda:

```bash
brain --brain homelab-27 search "BM25"
brain --brain homelab-27 search "SQLite" --kind memory --status active --tag sqlite
brain --brain homelab-27 search "SQLite" --mode vector   # requiere embeddings
brain --brain homelab-27 search "SQLite" --mode hybrid   # BM25 + vector + grafo
brain --brain homelab-27 search '"cambio de configuración" -403'
```

La consulta lexical admite frases entre comillas y exclusiones con `-`, tanto en términos como en frases (`-"falso positivo"`). Los términos positivos se combinan con `OR` y las exclusiones con `NOT`.

Items, revisiones, etiquetas, fuentes y relaciones:

```bash
brain --brain homelab-27 item list [--kind wiki] [--status verified] [--all] [--json]
brain --brain homelab-27 item show <id-o-slug> [--json]
brain --brain homelab-27 item edit <item> --content-file nota.md --status verified
brain --brain homelab-27 item revisions <item>
brain --brain homelab-27 item archive <item>
brain --brain homelab-27 tag add <item> rust
brain --brain homelab-27 source add <item> --kind file --path src/lib.rs --start-line 1
brain --brain homelab-27 relate <item-a> <item-b> --relation documents
brain --brain homelab-27 relations <item>
```

Los agentes deben relacionar tras guardar con el tipo semántico adecuado (`related_to`, `supersedes`, `contradicts`, `derived_from`, `governed_by`, `documented_by`, `solves`, `documents`, `supports`).

Auto-relación al guardar (opt-in, por defecto desactivada). Requiere índice de embeddings (`brain embeddings build`):

```toml
[auto_relate]
enabled = true
direct_threshold = 0.85
propose_threshold = 0.75
max_links = 3
```

Con `enabled = true`, al guardar con `remember`, `decision`, `discovery` o `correction` (CLI, API o MCP) Brain crea una relación `related_to` con origen `curator` si la similitud semántica alcanza `direct_threshold` o comparte etiqueta (hasta `max_links`), y una propuesta de Curator si queda entre `propose_threshold` y `direct_threshold`. Sin embeddings configurados, sin perfil o con el proveedor caído el guardado sigue funcionando y la relación se crea por etiquetas compartidas (`conf=0.60`).

Para relacionar items ya guardados:

```bash
brain --brain homelab-27 auto-relate backfill
```

Usa los embeddings indexados si están disponibles y actualizados; si no hay perfil o faltan embeddings, sigue creando relaciones por etiquetas compartidas. No llama al proveedor de embeddings y es idempotente. Las propuestas generadas se revisan con `curator list --status proposed` y `curator apply <id>`.

Sesiones:

```bash
brain --brain homelab-27 session start --goal "Revisar migración"
brain --brain homelab-27 session event <id> --kind note --data '{"text":"hecho"}'
brain --brain homelab-27 session close <id> --done "revisado" --pending "probar"
brain --brain homelab-27 session list
```

## 6. Wiki, Knowledge Cards y revisión

```bash
brain --brain homelab-27 wiki create "Arquitectura" --content "Vista general"
brain --brain homelab-27 wiki list
brain --brain homelab-27 wiki show arquitectura
brain --brain homelab-27 card create "Protección de producción" \
  --card-type constraint --priority critical --content "No borrar datos"
brain --brain homelab-27 card review proteccion-de-produccion --by qoder
brain --brain homelab-27 card approve proteccion-de-produccion --by destroyer
brain --brain homelab-27 card reject <item> --notes "falta evidencia"
brain --brain homelab-27 review list --status pending
brain --brain homelab-27 graph sync
brain --brain homelab-27 graph neighbors arquitectura --depth 2
```

## 7. Código: scanner, grafo e impacto

```bash
brain --brain homelab-27 repo add /ruta/al/repo --name mi-repo
brain --brain homelab-27 scan /ruta/al/repo
brain --brain homelab-27 symbols scan --limit 10
brain --brain homelab-27 files
brain --brain homelab-27 graph code-build
brain --brain homelab-27 graph code-stats
brain --brain homelab-27 graph impact hello --depth 3
brain --brain homelab-27 graph dependencies src/lib.rs
brain --brain homelab-27 commits sync
brain --brain homelab-27 commits list
```

## 8. Git Sync, watcher y daemon

```bash
brain --brain homelab-27 sync /ruta/al/repo
brain --brain homelab-27 watch /ruta/al/repo --interval-sec 3
brain --brain homelab-27 daemon --interval-sec 300
brain --brain homelab-27 jobs list [--status succeeded]
```

`sync` lee Git en solo lectura, reindexa cambios y elimina archivos ausentes. El watcher usa polling; `--once` ejecuta una pasada.

## 9. Context Packs

```bash
brain --brain homelab-27 context build "migración de producción" --budget 6k
brain --brain homelab-27 context build "revisar API" --budget 15k --no-code
brain --brain homelab-27 context list
brain --brain homelab-27 context show <id>
```

Presupuestos: `1k`, `3k`, `6k`, `15k`, `30k` o un número. Las restricciones críticas nunca se truncan en silencio; si no caben, el pack se marca `over_budget`.

## 10. Doctor, Curator y auditoría

```bash
brain --brain homelab-27 doctor run
brain --brain homelab-27 doctor latest --json
brain --brain homelab-27 curator run
brain --brain homelab-27 curator list --status proposed
brain --brain homelab-27 curator apply <propuesta>
brain --brain homelab-27 curator reject <propuesta> --notes "no aplica"
brain --brain homelab-27 curator revert <propuesta>
brain --brain homelab-27 audit list
```

## 11. Generación con LLM

Modos: `disabled`, `agent`, `local`, `remote`.

```bash
brain llm status
brain --brain homelab-27 generate wiki "documentar la API"
brain --brain homelab-27 generate card "reglas de despliegue"
brain --brain homelab-27 generate submit <job> --file items.json
brain --brain homelab-27 generate status <job>
brain --brain homelab-27 generate list
brain --brain homelab-27 generate cancel <job>
```

Formato de `items.json`:

```json
[
  {
    "kind": "wiki",
    "title": "API",
    "summary": "Resumen",
    "content": "Contenido Markdown",
    "tags": ["api"],
    "priority": "normal"
  }
]
```

En modo `agent`, Brain crea el job, devuelve el Context Pack y espera los items vía CLI o MCP. Los items se guardan como `pending_review`.

## 12. Embeddings y búsqueda híbrida

```bash
brain --brain homelab-27 embeddings build --batch 32
brain --brain homelab-27 embeddings status
brain --brain homelab-27 search "SQLite" --mode vector
brain --brain homelab-27 search "SQLite" --mode hybrid
```

Sin vectores, `hybrid` degrada a BM25+grafo y lo indica. Cambiar de modelo exige reconstruir el índice.

`embeddings build` crea además un índice ANN embebido con sqlite-vec. `embeddings status` muestra si está disponible y cuántas entradas contiene. Si la extensión no carga o el índice está incompleto, la búsqueda vectorial usa el escaneo completo sin fallar.

El MCP acepta el mismo `mode` en `brain_search` (`lexical`, `vector` o `hybrid`). `vector` requiere índice y clave disponibles en el entorno de `brain mcp`; `hybrid` degrada con un aviso si no puede embeber la consulta. Los filtros `kind`, `status` y `tags` se aplican en los tres modos.

## 13. MCP y Agent Bridge

```bash
brain agents list
brain agents detect .
brain agents install claude-code . --brain homelab-27 --instructions --hooks --skills --scope workspace --dry-run
```

Revisa el resultado y quita `--dry-run` para aplicar la instalación. Usa `brain agents uninstall claude-code .` para retirar la integración de ese proyecto.

MCP sobre HTTP, apagado por defecto:

```bash
export BRAIN_MCP_TOKEN="$(openssl rand -hex 32)"
brain --brain homelab-27 mcp --http --bind 127.0.0.1:7420
```

El token es obligatorio y se lee de `BRAIN_MCP_TOKEN` o de la variable indicada con `--token-env`. Escucha en loopback por defecto; si se enlaza fuera de loopback hay que poner un proxy con TLS delante. Valida `Host` y `Origin` para frenar DNS rebinding. STDIO sigue siendo el modo por defecto.

Harnesses: `claude-code` (alias `claude`), `cursor`, `qwen-code` (alias `qwen`), `qoder` (alias `coder`), `codex`, `opencode`, `copilot` (alias `github-copilot`), `pi`, `dsh` (alias `deepseek`), `gemini-cli` (alias `gemini`) y `generic`. Codex y DeepSeek Harness se configuran a nivel global (`CODEX_HOME`/`~/.codex` y `DSH_HOME`/`~/.dsh`; perfil `desktop` o `DSH_PROFILE`); el resto es por proyecto. La instalación hace backup, escribe solo su clave y es reversible. `--instructions` añade un bloque delimitado a `AGENTS.md`; `--hooks` instala hooks de inicio/cierre y `--skills` copia `brain-retomar`/`brain-cerrar`. `--scope workspace|global` elige dónde (pregunta en terminal si se omite); relanzar `install` sobre una instalación existente añade lo que falte sin tocar el MCP. Los hooks son de solo lectura: el inicio inyecta un Context Pack sin registrarlo y el cierre nunca escribe. `copilot` usa `.github/hooks/brain.json` y `.github/skills`; `pi` genera una extensión en `.pi/extensions` y `opencode` un plugin en `.opencode/plugins`; `dsh` no tiene hooks estables. Estado y limitaciones por versión en [Agent Bridge](agent-bridge.md).

Servidor MCP manual:

```json
{"mcpServers":{"brain":{"command":"/ruta/a/brain","args":["--brain","homelab-27","mcp"]}}}
```

Herramientas principales: `brain_list`, `brain_search`, `brain_get`, `brain_remember`, `brain_decision`, `brain_discovery`, `brain_correction`, `brain_update`, `brain_relate`, `brain_relations`, `brain_relation_update`, `brain_relation_delete`, `brain_context`, `brain_impact`, `brain_scan`, `brain_symbol_search`, `brain_session_start`, `brain_session_list`, `brain_session_get`, `brain_session_summary`, `brain_session_close`, `generation_prepare/submit/status/cancel`, `doctor_run`, `doctor_report`, `curator_run`, `curator_proposals`.

## 14. TUI

```bash
brain tui
brain tui --theme light
brain tui --read-only
```

La TUI abre directamente en el buscador: escribe una consulta y pulsa `Enter`. La cabecera del buscador muestra la versión, el schema, el brain activo y los filtros. Al salir de una búsqueda, `Esc` vuelve al prompt y, si está vacío, cierra la aplicación.

La paleta sigue `DESIGN.md` y alterna claro/oscuro con `t`; `--theme auto|light|dark` fija el modo y `BRAIN_TUI_THEME` sirve de preferencia para `auto`. Con `NO_COLOR` o `TERM=dumb` la interfaz degrada a monocromo.

Vistas: `2` buscador, `1` conocimiento, `3` sesiones, `4` salud. En conocimiento hay lista y detalle con pestañas `Contenido`, `Relaciones`, `Revisiones` y `Metadatos`. En la búsqueda, `Enter` abre el detalle en un popup sobre la tabla de resultados.

Teclas principales:

- `j/k` o `↑↓` mover; `g/G` inicio/fin; `Ctrl+d/u` media página.
- `Enter` abrir detalle; `Esc` volver al prompt o a la lista; `Tab` cambia el foco.
- En el detalle, `j/k` hace scroll; `h/l` desplaza en horizontal; `[`/`]` cambia de pestaña.
- Buscador: escribe y pulsa `Enter`; `n` inicia una búsqueda nueva; `F` filtra por tipo; `s` filtra por estado; `A` muestra archivados.
- `c` captura, `e` edita, `T` etiqueta y `a` archiva con confirmación. `Ctrl+T` cambia el tipo de captura. Las escrituras envían `expected_revision` y un conflicto se muestra como error.
- `D` ejecuta doctor; `R` recarga; `t` cambia el tema; `Ctrl+K` o `:` abre la paleta de comandos; `?` muestra la ayuda; `q` sale.

El contenido Markdown se renderiza con headings, listas, citas, tablas, enlaces y bloques de código con resaltado de sintaxis. El borrado de items o brains no está disponible en la TUI; usa el CLI.

## 15. Web y API local

### Buscador web

```bash
brain web
brain --brain homelab-27 web --addr 127.0.0.1:8790
```

Abre la URL que imprime el comando. Por defecto es [http://127.0.0.1:8788](http://127.0.0.1:8788). Selecciona un brain activo para ver su catálogo agrupado por tipo. Los registros archivados aparecen marcados. Puedes filtrar por tipo y abrir cualquier registro para leerlo. Para buscar por texto, escribe una consulta y pulsa **Buscar**. **Volver al catálogo** recupera el listado completo.

El tema sigue al sistema y se puede alternar desde la cabecera. El pie de página muestra el año actual y la versión del binario.

En la cabecera, **Ayuda** abre la guía, el inicio rápido y la referencia de comandos del binario en `/ayuda`.

La web solo escucha en loopback y consulta SQLite en modo de solo lectura. Usa la dirección impresa para acceder desde el equipo local. El navegador no necesita un token. Las fuentes (Bricolage Grotesque, Geist y Geist Mono) se sirven localmente.

### API de integraciones

```bash
brain serve --addr 127.0.0.1:8787
```

El token se lee de `--token`, `BRAIN_API_TOKEN` o `~/.brain/api.token` (0600; se genera si falta). Solo escucha en loopback.

| Método y ruta | Resultado |
|---|---|
| `GET /api/v1/health` | Estado y versión del servidor. Este endpoint es público. |
| `GET /api/v1/brains` | Lista de brains disponibles para el cliente autenticado. |
| `GET /api/v1/brains/{brain}/items` | Registros de un brain. Puedes enviar `kind`, `status`, `limit` e `include_archived`. |
| `GET /api/v1/brains/{brain}/items/{item}` | Detalle de un registro por ID o slug. |
| `GET /api/v1/brains/{brain}/search?q=SQLite` | Búsqueda textual. Admite filtros `kind`, `status`, `tags` y `limit`. |
| `POST /api/v1/brains/{brain}/context` | Construye un Context Pack para una tarea descrita en JSON. |

Escritura autenticada bajo `/api/v1/brains/{brain}`: `POST/PATCH /items` (con `expected_revision`), `POST /items/{key}/archive`, `POST/DELETE /items/{key}/tags`, `GET/POST/DELETE /relations`, `POST /sessions`, `POST /sessions/{id}/events`, `POST /sessions/{id}/summary` y `/close`. Los errores usan 400 validación, 401 sin token, 404 inexistente y 409 conflicto de revisión.

```bash
TOKEN=$(cat ~/.brain/api.token)
curl -s http://127.0.0.1:8787/api/v1/health
curl -s -H "Authorization: Bearer $TOKEN" http://127.0.0.1:8787/api/v1/brains
curl -s -H "Authorization: Bearer $TOKEN" "http://127.0.0.1:8787/api/v1/brains/homelab-27/search?q=SQLite"
curl -s -H "Authorization: Bearer $TOKEN" -H "Content-Type: application/json" \
  -d '{"task":"migración","budget_tokens":6000,"include_code":true}' \
  http://127.0.0.1:8787/api/v1/brains/homelab-27/context
```

## 16. Importar, exportar y backups

```bash
brain --brain homelab-27 export ./export
brain --brain homelab-27 export ./brain.zip --zip
brain import ./export --brain homelab-27
brain backup
```

Para restaurar, revisa qué base vas a reemplazar. `brain restore <backup>` requiere `--yes`, verifica la integridad y crea una copia previa `pre-restore-*.db`.

Migraciones:

```bash
brain migrate status
brain migrate status --json
```

`brain migrate down --to <versión>` requiere `--yes`, crea antes un backup verificado y revierte en una transacción. El siguiente arranque reaplica las migraciones pendientes; la reversión sirve para mantenimiento e inspección.

## 17. Verificación

```bash
cargo fmt --all --check
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace
```

CI ejecuta lo mismo en Linux y macOS.

## 18. Limitaciones conocidas

- La TUI tiene pruebas de lógica, parser markdown y render con `TestBackend`, pero no una sesión interactiva automatizada.
- Los proveedores LLM/embeddings se probaron con servidores compatibles simulados, no con cuentas reales.
- Las rutas de configuración de Qoder/Qwen/Codex pueden variar por versión; verifica con `brain agents detect`.
- No hay benchmarks de carga, fuzzing ni auditoría de seguridad formal.
- Windows no está cubierto por CI todavía.
