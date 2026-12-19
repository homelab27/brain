# AGENTS.md — esquema de la wiki de Brain

Cerebro: **{{name}}** (`{{slug}}`).

Este repositorio es una wiki markdown mantenida por agentes. La fuente de verdad son los ficheros: `raw/` guarda fuentes inmutables y `wiki/` el conocimiento compilado.

## Estructura

- `raw/` — fuentes originales (artículos, notas, capturas, datos). No se modifican.
- `wiki/pages/<slug>.md` — una página por conocimiento (memoria, decisión, descubrimiento, corrección, wiki, incidencia, doc).
- `wiki/sessions/<slug>.md` — traspasos de sesión.
- `wiki/index.md` — catálogo: una línea por página enlazada, agrupada por tipo (`## <tipo>`). Se lee primero para responder.
- `wiki/log.md` — registro append-only: `## [ISO-8601] ingest|query|doctor|session — resumen`.
- `wiki/attachments/` — adjuntos referenciados por las páginas.

## Formato de página

```markdown
---
id: slug-de-la-pagina
title: Título corto
type: memory | decision | discovery | correction | wiki | incidencia | doc | session
status: active | superseded | archived
summary: Una frase que resume la página
tags: [tema, proyecto]
created: 2026-01-01T00:00:00Z
updated: 2026-01-01T00:00:00Z
related:
  - type: supersedes
    target: slug-de-otra-pagina
sources:
  - file:ruta/o-url
---

Cuerpo markdown.
```

Campos específicos por tipo en frontmatter (o en el cuerpo): decisión (`rationale`/contexto, `alternatives`, `consequences`), descubrimiento (`evidence`, `confidence`), corrección (`context`, `solution`, `prevents`). Las relaciones son enlaces `related` o `[[slug]]` en el cuerpo, con tipo semántico cuando aplique (`supersedes`, `contradicts`, `derived_from`, `governed_by`, `documented_by`, `solves`, `documents`, `supports`, `related_to`).

## Operaciones

1. **Ingest:** lee la fuente en `raw/`, crea o actualiza la página con `brain remember|decision|discovery|correction` o editando markdown. Actualiza `wiki/index.md` y añade una entrada a `wiki/log.md` (el CLI/MCP lo hacen solos). Una fuente puede tocar varias páginas.
2. **Query:** lee `wiki/index.md`, abre las páginas relevantes y responde citando los slugs. Si la respuesta es valiosa, guárdala como página nueva.
3. **Doctor:** ejecuta `brain doctor`. Corrige páginas huérfanas, enlaces/relaciones/adjuntos rotos, frontmatter, fechas o metadatos inválidos y, tú, contradicciones, afirmaciones obsoletas, conceptos sin página y cruces que falten.
4. **Sesión:** al empezar, carga el contexto (`brain context`, o el hook lo inyecta). Al terminar, guarda el traspaso con `brain session summary`.

## Reglas

- Los ficheros markdown son la verdad. `.brain/index.sqlite` es un índice FTS derivado: se puede borrar y se reconstruye.
- No guardes secretos, tokens ni datos personales.
- No edites `raw/`. No borres conocimiento: marca `status: superseded` o `archived`.
- Git registra el historial; no reescribas commits ya compartidos.
- Namespaces: los cerebros se guardan en `~/.brain/brains/<slug>/`; cada uno es un repo git independiente.
