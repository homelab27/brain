# ADR-005: Memoria, sesiones y versionado

- Estado: aceptado
- Fecha: 2026-12-06

## Contexto

La fase 2 incorpora memoria, decisiones, descubrimientos, correcciones, sesiones, etiquetas, fuentes, relaciones y búsqueda. Todo debe quedar aislado por brain, versionado y operativo sin IA.

## Decisión

- Los elementos de conocimiento comparten `knowledge_items` con un tipo (`memory`, `decision`, `discovery`, `correction`, `wiki`, `card`, `specification`, `rule`) y tablas de detalle para decisión, corrección y descubrimiento.
- Cada creación y cada edición genera una fila en `knowledge_revisions`. La edición incrementa `revision` y actualiza `content_hash`.
- El hash de contenido usa el cuerpo normalizado; si está vacío, el título. Los duplicados del mismo tipo y brain se rechazan salvo `--allow-duplicate`.
- El slug es único por brain y tipo; se deriva del título o se aporta explícitamente y se valida.
- Archivar cambia el estado a `archived`; eliminar es lógico (`deleted_at`) para conservar revisiones y auditoría. Ambos quedan excluidos de listados y búsqueda.
- Etiquetas normalizadas a minúsculas, fuentes con path/símbolo/commit/URL y relaciones tipadas con confianza y origen.
- Sesiones con objetivo, agente y cliente; eventos con secuencia; cierre con resumen goal/done/discovered/decided/pending y bloqueo de doble cierre.
- Búsqueda BM25 sobre título, resumen y contenido con filtros de tipo, estado y etiquetas; consultas saneadas por términos.

## Consecuencias

- El conocimiento es auditable y reconstruible sin servicios externos.
- La detección de duplicados es determinista; la consolidación semántica queda para el Curator con IA.
- La búsqueda vectorial y la importación/exportación se añadirán sin cambiar este modelo.
