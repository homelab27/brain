# ADR-012: Context Engine y Context Packs

- Estado: aceptado
- Fecha: 2026-12-06

## Contexto

La fase 9 entrega a los agentes un paquete de contexto acotado, trazable y con restricciones obligatorias.

## Decisión

- El Context Engine combina BM25, coincidencia exacta de slug/título/etiquetas, expansión por relaciones del grafo de conocimiento y búsqueda de símbolos de código.
- Las restricciones obligatorias se seleccionan primero: items verificados o aceptados con prioridad crítica o cards de tipo `constraint`/`security`. Nunca se truncan en silencio; si superan el presupuesto se incluyen completas y el pack se marca `over_budget` con un aviso para dividir la tarea.
- Fusión por puntuación tipo RRF sobre rankings (BM25/exacto/etiqueta/grafo); deduplicación por id conservando la mejor puntuación y motivo.
- Presupuesto configurable (200–100.000 tokens, presets 1k/3k/6k/15k/30k). Estimación aproximada por caracteres/4. El conocimiento puede truncarse con aviso; si no cabe un mínimo, se excluye con motivo.
- Cada pack guarda restricciones, conocimiento, código, omitidos, avisos, configuración y tokens estimados. Se registra un log de recuperación con candidatos, incluidos, latencia y avisos.
- Persistencia en `context_packs` y `context_retrieval_logs`; listado, consulta y borrado con confirmación.
- CLI `context build/list/show/delete`; API `POST /context`, `GET /context/packs`, `GET /context/packs/{id}`; MCP `brain_context`; Playground en el escritorio con tarea, presupuesto, inclusión de código, resultado e historial.
- Sin embeddings ni reranking por LLM en esta fase; BM25 y grafos siguen siendo la base.

## Consecuencias

- Los agentes reciben contexto reproducible y con evidencias, no un volcado indiscriminado.
- El filtro por rama se aplica a restricciones; el resto del conocimiento no está aislado por rama todavía.
- La evaluación de calidad y la búsqueda híbrida con vectores llegan en la fase 11.
