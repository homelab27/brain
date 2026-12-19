# ADR-0020: markdown-first como fuente de verdad

- Estado: aceptado
- Fecha: 2026-12-19
- Versión: 2.0.0

## Contexto

Brain 1.x almacenaba el conocimiento en SQLite (11 crates, ~30k líneas Rust): FTS5, embeddings, scanner y grafo de código, TUI, API REST, MCP, instalador para seis harnesses, doctor, curator, jobs y daemon. Para un usuario y un homelab, ese coste no compensaba: el conocimiento quedaba encerrado en una base de datos, así que un agente necesitaba MCP, hooks, plugin e instaladores para verlo. El hook de sesión llegaba a recortar 26 ítems por presupuesto.

El método de Karpathy para el que nació Brain propone algo mucho más simple: fuentes crudas inmutables, wiki en markdown mantenida por el LLM, `AGENTS.md` como esquema, `index.md` como catálogo, `log.md` append-only y git como historial. Cualquier agente lee y escribe ficheros con sus herramientas nativas.

## Decisión

La fuente de verdad pasa a ser un repositorio git de markdown por cerebro:

- `AGENTS.md` (esquema y protocolo), `brain.toml` (metadatos), `raw/` (fuentes inmutables) y `wiki/` (`index.md`, `log.md`, `pages/`, `sessions/`, `attachments/`).
- Cada página es markdown con frontmatter YAML: `id`, `title`, `type`, `status`, `summary`, `tags`, `created`, `updated`, `related`, `sources` y campos específicos del tipo. Las relaciones son enlaces `related` o `[[slug]]`, no tablas.
- SQLite queda como índice FTS5 derivado y reconstruible en `.brain/index.sqlite`, solo para `brain search`. Si falta o está obsoleto, se reconstruye desde los ficheros.
- CLI, MCP STDIO, hook de sesión acotado y web de solo lectura son capas finas opcionales sobre los ficheros.
- Se eliminan TUI, embeddings, LLM/generación, scanner y grafo de código, daemon/watch/sync, doctor/curator/audit, jobs y el instalador multi-harness. Git sustituye a backup/sync del conocimiento.
- Los datos de SQLite 1.x se exportan con `brain export --db ~/.brain/brain.db --out ~/.brain/brains`; el `brain.db` original se conserva como respaldo. No se exportan artefactos derivados (embeddings, grafo de código, jobs, reportes).

## Consecuencias

- El conocimiento es legible y editable por cualquier agente o editor sin integrarse con Brain.
- Menos crates y dependencias; desaparecen migraciones de esquema para el conocimiento.
- La búsqueda pierde búsqueda vectorial y anotaciones de código; `rg`, git y `index.md` cubren la escala de un homelab.
- La versión 2.0.0 rompe almacenamiento, CLI y superficie MCP respecto a 1.6.0.
