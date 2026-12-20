# Diseño: Grafo de relaciones en Brain Web

**Fecha**: 2026-12-20
**Estado**: aprobado (enfoque A, elegido por el usuario)

## Intención y por qué

Mostrar en la web un grafo de relaciones del conocimiento de cada brain: cada página es un nodo, cada relación (`related` en frontmatter y `[[wiki-link]]` en el cuerpo) es una arista. Sirve para ver la estructura del conocimiento de un vistazo y navegarlo por conexión, no solo por búsqueda.

## Enfoques considerados

1. **Tercera vista "Grafo" en el catálogo (elegida)** — nuevo endpoint de datos + tercera opción en el toggle existente (Tarjetas | Tabla | Grafo), render en SVG con un mini layout de fuerzas en JS vanilla. Sin dependencias, reutiliza dialog de detalle, tema y CSP actuales. Menos código y una sola página.
2. **Página dedicada `/grafo`** — canvas a pantalla completa con zoom/pan. Descartada: duplica navegación, más peso embebido, y el catálogo ya es el punto de exploración.
3. **SVG estático server-side** — descartado: sin clicks no se explora.

## Alcance

### Backend (crates/brain-api/src/web.rs)

- Nuevo handler `graph`: `GET /data/brains/{brain}/graph`.
- Usa `repo.scan_pages()` vía `list_pages(&PageFilter::default())` para obtener todas las páginas activas y archivadas (incluye `session`).
- Respuesta JSON:
  ```json
  {
    "nodes": [{"id": "...", "kind": "wiki", "title": "...", "status": "active"}],
    "edges": [{"source": "slug-a", "target": "slug-b", "type": "related_to"}]
  }
  ```
- Aristas: `page.related` (tipo real de la relación) + `extract_wiki_links(page.body)` (tipo `"wiki_link"`).
- Se descartan aristas cuyo target no existe (huérfanas), y auto-aristas (source == target).
- Filtrado por estado con query param `?status=active|archived|all` (por defecto `active`); se marca con `ponytail:` el límite.
- Mismo guard de brain activo que el resto (`open_active`).
- Test en el módulo `tests` existente.

### Frontend (crates/brain-api/web/)

- **index.html**: tercera opción "Grafo" en el `seg view-toggle`.
- **app.js**:
  - `currentView = "graph"` al pulsar el botón; persiste en `localStorage["brain-view"]` igual que las otras.
  - En vista grafo se ignoran filtros de búsqueda activa: se pide `graph` con `?status` según el estado actual (si hay búsqueda activa con filtro de texto, se muestra igualmente el grafo completo activo — la búsqueda no aplica al grafo).
  - Fetch de `/data/brains/{brain}/graph`, render SVG:
    - Mini simulación de fuerzas vanilla JS (~150 líneas): repulsión entre nodos, atracción por aristas, centrado hacia el centro, ~300 iteraciones asíncronas (requestAnimationFrame) para no bloquear.
    - Nodos: círculo coloreado por tipo (reutiliza colores de chips `kind-*` de app.css vía clases), radio por grado (conexiones), título al lado.
    - Aristas: línea con opacidad baja; hover resalta arista y nodos conectados.
    - Click en nodo → `openDetail(base, id)` existente.
  - Fallback: si un brain no tiene relaciones, mensaje "Sin relaciones que mostrar" en el área.
- **app.css**: estilos del grafo (svg a ancho completo, alto fijo ~520px, tooltip por hover).

## No es parte (non-goals)

- Zoom/pan persistente, minimapa, agrupar por clusters automáticos.
- Editar relaciones desde la web.
- Grafo entre brains (solo dentro de un brain).
- Aplicación de la búsqueda de texto al grafo.

## Qué queda al constructor

- Nombre exacto de clases CSS y proporciones del layout de fuerzas (libertad dentro del estilo gitmanual existente).
- Detalles de test del endpoint.
- Orden de iteraciones y damping de la simulación si 300 no converge bien con 135 páginas.
