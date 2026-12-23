# Backlog de funcionalidades Brain 2.x — Plan / roadmap

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement each feature task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** catálogo priorizado de funcionalidades nuevas para Brain 2.x (markdown-first, local-first), con alcance, reutilización, esfuerzo y criterios de aceptación, listo para convertir en issues + tareas Manager cuando se elija una.

**Architecture:** todo se apoya en las capas finas actuales (CLI `brain-cli`, storage `brain-storage/src/repo.rs`, MCP `brain-mcp`, web `brain-api/src/web.rs`). El markdown en `~/.brain/brains/<slug>/` es la fuente de verdad; `.brain/index.sqlite` es índice FTS derivado y reconstruible. Ninguna feature debe reintroducir daemon, embeddings, curator, scanner ni relations CRUD.

**Tech Stack:** Rust 1.88 (edition 2024), clap, rusqlite (FTS5), axum + serde_json (web), JS vanilla + SVG (web). Sin dependencias nuevas: `notify` descartado (F7 usa `brain reindex` manual).

**Versión base:** 2.3.1 (`Cargo.toml`). Cada feature sube MINOR (funcionalidad) o PATCH (corrección) en `Cargo.toml` + `Cargo.lock`, y el `version` de `plugins/brain/.claude-plugin/plugin.json` debe coincidir.

## Global Constraints

- Workspace Rust 1.88; verificación obligatoria antes de commit: `cargo fmt --all --check && cargo clippy --workspace --all-targets -- -D warnings && cargo test --workspace`.
- Commits en Conventional Commits en español, en rama nueva (`feat/...`, `fix/...`), nunca en `main`.
- Cada cambio sube versión semver en `Cargo.toml` y `Cargo.lock`; `plugin.json` coincide. No reutilizar versión publicada. Actualizar `CHANGELOG.md` en cada feature.
- Local-first sin telemetría: nada se envía a terceros sin autorización. `brain sync` solo a un remote git del usuario.
- Markdown-first: el conocimiento vive en ficheros; el índice es derivado. No añadir esquema SQL obligatorio ni migraciones de conocimiento.
- Pruebas/dev nunca escriben en `~/.brain` real: usar directorios temporales (`--home`).
- Tras mergear y compilar, instalar el binario en `/Users/destroyer/.local/bin/brain` conservando backup de la versión anterior.
- Toda feature elegida → issue GitHub (etiqueta `enhancement`/`feature`) + tarea en Manager 2.0, trazabilidad rama/commit/PR ↔ issue ↔ tarea. Se crea issue + tarea siempre para cada feature del backlog.
- **Decisiones de diseño confirmadas:**
  - **Auto-commit al escribir:** si el cerebro es repo git (`.git` existe), `create_page` y `update_page` hacen `git add` + commit con identidad `Brain <brain@local>` y mensaje `feat(ingest): <tipo> <id>`; así `history` siempre tiene datos reales. Cerebros sin git: no falla, solo no commitea.
  - **Helper git con salida:** añadir `run_git_output(dir, args) -> Result<String, BrainError>` (captura stdout/stderr y código) sin cambiar `run_git: bool` existente; `history`, `--diff` y `sync` lo usan para errores claros.
  - **F7 sin dependencia:** descartar `brain watch` con `notify`; en su lugar `brain reindex` manual que reconstruye `.brain/index.sqlite` (usa un `rebuild_index` público).
  - **Trazabilidad:** issue GitHub (`enhancement`/`feature`) + tarea Manager 2.0 antes de implementar cada feature.

## Ya existe — NO proponer como nuevo

