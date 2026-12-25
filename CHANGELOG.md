# Changelog

Historial de versiones. Las release publicadas corresponden a las etiquetas `v*` del repositorio; el registro completo de fases previas a la 1.1.0 vive en el historial de Git.

## 3.2.0

- `brain skills install` (issue #86): añade agentes `qoder` (`~/.qoder/skills`, `.qoder/skills`) y `copilot` (`~/.copilot/skills`, `.github/skills`); `--agent all` incluye los siete.
- Tests Rust y bloque `Skills` de `scripts/test-cli.sh`; GUIA 4.25 y README del plugin actualizados.
- Versión 3.2.0 en `Cargo.toml`, `Cargo.lock` y plugin de Claude.

## 3.1.0

- `brain skills list|install`: instala las skills `brain`, `brain-retomar` y `brain-cerrar` embebidas en el binario. `--scope user|project` (pregunta en TTY si falta), `--agent claude|codex|qwen|dsh|opencode|all` (por defecto detecta agentes), idempotente.
- Skill `brain`: rutas genéricas (`brain` en `PATH` o `~/.local/bin/brain`), sin rutas personales.
- Skill canónica `brain` CLI-first (mapa de todos los subcomandos top-level y reglas) y skills `brain-retomar`/`brain-cerrar` reescritas con CLI como vía principal y MCP como fallback.
- Migración de agentes con shell a skill + CLI; MCP queda congelado como fallback para clientes sin shell (Claude Desktop).
- Documentación (`docs/GUIA.md`, `plugins/brain/README.md`, `README.md`) actualizada con la decisión.
- Nueva política de versionado (AGENTS.md): la versión se sube solo al cortar release; `MAJOR` se reserva a rupturas de contrato persistente (páginas/frontmatter, datos, API/web/MCP, hooks) y las rupturas de CLI van en `MINOR` con `BREAKING CHANGE`.

## 3.0.0

- `brain edit <id>` (issue #77): edita páginas con todos los flags que antes usaba `brain update <id>`.
- **BREAKING CHANGE:** `brain update` queda solo para auto-actualizar el binario desde GitHub Releases. `brain update <id>` ya no edita páginas; usa `brain edit <id>`.
- El hook de sesión y el plugin DSH reconocen `brain edit` como escritura en Brain.
- Tests en `scripts/test-cli.sh` para `edit`; versión 3.0.0 en `Cargo.toml`, `Cargo.lock` y plugin de Claude; README y `docs/GUIA.md` actualizados.

## 2.10.0

- `brain update` (issue #75): auto-update integrado del binario desde las releases de GitHub de `homelab27/brain`. Sin `<item>`, el subcomando consulta la última release, compara semver con la versión instalada y, con novedad, detecta el target, descarga el asset `brain-<tag>-<target>.tar.gz|.zip`, verifica su SHA256 contra `SHA256SUMS.txt`, conserva backup del binario anterior (`brain.bak`) e instala de forma atómica (temporal en el mismo directorio + `rename`). Flags: `--check` (solo consulta; exit 10 si hay actualización, 0 si estás al día), `--yes` (instala sin confirmación; sin TTY y sin `--yes` aborta), `--to <ruta>`, `--repo <owner/name>`, `--timeout <segs>`. Checksum inválido o fallo de red no sustituyen el binario ni dejan residuos. Con `<item>` sigue editando páginas como siempre.
- Nuevas dependencias: `ureq`, `sha2`, `flate2`, `tar`, `zip`.
- Tests de integración con servidor HTTP local (sin red real): `--check` con novedad y al día, instalación con backup, checksum inválido y no-TTY sin `--yes`.
- Versión 2.10.0 en `Cargo.toml` y `Cargo.lock`; README y `docs/GUIA.md` (2.2 y 4.23) actualizados.

## 2.9.0

- `brain reindex` (issue #73): reconstruye de forma forzada `.brain/index.sqlite` desde el markdown reutilizando `BrainRepo::rebuild_index` e imprime el número de páginas indexadas. Útil tras editar páginas a mano o si el índice está corrupto sin que `doctor --fix` lo detecte; no es daemon ni watcher.
- Test CLI de edición manual + `reindex` + `search`; `scripts/test-cli.sh` cubre `reindex`.
- F6 (plantillas) descartada en el plan de backlog 2.x.
- Versión 2.9.0 en `Cargo.toml`, `Cargo.lock`, plugin de Claude y plugin DSH; README y `docs/GUIA.md` actualizados.

## 2.8.0

- `brain doctor --fix` (issue #71): ejecuta reparaciones seguras e idempotentes (reconstruye `.brain/index.sqlite` si está desactualizado, añade entradas de páginas huérfanas a `wiki/index.md` y elimina entradas de índice duplicadas conservando la primera), registra cada reparación en `wiki/log.md` con tipo `doctor`, re-ejecuta las comprobaciones y sale con código 1 si quedan hallazgos. No borra páginas ni arregla enlaces rotos, relaciones rotas, adjuntos o frontmatter inválido: solo los reporta. Con `--json` devuelve `{"actions": [...], "findings": [...]}`.
- `BrainRepo::rebuild_index` público para forzar la reconstrucción del índice FTS.
- `scripts/test-cli.sh` cubre `doctor --fix`; tests de huérfanas, índice duplicado, idempotencia y `rebuild_index`.
- Versión 2.8.0 en `Cargo.toml`, `Cargo.lock`, plugin de Claude y plugin DSH; README y `docs/GUIA.md` actualizados.

## 2.7.0

- `brain import <PATH>` (issue #68): importa recursivamente ficheros `.md` externos como páginas con parser de frontmatter tolerante (`title`, `tags`, `status`, `type`/`kind`, `summary`, `id`; ignora claves desconocidas; sin frontmatter usa el nombre del fichero y tipo `memory`). Opciones `--kind`, `--into <dir>` (cerebro existente o nuevo) y `--dry-run`; colisiones de id se renombran con `-2`, `-3`, … y se reportan sin sobrescribir.
- `brain sync` (issue #69): commitea los cambios Markdown con identidad `Brain <brain@local>` y sincroniza con un remote git propio (`--remote <url>`, `--push`, `--pull`, `--message`). Sin flags hace commit y push; conflicto de pull → `git merge --abort`, árbol limpio y reporte de `git status`; cerebros sin git o sin remote dan error claro; `.brain/index.sqlite` queda fuera del repo.
- `scripts/test-cli.sh` cubre `import` (dry-run, import con y sin frontmatter, colisiones) y `sync` (remote bare local, commit con mensaje, exclusión de `.brain/`, error sin git).
- Versión 2.7.0 en `Cargo.toml`, `Cargo.lock`, plugin de Claude y plugin DSH; README y `docs/GUIA.md` actualizados.

## 2.6.0

- Arnés de pruebas CLI `scripts/test-cli.sh`: compila el binario, usa un `--home` temporal (nunca `~/.brain`) y recorre todos los subcomandos (`init`, `create`, `list`, `show`, `rename`, `archive`, `archive --undo`, `remember`, `decision`, `discovery`, `correction`, `update`, `get`, `items`, `search`, `doctor`, `history`, `links`, `context`, `session start|summary`, `hook start|stop`, `mcp`, `web` y `export`), validando salidas y errores esperados. Cubre MCP por STDIO, servidor web con puerto efímero y exportación desde una SQLite legada mínima.
- `scripts/release-local.sh`, CI y el workflow Release ejecutan el smoke test como paso obligatorio antes de compilar o publicar; un fallo detiene el proceso.
- `brain web` no abre el navegador cuando la salida no es un terminal (útil en CI y pruebas).
- Versión 2.6.0 en `Cargo.toml`, `Cargo.lock`, plugin de Claude y plugin DSH.

## 2.5.2

- Documentación centrada únicamente en Brain local: eliminadas las referencias a otros productos y a documentos históricos retirados en `docs/GUIA.md`, README, PRODUCT, CHANGELOG, AGENTS y plugin DSH.
- Eliminados los documentos históricos de arquitectura y de diseño previos a 2.0, sus enlaces y referencias, y el script `scripts/sync-wiki.sh` que los sincronizaba con la wiki.
- Plantillas de `AGENTS.md` de usuario y proyecto y documentación/tests de `dsh-brain-local` solo contemplan `BRAIN_USE: local`.
- README sin el enlace a Manager 2.0; AGENTS.md mantiene la regla de trazabilidad con una tarea en Manager 2.0 sin URL.

## 2.5.1

- Documentación unificada en `docs/GUIA.md`: única guía canónica con todos los comandos del CLI, modelo de datos, búsqueda, doctor, sesiones, MCP, web, hooks, plugins, instalación por agente (Claude, Qoder, Codex, Qwen, OpenCode, CommandCode, DSH y GitHub Copilot), instrucciones `AGENTS.md`, migración 1.x→2.x, operación, desarrollo, releases y solución de problemas.
- Eliminadas las guías dispersas `docs/USO.md`, `docs/INSTALACION-AGENTES.md`, `docs/claude-desktop.md`, `docs/agent-bridge.md` y `docs/release-local.md`; su contenido queda en `docs/GUIA.md` y en el historial de git.
- La página `/ayuda` de `brain web` incluye `docs/GUIA.md`.
- README y PRODUCT.md apuntan a la guía única.

## 2.5.0

- Plugin nativo de Brain para DeepSeek Harness (`plugins/dsh-brain-local`): bundle Cordis host-only para DSH 0.3.0-rc.4.
  - `agent/created` inyecta `brain --brain <slug> context --budget <n>` si el `AGENTS.md` del proyecto declara `BRAIN_USE: local`; no inyecta en subagentes.
  - `agent/turn-stopping` recuerda una sola vez guardar en Brain si hubo trabajo sin escritura; detecta tools `brain_*` de escritura, `write`/`edit`/`apply_patch` sobre `~/.brain/brains/<slug>/` y comandos `brain` de escritura por shell. Sin transcript.
  - Config: `budget`, `timeoutMs`, `reminder`, `binary`, `slug`, `brainHome` y `enabled`.
  - 13 tests con `node --test`; guía de instalación en `docs/INSTALACION-AGENTES.md` y en `plugins/dsh-brain-local/README.md`.
- Los plugins de Claude (`brain`) y DSH (`dsh-brain-local`) comparten la versión 2.5.0.

## 2.4.0

- `brain history <id>`: historial git de una página (`--limit`, `--diff <rev>`, `--json`).
- `brain links <id>`: backlinks por `[[wiki-links]]` y `related` del frontmatter (`--json`).
- Auto-commit al crear/actualizar páginas cuando el cerebro es repo git (identidad `Brain <brain@local>`, sin commits vacíos).
- `run_git_output` en `brain-storage` captura stdout/stderr para errores claros.

## 2.3.1

- `brain hook stop` reconoce el transcript de Codex (`response_item` con `message`/`function_call`/`custom_tool_call`) y el de GitHub Copilot (`events.jsonl` con `assistant.message`/`tool.execution_start`), además del formato Claude, y detecta escrituras en Brain vía MCP, shell o `apply_patch`.
- Plugin de OpenCode corregido para llamar a `brain hook start` en lugar del subcomando retirado `brain agents hook start`.
- Hooks `SessionStart`/`Stop` documentados y configurados para Qwen, CommandCode y GitHub Copilot; Claude actualiza el plugin a 2.3.1.
- Guía de instalación por agente (`docs/INSTALACION-AGENTES.md`) con MCP, hooks e instrucciones de usuario y proyecto; README usa el logo del proyecto.
- La guía incluye migración de Brain 1.x a 2.x (`brain export`, verificación, hooks retirados, rollback y funciones sustituidas).

## 2.3.0

- `brain web` estrena vista **Grafo** en el catálogo: red de conocimiento del brain con nodos por página (color por tipo, tamaño por grado) y aristas por relación (`related` del frontmatter y `[[wiki-links]]` del cuerpo, con estilos y leyenda por tipo de relación).
- Grafo interactivo: arrastre para mover el lienzo, rueda y botones de zoom con porcentaje, ajuste automático a la vista, nodos arrastrables y panel lateral con la ficha del registro (chip de tipo, estado, resumen, contenido y salto a la ficha completa).
- Nuevo endpoint `GET /data/brains/{brain}/graph` (solo lectura, `status=active|all`; otros valores devuelven 400).

## 2.2.0

- `brain web` abre automáticamente la web en el navegador por defecto (`open`/`cmd start`/`xdg-open`).
- Si el puerto está ocupado por otra sesión previa de `brain web`, el proceso anterior se detiene y el servidor arranca de nuevo; si lo ocupa otro proceso, se avisa del conflicto sin matarlo.

## 2.1.0

- Brain Web adopta el sistema de diseño de gitmanual: `/global.css` se sirve en local y las páginas cargan encima `app.css` y `help.css` con sus tokens, tipografía (Archivo e IBM Plex Mono locales con licencias OFL) y componentes (cabecera sticky, botones `.btn`, chips, paneles, formularios y diálogo `.contact`).
- El buscador estrena portada con hero y diagrama (`brain-jar.png`), búsqueda global en cabecera, catálogo con vista de tarjetas/tabla, detalle en diálogo ampliado, pie de tres columnas y botón flotante de búsqueda. Los tipos 2.0 (`incidencia`, `doc`, `session`) tienen chip y color propios.
- La ayuda (`/ayuda`) usa el mismo tema y mantiene los comandos 2.0 (`doctor`, `items`, exportación). La CSP permite imágenes `data:` usadas por el CSS.
- Portado desde la rama de diseño web 1.7.0 y adaptado a markdown-first 2.0.

## 2.0.0

- **BREAKING CHANGE:** pivote markdown-first. La fuente de verdad son ficheros markdown en un repo git por cerebro (`~/.brain/brains/<slug>/`: `AGENTS.md`, `brain.toml`, `raw/`, `wiki/index.md`, `wiki/log.md`, `wiki/pages/`, `wiki/sessions/`, `wiki/attachments/`). SQLite pasa a índice FTS5 derivado y reconstruible en `.brain/index.sqlite`; sin embeddings ni migraciones de esquema.
- CLI reescrito: `init`, `create`, `list`, `show`, `rename`, `archive`, `remember`, `decision`, `discovery`, `correction`, `get`, `items`, `update`, `search`, `doctor`, `context`, `session start|summary`, `hook`, `mcp`, `web` y `export`. Se retiran `repo`, `scan`, `symbols`, `graph`, `context build/list`, `doctor`, `curator`, `audit`, `llm`, `generate`, `embeddings`, `jobs`, `daemon`, `watch`, `sync`, `backup`, `migrate`, `tui`, `agents` y `serve`.
- MCP reducido a capa fina: `brain_context`, `brain_search`, `brain_get`, `brain_list`, `brain_remember`, `brain_decision`, `brain_discovery`, `brain_correction`, `brain_update`, `brain_doctor`, `brain_session_start` y `brain_session_summary`. Se retiran relations CRUD, scanner/impacto, curator, doctor, generación, embeddings y backup.
- Hook `SessionStart` acotado por presupuesto (índice, log reciente y última sesión); hook `Stop` (`brain hook stop`, alias `end`) que inspecciona el transcript y bloquea una vez la salida si la sesión tuvo sustancia y no hubo escritura en Brain. Web de solo lectura sobre markdown; retirada la API REST autenticada.
- `brain export --db ~/.brain/brain.db --out ~/.brain/brains` migra cerebros, ítems, etiquetas, relaciones, detalles por tipo, fuentes, sesiones y adjuntos desde SQLite 1.x sin tocar `brain.db`; omite borrados y artefactos derivados.
- `brain doctor` (antes `lint`): amplía el chequeo mecánico con `id` frente a fichero, fechas ISO y orden, `confidence`, enlaces markdown y embeds, adjuntos inexistentes/huérfanos, índice duplicado/secciones y salud del almacén (symlinks, `brain.toml`, `default_brain`). MCP expone `brain_doctor`.
- Se eliminan los crates `brain-tui`, `brain-embeddings`, `brain-llm`, `brain-scanner`, `brain-agent` y `brain-git`. Documentación, plugin y skills actualizados a 2.0.0.

## 1.6.0

- Auto-relación best-effort al guardar (`remember`, `decision`, `discovery`, `correction`) en MCP, API y CLI: guarda el embedding del item nuevo, crea relación `related_to` (`origin=curator`) por similitud alta o etiqueta compartida y propuesta Curator para similitud intermedia. Config `[auto_relate]` opt-in (`enabled = false` por defecto); sin embeddings configurados, sin perfil o con el proveedor caído la relación se crea por etiquetas compartidas.
- Backfill `brain auto-relate backfill` para relacionar items ya guardados: usa embeddings actualizados si existen y, si no, etiquetas compartidas; idempotente y con dedupe de relaciones y propuestas.
- Instrucciones de agentes: relacionar tras guardar con `brain_relate` usando el tipo semántico correcto.
- `brain-embeddings`: `embed_texts_with_timeout` para acotar la latencia de la auto-relación.

## 1.5.0

- Brain Web: cabecera con botones de icono (buscador, ayuda y tema con luna/sol según el estado), cierre de modales con icono «X» y modal más ancho en escritorio.
- Release: el workflow y `scripts/release-local.sh` compilan macOS arm64/x64, Linux x86_64 y Windows x86_64; paquetes `.tar.gz` (`.zip` en Windows) con checksums verificados antes de publicar.

## 1.4.2

- Añade favicon de cerebro a Brain Web, servido en `/favicon.svg` y referenciado en la página de búsqueda y en la ayuda.

## 1.4.1

- Corrige el plugin: `.gitignore` excluía `plugins/brain/.mcp.json`, así que no se registraba el servidor MCP. Se añade la negación y se publica la 1.4.1.

## 1.4.0

- Marketplace de Claude en el propio repo y plugin `brain` con MCP, hooks de sesión y skills.
- `scripts/brain.sh` resuelve o descarga el binario de la release según plataforma y verifica `SHA256SUMS`.
- `scripts/release-local.sh` comprueba que la versión del plugin coincide con `Cargo.toml` y valida con `claude plugin validate`.

## 1.3.1

- Release de cierre de versión sin cambios funcionales: publica el estado de `main` tras la 1.3.0.

## 1.3.0

- Ayuda integrada en Brain Web con índice, inicio rápido, guía de uso y ejemplos copiables.
- Referencia del CLI generada por el binario, con filtro de comandos y subcomandos.

## 1.2.1

- Esquinas redondeadas en las tarjetas, paneles, controles y detalle de Brain Web.

## 1.2.0

- Catálogo completo por brain, agrupado por tipo, con filtro y acceso al detalle de cada registro.
- Pie de página con Destroyer, el año actual y la versión de Brain.

## 1.1.0

- Buscador web local de solo lectura con `brain web`. Permite seleccionar un brain activo, buscar por texto, filtrar por tipo y abrir el contenido de cada resultado.
- Tema neobrutalista inspirado en GitManual, con modo claro y oscuro y fuentes integradas.
- La web funciona sin token. La API de integraciones conserva la autenticación Bearer.
