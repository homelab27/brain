# ADR-006: MCP, portabilidad y backups

- Estado: aceptado
- Fecha: 2026-12-06

## Contexto

La fase 3 expone Brain a agentes, permite mover conocimiento entre instalaciones y protege la base de datos.

## Decisión

- MCP con el SDK oficial Rust `rmcp`, transporte STDIO y registro de herramientas. Sin HTTP en esta fase.
- Herramientas mínimas: `brain_list`, `brain_search`, `brain_get`, `brain_remember`, `brain_decision`, `brain_discovery`, `brain_correction`, `brain_session_start` y `brain_session_summary`.
- El servidor abre SQLite por petición, aísla por brain y usa `--brain`/`BRAIN_DEFAULT` como brain por defecto. STDOUT queda reservado al protocolo.
- Exportación a Markdown con front matter YAML más `manifest.json`; exportación ZIP opcional. Se incluyen tipo, estado, prioridad, tags, fuentes y detalles de decisión/corrección/descubrimiento.
- Importación de Markdown, directorios y ZIP. Se preserva el ID cuando está libre, se informa de cada omisión y se rechazan rutas inseguras, symlinks, entradas excesivas y archivos que superen los límites de tamaño.
- Las revisiones históricas no se exportan todavía; se documenta como limitación de la fase.
- Backups con la API de backup de SQLite, verificación `PRAGMA integrity_check` y retención por antigüedad. Restaurar exige `--yes`, verifica el archivo y crea una copia previa `pre-restore-<epoch>.db`.
- El archivo SQLite activo nunca se sincroniza por la nube; los backups son archivos consistentes.

## Consecuencias

- Cualquier agente MCP compatible puede leer y escribir memoria sin credenciales de Brain.
- El conocimiento es portable sin depender de Docker, servidor o proveedor de IA.
- La importación es idempotente por ID y reporta duplicados en lugar de fallar en bloque.
