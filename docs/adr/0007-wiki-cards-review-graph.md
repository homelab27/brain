# ADR-007: Wiki manual, Knowledge Cards, revisión y grafo

- Estado: aceptado
- Fecha: 2026-12-06

## Contexto

La fase 4 añade documentación wiki manual, tarjetas de conocimiento con ciclo de revisión y un grafo de conocimiento consultable.

## Decisión

- Wiki y Knowledge Cards usan `knowledge_items` con tipos `wiki` y `card`, revisiones, fuentes, etiquetas y relaciones.
- Las cards admiten `card_type` extensible (arquitectura, convención, restricción, seguridad, API, troubleshooting, etc.), prioridad y ámbito. Se normaliza a minúsculas y `_`.
- Ciclo de revisión: `draft → pending_review → verified`; el rechazo vuelve a `draft`. Cada transición crea una revisión y una fila en `review_requests` con autor y notas. Aprobar exige que haya una revisión pendiente; la aprobación es humana desde CLI.
- Solo wiki, cards, especificaciones y reglas admiten revisión. Las restricciones críticas no se vuelven obligatorias hasta su verificación.
- El grafo de conocimiento es derivado: nodos por item y aristas por relación. Se mantiene al crear, actualizar, borrar y relacionar, y puede reconstruirse con `graph sync`.
- `graph neighbors` recorre el grafo con profundidad acotada (máximo 5) y devuelve título, tipo, relación y distancia, deduplicando por item.
- La generación automática de wiki y la detección de obsolescencia quedan para fases posteriores (LLM Engine, Doctor y Curator).

## Consecuencias

- El conocimiento puede documentarse y revisarse sin IA ni red.
- Las tarjetas verificadas son la unidad de confianza para agentes; las borradores no se presentan como hechos.
- El grafo es reconstruible y no introduce una dependencia externa.
