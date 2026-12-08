# ADR-015: Embeddings opcionales y búsqueda híbrida

- Estado: aceptado
- Fecha: 2026-12-06

## Contexto

La fase 13 permite búsqueda semántica opcional sin volverla imprescindible ni mezclar espacios vectoriales.

## Decisión

- Configuración independiente en `[embeddings]` (`mode`, `provider`, `model`, `base_url`, `api_key_env`, `dimensions`). Modos: `disabled`, `local` y `remote`. El modo `agent` no genera embeddings por sí solo; si se usa búsqueda híbrida se etiqueta el fallback BM25+grafo.
- Cliente compatible con OpenAI `/embeddings`; la API key solo se lee de una variable de entorno y nunca se almacena. Local admite proveedores sin clave.
- Perfiles por provider/model/dimensiones; los vectores se guardan como BLOB f32 con hash de contenido. Vectores obsoletos se ignoran en búsqueda y se contabilizan como `stale`.
- Índices derivados y reconstruibles: `embeddings build` indexa lotes, `embeddings clear --yes` elimina el perfil, `index_states` registra cobertura.
- Índice ANN embebido con `sqlite-vec` (versión 0.1.6), sin servicio externo. Se crea una tabla virtual por perfil con métrica coseno, gobernada por `embedding_ann_indexes`; se reconstruye al indexar y se elimina con el perfil. Si la extensión o el índice no están disponibles o quedan incompletos, la búsqueda vectorial usa el escaneo completo como fallback y `embeddings status` lo indica.
- Búsqueda `lexical`, `vector` e `hybrid`. Híbrida fusiona BM25 y vectores con RRF y añade vecinos del grafo; cada resultado indica motivo (`lexical`, `vector`, `hybrid`, `graph`). Sin vectores disponibles, híbrida degrada explícitamente a BM25+grafo.
- No se mezclan dimensiones: consulta y perfil deben coincidir. Cambiar de modelo exige nuevo perfil y reindexado.
- CLI: `embeddings status|build|clear`, `search --mode`. MCP expone `mode` en `brain_search` (`lexical`, `vector`, `hybrid`); la configuración de `[embeddings]` se propaga a `brain mcp` al arrancar y los filtros se respetan en los tres modos. La API local mantiene búsqueda léxica en esta fase.

## Consecuencias

- La búsqueda funciona sin IA y la semántica es opcional, etiquetada y reversible.
- La similitud se resuelve con el índice ANN de sqlite-vec cuando está disponible; si no, se recorre el perfil y se calcula coseno en Rust.
- La evaluación de relevancia es básica; benchmarks formales quedan pendientes.
