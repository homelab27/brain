# AGENTS.md

This file provides guidance to the AI agent when working with code in this repository.

## Comandos

- Verificación Rust del workspace: `cargo fmt --all --check && cargo clippy --workspace --all-targets -- -D warnings && scripts/test-cli.sh && cargo test --workspace`
- `scripts/test-cli.sh` (smoke test de todos los comandos CLI sobre un cerebro temporal) es obligatorio siempre antes de compilar o publicar: CI, Release y `scripts/release-local.sh` lo ejecutan; si falla, no se compila ni se publica.
- El workspace usa Rust 1.88 (edition 2024).

## Ramas y commits

- Nunca se trabaja en `main`: crea siempre una rama para el cambio (`feat/...`, `fix/...`) antes de editar.
- Commits en Conventional Commits y español (`feat(context): ...`, `fix(storage): ...`) tras pasar fmt/clippy/tests.

## Versionado y releases

- La versión se sube **solo al cortar una release**, no en cada PR ni commit. Entre releases `Cargo.toml` puede ir por detrás de la última versión publicada; `CHANGELOG.md` acumula los cambios bajo `## Unreleased`.
- Al publicar, decidir el bump:
  - `MAJOR`: rupturas de contrato persistente (formato de páginas/frontmatter, datos, API/web/MCP, protocolo de hooks).
  - `MINOR`: funcionalidad nueva y cambios incompatibles de CLI/flags; estos últimos se documentan como `BREAKING CHANGE` en el CHANGELOG.
  - `PATCH`: correcciones sin cambio de comportamiento.
- Publicar es crear y subir un tag `vX.Y.Z`; el workflow Release compila el CLI para arm64/x64. No reutilices una versión ya publicada ni bajes la versión (el auto-update compara numéricamente).
- Mantener sincronizados `Cargo.toml`, `Cargo.lock` y `plugins/brain/.claude-plugin/plugin.json` al publicar.

## Gotchas

- El plugin de Claude vive en `plugins/brain/` y su `version` (`.claude-plugin/plugin.json`) debe coincidir con la de `Cargo.toml`; `scripts/release-local.sh` lo verifica y valida con `claude plugin validate`.
- Las migraciones SQL de `migrations/` son solo el esquema legado 1.x que lee `brain export`; el conocimiento vive en markdown y no tiene migraciones de esquema.
- La plantilla `AGENTS.md` que reciben los cerebros está en `crates/brain-storage/templates/AGENTS.md`, no en este archivo.
- No commitees nunca en `main`; trabaja en la rama del cambio.
- Pruebas y desarrollo no deben escribir en `~/.brain` real: usa directorios temporales (`--home`).

<!-- brain:begin -->
## Brain

**BRAIN_USE:** local
**BRAIN_SLUG:** brain

Fuente de verdad: markdown en `~/.brain/brains/brain/` (`AGENTS.md`, `wiki/index.md`, `wiki/pages/`, `wiki/sessions/`, `wiki/log.md`). `.brain/index.sqlite` es un índice FTS derivado. Cualquier agente puede leer y editar el markdown siguiendo el `AGENTS.md` del cerebro; CLI, MCP y hook son capas finas.

- Arranque: `brain_context` / `brain --brain brain context --budget 3000` y, si hay continuidad, `brain_session_start` / `brain --brain brain session start "objetivo"`.
- Buscar antes de crear: `brain_search` / `brain --brain brain search "consulta"`; si existe, actualiza con `brain_update` / `brain edit`.
- Escribir: `brain_remember` (hechos), `brain_decision` (rationale y alternativas), `brain_discovery` (evidencia y confianza), `brain_correction` (error y solución).
- Relaciones: `[[slug]]` o `related` en frontmatter (`related_to`, `supersedes`, `contradicts`, `derived_from`, `governed_by`, `documented_by`, `solves`, `documents`, `supports`); no hay tools de relaciones en 2.x.
- Doctor: `brain_doctor` / `brain --brain brain doctor`; comprueba índice, enlaces, frontmatter, fechas, adjuntos, log y almacén.
- Cierre: `brain_session_summary` / `brain --brain brain session summary --done "…" --pending "…" --close` con hecho y pendiente.
- Hook de sesión: `SessionStart` inyecta contexto y `Stop` bloquea una vez si no hubo escritura en Brain; si bloquea, guarda o responde «nada que guardar» (Claude Code, Qoder, Codex, Qwen, CommandCode y GitHub Copilot; OpenCode solo contexto).
- En 2.x no hay relations CRUD, scanner, symbols, impact, embeddings, curator, jobs ni daemon. Archivar o borrar exige confirmación explícita.
- Reglas completas por agente: `~/.claude/CLAUDE.md`, `~/.codex/AGENTS.md`, `~/.config/opencode/AGENTS.md`, `~/.dsh/AGENTS.md` y `~/.qwen/QWEN.md`.
<!-- brain:end -->

## Versionado y control de código

Utiliza Semantic Versioning (SemVer) y Conventional Commits como estándares obligatorios durante todo el ciclo de desarrollo.

- Aplica el versionado MAJOR.MINOR.PATCH.
- Utiliza commits convencionales: feat, fix, refactor, docs, chore, test, build, ci y perf.
- Identifica los cambios incompatibles mediante BREAKING CHANGE.
- Mantén actualizado el archivo CHANGELOG.md.
- Utiliza etiquetas Git (v1.0.0) para identificar las versiones publicadas.
- La versión semver se decide y sube solo al generar release (ver «Versionado y releases»).
- Mantén los commits atómicos, descriptivos y trazables.
- Garantiza la coherencia entre las versiones del código, los archivos de configuración y las compilaciones.

## GitHub Issue Management

Utiliza GitHub Issues como sistema centralizado de gestión, planificación y seguimiento del desarrollo.

- Consulta las issues existentes antes de iniciar cualquier tarea.
- Evita crear issues duplicadas.
- Clasifica las issues mediante etiquetas: bug, enhancement, feature, documentation, refactor y technical-debt.
- Define títulos descriptivos, objetivos, requisitos y criterios de aceptación.
- Establece prioridades, dependencias, responsables y milestones cuando corresponda.
- Vincula las ramas, commits y pull requests con sus issues correspondientes.
- Actualiza el estado de las issues durante el desarrollo.
- Documenta las decisiones técnicas, avances y bloqueos en la issue correspondiente.
- Utiliza referencias como #123 y Closes #123 para garantizar la trazabilidad.
- No cierres una issue hasta que su implementación esté completada, probada y validada.
- Mantén GitHub Issues sincronizado con el estado real del proyecto.

Toda modificación del código debe estar asociada a una issue y esta a su vez a una tarea en Manager 2.0, garantizando la trazabilidad entre requisitos, implementación, pruebas y versiones publicadas. Todo esto se hara siempre y cuando el usuario no diga lo contrario.

## Publicacion de version

- Publica siempre los artefactos de las releasee, si se te indica lo contrario ejecutando el script `release-local.sh`.
- Tras mergear y compilar un cambio, instala siempre el binario en `/Users/destroyer/.local/bin/brain` sin esperar a que se pida; conserva backup de la versión anterior.
