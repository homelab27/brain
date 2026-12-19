# AGENTS.md

This file provides guidance to the AI agent when working with code in this repository.

## Comandos

- Verificación Rust del workspace: `cargo fmt --all --check && cargo clippy --workspace --all-targets -- -D warnings && cargo test --workspace`
- El workspace usa Rust 1.88 (edition 2024).

## Ramas y commits

- Nunca se trabaja en `main`: crea siempre una rama para el cambio (`feat/...`, `fix/...`) antes de editar.
- Commits en Conventional Commits y español (`feat(context): ...`, `fix(storage): ...`) tras pasar fmt/clippy/tests.

## Versionado y releases

- Cada cambio sube la versión semver en `Cargo.toml` y `Cargo.lock`: MINOR para funcionalidad, PATCH para correcciones, MAJOR para rupturas.
- Publicar es crear y subir un tag `vX.Y.Z`; el workflow Release compila el CLI para arm64/x64. No reutilices una versión ya publicada.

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

Protocolo de lectura, escritura y sesión: `~/.claude/CLAUDE.md`, sección «Brain, documentación, wiki y memoria».

La fuente de verdad son los markdown de `~/.brain/brains/<slug>/` (`wiki/index.md`, `wiki/pages/`, `wiki/log.md`). Al empezar: `brain_context` o `brain_session_start` con el objetivo.
Tras guardar (`brain_remember`, `brain_decision`, `brain_discovery`, `brain_correction`) enlaza con `[[slug]]` o `related` en frontmatter si aplica.
Al cerrar: `brain_session_summary` con hecho y pendiente; `close: true` si termina.
<!-- brain:end -->

## Versionado y control de código

Utiliza Semantic Versioning (SemVer) y Conventional Commits como estándares obligatorios durante todo el ciclo de desarrollo.

- Aplica el versionado MAJOR.MINOR.PATCH.
- Utiliza commits convencionales: feat, fix, refactor, docs, chore, test, build, ci y perf.
- Identifica los cambios incompatibles mediante BREAKING CHANGE.
- Mantén actualizado el archivo CHANGELOG.md.
- Utiliza etiquetas Git (v1.0.0) para identificar las versiones publicadas.
- Incrementa la versión según la naturaleza de los cambios.MINOR para funcionalidad, PATCH para correcciones, MAJOR para rupturas.
- Mantén los commits atómicos, descriptivos y trazables.
- Garantiza la coherencia entre las versiones del código, los archivos de configuración y las compilaciones.
- Cualquier cambio final antes de generar release debe subir la version dependiendo del tipo de cambio realizado.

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

Toda modificación del código debe estar asociada a una issue y esta a su vez a una tarea en manager.destroyer.me, garantizando la trazabilidad entre requisitos, implementación, pruebas y versiones publicadas. Todo esto se hara siempre y cuando el usuario no diga lo contrario.

## Publicacion de version

- Publica siempre los artefactos de las releasee, si se te indica lo contrario ejecutando el script `release-local.sh`.
- Una vez publicado, pregunta si instalar el binario en el ordenador desde el que se ejecuta.
