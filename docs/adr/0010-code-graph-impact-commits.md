# ADR-010: Code Graph, Commit Graph e impacto

- Estado: aceptado
- Fecha: 2026-12-06

## Contexto

La fase 7 conecta los símbolos escaneados en un grafo consultable y añade historial de commits en solo lectura.

## Decisión

- Nodos de código: repositorio, módulo, archivo y símbolo. Aristas: `CONTAINS`, `DECLARES`, `IMPORTS`, `CALLS`, `IMPLEMENTS` y `TESTED_BY`, con confianza y origen `scan`.
- Resolución de imports heurística: rutas relativas en TS/JS, `crate`/`self`/`super` en Rust y módulos relativos/absolutos en Python. Las llamadas se detectan por nombre dentro del mismo archivo con confianza baja; los `impl`/`implements`/bases se extraen de la firma; los tests se enlazan por convención de nombres (`tests/x.rs`, `test_x.py`, `x_test.go`, `x.test.ts`).
- No se resuelven tipos ni llamadas dinámicas; toda arista guarda su confianza y origen.
- Impacto y dependencias recorren el grafo en anchura con profundidad máxima 5, deduplicando nodos y devolviendo tipo, etiqueta, relación y distancia.
- Commit Graph: `brain-git` lee `git log` en solo lectura (sin checkout ni modificación), guarda commits y padres y crea nodos/aristas `PARENT`. El grafo de commits se limita a los commits ingeridos.
- CLI: `graph code-build`, `graph code-stats`, `graph impact`, `graph dependencies`, `commits sync`, `commits list`. MCP expone `brain_impact`.

## Consecuencias

- El impacto es útil para orientar cambios, pero no sustituye a un análisis semántico.
- La ingesta de commits es un punto de partida; la sincronización incremental y el watcher llegan en la fase 8.
