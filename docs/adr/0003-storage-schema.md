# ADR-003: Almacenamiento y esquema v1

- Estado: aceptado
- Fecha: 2026-12-06

## Contexto

SQLite es la fuente de verdad. El conocimiento, la memoria, el grafo y los índices deben convivir, ser reconstruibles y mantenerse aislados por brain.

## Decisión

- SQLite con WAL, claves foráneas activas, busy timeout y migraciones versionadas en `migrations/`.
- Tabla `schema_migrations`; una migración inicial `0001_initial.sql`.
- `knowledge_items` unifica wiki, cards, especificaciones, memorias, decisiones, descubrimientos, correcciones y reglas, con revisiones, fuentes, etiquetas y relaciones. Las decisiones, correcciones y descubrimientos tienen tablas de detalle.
- Grafos de código, conocimiento y commits en `graph_nodes`/`graph_edges` con identificadores estables.
- FTS5 externo sobre `knowledge_items` (título, resumen, contenido) mediante triggers; BM25 disponible desde el inicio.
- Embeddings opcionales y reconstruibles: perfiles, registros y estado de índices separados.
- Adjuntos fuera de SQLite con hash, tamaño, MIME y ruta; control de huérfanos.
- Backups con la API de backup de SQLite; nunca sincronizar el archivo activo por la nube.

## Consecuencias

- Cambiar de modelo de embeddings exige reindexado y no toca el conocimiento.
- Los índices pueden reconstruirse sin pérdida.
- El esquema v1 se valida con fixtures y pruebas que cubren FTS5, claves foráneas y cascadas.
