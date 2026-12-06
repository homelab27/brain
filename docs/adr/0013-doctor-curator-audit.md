# ADR-013: Doctor, Curator y auditoría

- Estado: aceptado
- Fecha: 2026-12-06

## Contexto

La fase 10 añade diagnóstico determinista, mantenimiento propuesto con aprobación humana y trazabilidad de cambios.

## Decisión

- El Doctor ejecuta reglas deterministas y guarda un informe con hallazgos, severidad, evidencia, propuesta, confianza y estado.
- Reglas implementadas: integridad SQLite, claves foráneas, FTS5, duplicados por hash, fuentes ausentes, críticos sin verificar, etiquetas vacías, conocimiento antiguo (>180 días), símbolos de código ausentes, ciclos de relaciones, nodos huérfanos del grafo y trabajos atascados.
- El Doctor no modifica conocimiento ni índices; solo informa. Las reparaciones quedan como propuestas o acciones manuales.
- El Curator genera propuestas deterministas: fusionar duplicados y relacionar items que comparten etiqueta sin relación. Cada propuesta guarda diff, motivo, evidencia, impacto, autor y revisión base.
- Aplicar, rechazar y revertir son acciones humanas desde CLI. Aplicar valida la revisión base para evitar pisar cambios posteriores, archiva duplicados y crea relaciones `supersedes`, o crea la relación propuesta.
- Revertir restaura estados y elimina relaciones creadas. Toda aplicación, rechazo o reversión registra un evento en `audit_events` con actor, antes y después.
- El grafo de conocimiento se resincroniza tras aplicar o revertir.
- MCP expone `doctor_run`, `doctor_report`, `curator_run` y `curator_proposals`; no permite aplicar propuestas, reservado a CLI/UI humana.

## Consecuencias

- El mantenimiento es auditable y reversible, sin automatismos destructivos.
- Los diagnósticos semánticos y las propuestas asistidas por IA quedan para cuando exista LLM Engine.
- La detección de obsolescencia usa antigüedad; la comparación con commits/ramas llegará con Git Sync avanzado.
