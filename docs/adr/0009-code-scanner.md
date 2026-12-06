# ADR-009: Scanner de código con Tree-sitter

- Estado: aceptado
- Fecha: 2026-12-06

## Contexto

La fase 6 indexa repositorios sin IA ni ejecución de código: inventario, símbolos y fragmentos estructurales.

## Decisión

- Scanner determinista en Rust con Tree-sitter para Rust, TypeScript, TSX, JavaScript, Python y Go; fallback textual por líneas para el resto.
- Se respetan `.gitignore`, exclusiones integradas (`target`, `node_modules`, `.git`, etc.) y `.brain/ignore`. Se omiten archivos ocultos, binarios, mayores de 2 MB y extensiones sensibles (`.env*`, `.pem`, `.key`, `.p12`, claves SSH).
- No se ejecuta código, scripts de instalación ni hooks Git. No se siguen enlaces simbólicos.
- Símbolos: funciones, métodos, clases/structs, enums, traits/interfaces, módulos, tipos e imports, con líneas, firma y jerarquía padre.
- Chunks por símbolo y ventanas de texto si no hay símbolos; contenido limitado a 32 KB y redacción heurística de asignaciones con nombres sensibles (`password`, `token`, `secret`, `api_key`, etc.).
- Persistencia: repositorios, snapshot de escaneo, módulos, archivos, símbolos y chunks. El hash de archivo evita reparsear lo no modificado y los archivos desaparecidos se eliminan del índice.
- Búsqueda de símbolos por nombre y listado de archivos. CLI (`repo`, `scan`, `symbols`, `files`) y herramientas MCP (`brain_scan`, `brain_symbol_search`).

## Consecuencias

- El índice de código es reproducible y no depende de un LLM.
- La redacción es conservadora y puede ocultar valores legítimos; se prefiere no almacenar secretos.
- El Code Graph, los commits y el análisis de impacto llegan en la fase 7/8.