- `search` con `--kind --status --tag --limit --json` y snippet resaltado (`snippet(pages_fts, …, '»','«','…')` en `repo.rs::search`). Los filtros de búsqueda ya están.
- `doctor` detecta: ficheros/directorios que faltan, ids duplicados, id frontmatter ≠ fichero, tipo desconocido, entrada duplicada en `index.md`, página huérfana sin entrada en índice, enlace roto `[[target]]`, adjuntos referenciados. Es solo lectura.
- Grafo de relaciones en Brain Web (vista "Grafo", endpoint `/data/brains/{brain}/graph`, PR #56 / 2.3.0).
- `git init` por cerebro (`create_skeleton`, `run_git`), `.gitignore` con `.brain/`.
- `export` / `export_legacy` (SQLite 1.x → cerebros markdown). No hay `import`.
- Relaciones vía `[[slug]]` y `related` en frontmatter; `extract_wiki_links` en `repo.rs`.

## Descartado — contradice el diseño 2.x

Embeddings / búsqueda vectorial, curator, jobs / daemon, scanner de código (Tree-sitter), code graph / impact, relations CRUD con tools dedicadas. Se retiraron a propósito en 2.x; no reintroducir.

---

## Fase 1 — Quick wins (máximo valor, mínimo código nuevo)

### F1. `brain history <id>` — historial y diff de una página vía git

**Files:**
- Modify: `crates/brain-cli/src/main.rs` (nuevo subcomando `History { id, limit, diff }`).
- Modify: `crates/brain-storage/src/repo.rs` (método `page_history(&self, id, limit) -> Result<Vec<CommitInfo>>` y `page_diff(&self, id, rev) -> Result<String>`; añadir `run_git_output` y auto-commit en `create_page`/`update_page`).
- Modify: `crates/brain-cli/tests/cli.rs` (o tests inline en `repo.rs` con repo git temporal).

**Reutiliza:** `run_git` existente queda como está; **añadir** `run_git_output(dir, args) -> Result<String, BrainError>` que capture stdout y stderr (los comandos actuales solo devuelven bool). Ruta de la página: `wiki/pages/<id>.md` o `wiki/sessions/<id>.md` (igual que en `doctor`).

**Auto-commit (decisión confirmada):** en `create_page`/`update_page`, si `self.root.join(".git").exists()`, ejecutar `git add -A` + `git -c user.name=Brain -c user.email=brain@local commit -q -m "<mensaje>"`. Si no es repo git, continuar sin error. Commit solo si hay cambios (evitar commits vacíos).

**Alcance:** `brain history <id>` lista commits que tocaron el fichero (hash, fecha, mensaje) con `git log --follow --format=... -- <rel>`. `--diff <rev>` muestra `git show <rev> -- <rel>` (no `git diff` genérico). `--limit N` (default 20). `--json` opcional.

**Criterios de aceptación:**
- [ ] Página con historial devuelve commits en orden cronológico inverso.
- [ ] Página sin commits (cerebro sin git o fichero nuevo) devuelve lista vacía, no error.
- [ ] `--diff` contra una revisión válida produce diff; revisión inexistente → error claro con stderr de git.
- [ ] Escribir páginas en cerebro con git genera commits; sin git no falla.
- [ ] Test con repo git temporal (`--home`), nunca `~/.brain` real.

**Esfuerzo:** bajo. **Versión:** MINOR (2.4.0).

### F2. `brain doctor --fix` — modo reparación de lo que doctor ya detecta

**Files:**
- Modify: `crates/brain-cli/src/main.rs` (`Doctor { json, fix }`).
- Modify: `crates/brain-storage/src/repo.rs` (`doctor_fix(&self) -> Result<Vec<FixAction>>`; refactor de la detección o nuevos helpers; hacer públicos `rebuild_index` y la inserción en índice).
- Modify: `crates/brain-cli/tests/cli.rs` (o tests inline en `repo.rs`).

**Reutiliza:** `doctor()`, `scan_pages()`, `extract_index_targets`, `ensure_index()` (privado), `log_append`, `update_index` (privado).

**Notas de diseño (bloqueante detectado):** `DoctorFinding` solo tiene `severity/path/message`; no parsear mensajes. Opciones: (a) refactorizar `doctor()` para emitir hallazgos tipados (`FindingKind` interno) y derivar `DoctorFinding` para CLI/MCP; (b) en `doctor_fix` recomputar directamente lo que se puede arreglar (índice duplicado, huérfanas, índice derivado) con las funciones existentes. Preferir (b) por menor riesgo. `ensure_index` solo reconstruye si detecta staleness; añadir `pub fn rebuild_index(&self)` que fuerce reconstrucción y lo usen `doctor --fix` y `brain reindex` (F7).

**Alcance (solo reparaciones seguras, idempotentes):**
- Reconstruir `.brain/index.sqlite` forzando rebuild (`rebuild_index`).
- Añadir entrada en `wiki/index.md` para páginas huérfanas detectadas, reutilizando la lógica de `update_index` (hacerla reutilizable por página).
- Quitar entradas de índice duplicadas (conservar la primera).
- **No** borrar páginas, **no** resolver enlaces rotos automáticamente (requieren decisión humana); esos se reportan, no se arreglan.
- `doctor --fix` ejecuta reparaciones y luego re-ejecuta `doctor()`; si quedan hallazgos (p. ej. enlaces rotos), los imprime y **sale con código 1** (mismo contrato que `doctor` sin `--fix`). Los hallazgos reparados se listan como acciones aplicadas.

**Criterios de aceptación:**
- [ ] `doctor --fix` reconstruye índice y deja `doctor` sin hallazgos de índice/huérfanas.
- [ ] Idempotente: segunda pasada no produce cambios.
- [ ] Enlaces rotos y adjuntos faltantes se reportan como pendientes, no se modifican (el comando sale 1 si quedan).
- [ ] Cada reparación se registra en `wiki/log.md` (`log_append` con kind `doctor`).
- [ ] Tests con cerebro temporal con huérfanas + índice duplicado.

**Esfuerzo:** bajo-medio. **Versión:** MINOR (2.5.0).

### F3. `brain links <id>` — backlinks por CLI

**Files:**
- Modify: `crates/brain-cli/src/main.rs` (`Links { id, json }`).
- Modify: `crates/brain-storage/src/repo.rs` (`backlinks(&self, id) -> Result<Vec<PageSummary>>` invirtiendo `extract_wiki_links` + `related` sobre `list_pages`).
- Modify: `crates/brain-cli/tests/cli.rs` (o tests inline en `repo.rs`).

**Reutiliza:** `extract_wiki_links` (ya soporta `[[target|alias]]` e ignora embeds), `list_pages`, `PageFilter`. El grafo web es visual; esto es consulta CLI/MCP.

**Alcance:** lista páginas que enlazan a `<id>` (por `[[id]]` o `related` en frontmatter). `--json`. Deduplicar fuentes (una página que enlace dos veces aparece una vez) y excluir auto-referencia (`source.id == id`). Opcional: exponer también en MCP (`brain_links`) si se quiere parity.

**Criterios de aceptación:**
- [ ] Página enlazada por N páginas devuelve esas N (sin duplicados, sin auto-referencia).
- [ ] Página sin backlinks devuelve lista vacía.
- [ ] Incluye tanto `[[wiki-link]]` como `related` en frontmatter.
- [ ] Test con cerebro temporal, varias páginas enlazando a una.

**Esfuerzo:** bajo. **Versión:** MINOR (2.6.0). F1+F3 agrupados siguen siendo MINOR (funcionalidad nueva), no PATCH.

---

## Fase 2 — Migración y portabilidad

### F4. `brain import` — importar markdown externo

**Files:**
- Modify: `crates/brain-cli/src/main.rs` (`Import { path, kind, into, dry_run }`).
- Modify: `crates/brain-storage/src/repo.rs` (nuevo `import_markdown` en `BrainRepo`; parser de frontmatter externo tolerante; reusa `create_page`, `Page::new`).
- Modify: `crates/brain-cli/tests/cli.rs` (o tests inline en `repo.rs`).

**Reutiliza:** `create_page`, `Page::new`, `init_brain_dir` (solo si `--into` apunta a cerebro nuevo; en cerebro existente se escribe con `create_page`). **`parse_page` actual no sirve** para Markdown externo: exige frontmatter con `id`, `title`, `type` (sin default). Hay que implementar parseo tolerante: extraer YAML si existe, mapear title/tags/status/kind con defaults, y si no hay frontmatter generar `Page::new(kind, título_desde_fichero, cuerpo, tags=[])`.

**Alcance:** importar ficheros `.md` de un directorio (Obsidian / Notion export / otro cerebro Brain) como páginas. `--kind` por defecto `memory` (el más genérico de `PAGE_TYPES`); `--into <ruta>` directorio de cerebro destino (existente); `--dry-run` lista qué se crearía sin escribir. Normaliza frontmatter (title, tags, kind, status; ignora claves desconocidas). **Colisiones de id:** renombrar con `unique_id` (sufijo `-2`, `-3`, …) y reportar el mapeo; nunca sobrescribir.

**Criterios de aceptación:**
- [ ] Directorio con N `.md` crea N páginas con frontmatter válido.
- [ ] `--dry-run` no escribe nada.
- [ ] Frontmatter ausente → se genera mínimo (id, title desde nombre, kind).
- [ ] Colisión de id no sobrescribe: se renombra con sufijo y se reporta.
- [ ] Tests con directorio temporal de markdown variado (con/sin frontmatter).

**Esfuerzo:** medio. **Versión:** MINOR (2.7.0).

### F5. `brain sync` — backup/sync a remote git propio

**Files:**
- Modify: `crates/brain-cli/src/main.rs` (`Sync { remote, push, pull, message }`).
- Modify: `crates/brain-storage/src/repo.rs` (reusa `run_git`/`run_git_output` para `add`/`commit`/`push`/`pull`/`status`).
- Modify: `crates/brain-cli/tests/cli.rs` (o tests inline en `repo.rs`).

**Reutiliza:** `run_git`, `run_git_output` (F1), git init existente, `.gitignore` (`.brain/` fuera del sync).

**Alcance:** `brain sync` hace commit de los cambios markdown y push/pull a un remote configurado por el usuario (`git remote get-url origin` o `--remote <url>` que hace `git remote add origin`). Local-first: el remote es del usuario, sin telemetría. `--message` para el commit (identidad `Brain <brain@local>` como en `create_skeleton`). Conflictos: `git pull` que falle por conflicto → `git merge --abort` para dejar el repo limpio y reportar `git status` al usuario, sin resolver a ciegas ni perder datos. Cerebros `--no-git` (sin `.git`): error claro indicando que no hay repo git.

**Criterios de aceptación:**
- [ ] Sin remote configurado → error claro con instrucción de configuración.
- [ ] Commit + push a remote de prueba (repo git temporal con remote local).
- [ ] `.brain/index.sqlite` no se commitea (está en `.gitignore`).
- [ ] Conflicto de pull se reporta sin pérdida de datos y deja el árbol limpio (`merge --abort`).
- [ ] Cerebro sin git → error claro.
- [ ] Tests con remote git local temporal.

**Esfuerzo:** medio. **Versión:** MINOR (2.8.0).

---

## Fase 3 — Ergonomía (opcional)

### F6. Plantillas para `remember/decision/discovery/correction`

**Estado:** descartada (2026-12-23): el agente ya genera la estructura de cada tipo; el flag `--template` no compensa su mantenimiento.

**Files:**
- Modify: `crates/brain-cli/src/main.rs` (flag `--template <nombre>`).
- Modify: `crates/brain-storage/src/repo.rs` (prefill de cuerpo/frontmatter por tipo; resolver plantilla en `wiki/templates/<nombre>.md`).
- Modify: `crates/brain-storage/src/repo.rs` (`create_skeleton` crea `wiki/templates/` con plantillas por defecto; `.gitignore` sigue sin excluirlas).
- Modify: `crates/brain-cli/tests/cli.rs` (o tests inline en `repo.rs`).

**Alcance:** plantillas markdown por tipo que prefillan secciones (p.ej. decision: contexto / justificación / alternativas / consecuencias). Reduce fricción al capturar. Plantillas editables por el usuario en `wiki/templates/<nombre>.md` (commiteadas, no en `.brain/` que está gitignored). Si no se pasa `--template`, comportamiento actual. Plantilla inexistente → error claro.

**Criterios de aceptación:**
- [ ] `remember --template <nombre>` crea página con el cuerpo de la plantilla.
- [ ] Plantilla inexistente → error claro.
- [ ] `create_skeleton` incluye plantillas por defecto en `wiki/templates/`.
- [ ] Test de creación con plantilla.

**Esfuerzo:** bajo. **Versión:** MINOR o PATCH.

### F7. `brain reindex` — reconstruir índice FTS manualmente (sustituye a `brain watch`)

**Estado:** implementada en 2.9.0 (issue #73).

**Decisión confirmada:** descartar `brain watch` con `notify` (dependencia nueva innecesaria: `search` ya reconstruye el índice perezosamente cuando está stale vía `ensure_index` y `web`/grafo leen markdown con `list_pages`). En su lugar:

**Files:**
- Modify: `crates/brain-cli/src/main.rs` (`Reindex`).
- Modify: `crates/brain-storage/src/repo.rs` (`pub fn rebuild_index(&self) -> Result<()>` que fuerce la reconstrucción de `.brain/index.sqlite`; reutilizado por F2 `doctor --fix`).
- Modify: `crates/brain-cli/tests/cli.rs` (o tests inline en `repo.rs`).

**Alcance:** `brain reindex` reconstruye `.brain/index.sqlite` desde el markdown (idempotente, sin dependencia nueva). No es daemon ni watch. Imprime páginas indexadas.

**Criterios de aceptación:**
- [ ] Tras editar un `.md` a mano, `brain reindex` actualiza el índice y `search` refleja el cambio.
- [ ] No escribe en `~/.brain` real en tests.
- [ ] `rebuild_index` reutilizado por `doctor --fix`.

**Esfuerzo:** bajo (sin dep nueva). **Versión:** MINOR.

---

## Orden de ejecución recomendado

1. **F1 `history`** + **F3 `links`** (quick wins, reusan git y `extract_wiki_links`). F1 incluye auto-commit y `run_git_output`, que habilita F5.
2. **F2 `doctor --fix`** (repara lo que doctor ya detecta; alto valor operativo; añade `rebuild_index`).
3. **F4 `import`** (desbloquea migración desde otras herramientas).
4. **F5 `sync`** (backup/sync entre máquinas).
5. **F6 plantillas** / **F7 `reindex`** según necesidad real.

Cada feature: issue GitHub (`enhancement`/`feature`) → tarea Manager 2.0 → rama propia → tests → fmt/clippy/test → bump versión + `plugin.json` + `CHANGELOG.md` → PR → merge → instalar binario con backup → documentar en Brain. Trazabilidad rama/commit/PR ↔ issue ↔ tarea.

## Review Focus (transversal)

- Ninguna feature escribe en `~/.brain` real durante tests; siempre `--home` temporal.
- `doctor --fix` y `sync` nunca pierden datos: reparaciones idempotentes, conflictos reportados, sin borrado de páginas.
- `import` no sobrescribe ids existentes.
- Sin telemetría ni terceros: `sync` solo a remote del usuario.
- Índice FTS siempre derivado/reconstruible; nunca fuente de verdad.
- `plugin.json` version coincide con `Cargo.toml` en cada release.
- `CHANGELOG.md` actualizado en cada feature.
- Auto-commit: solo si el cerebro tiene `.git`; nunca falla en cerebros sin git ni hace commits vacíos.
- `run_git_output` captura stdout/stderr para errores claros; `run_git: bool` se mantiene para casos existentes.
- `import` usa parser tolerante (no `parse_page` estricto); colisiones renombran con sufijo y se reportan.
- `doctor --fix` sale con código 1 si quedan hallazgos no reparables (enlaces rotos, adjuntos faltantes).
- `brain reindex` sustituye a `watch`; sin dependencia `notify`.
