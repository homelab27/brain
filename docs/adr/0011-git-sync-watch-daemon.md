# ADR-011: Git Sync incremental, watcher, cola y daemon

- Estado: aceptado
- Fecha: 2026-12-06

## Contexto

La fase 8 mantiene el índice al día cuando cambian los repositorios, sin modificar el repositorio ni depender de un servicio externo.

## Decisión

- `brain sync` lee la rama y HEAD con `git` en solo lectura, escanea con los hashes conocidos y solo reindexa archivos nuevos o modificados. Los archivos desaparecidos se eliminan del índice.
- Cada sincronización guarda un snapshot con rama y commit, actualiza `repository_branches` e ingiere el historial de commits en el Commit Graph. El Code Graph se reconstruye cuando hay archivos cambiados o eliminados.
- Si no cambian archivos, rama ni commit, no se reescribe el índice; el informe lo indica.
- No se hace checkout, no se modifica el working tree y no se ejecutan hooks ni scripts del repositorio.
- Watcher por polling: `brain watch` sincroniza cada N segundos (por defecto 3) y admite `--once` para automatizaciones y pruebas. El intervalo actúa como debounce.
- Daemon opcional: `brain daemon` sincroniza todos los repositorios del brain cada N segundos (por defecto 300) y admite `--once`. La instalación como servicio launchd/systemd queda para la fase de distribución.
- Cola persistente mínima: cada sincronización registra un trabajo `git_sync` con estados `running`, `succeeded` o `failed`, resultado y error. `brain jobs list` los consulta.
- Las ramas se registran, pero el conocimiento y el grafo aún no se aíslan por rama; cambiar de rama fuerza la reindexación de los archivos afectados.

## Consecuencias

- El índice se mantiene actualizado de forma determinista y auditable.
- El polling evita dependencias nativas y es suficiente para uso local; los eventos del sistema pueden añadirse después.
- La cola es observable, aunque todavía no hay múltiples workers reclamando trabajos.
