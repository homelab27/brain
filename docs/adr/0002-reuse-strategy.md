# ADR-002: Estrategia híbrida de reutilización

- Estado: aceptado
- Fecha: 2026-12-06

## Contexto

Existen proyectos que resuelven partes del problema (Engram, CodeGraph, CodeMesh, Lumen, CocoIndex, Atlas). El Brain de Manager 2.0 implementa memoria, BM25, Doctor, Curator y contexto por tarea, pero en TypeScript y PostgreSQL.

## Decisión

- Dominio, gobernanza y contratos son propios de Brain.
- Las referencias externas se estudian y se reutilizan solo tras auditar código, licencia, rendimiento y compatibilidad.
- El Brain de Manager 2.0 se usa como referencia funcional y de comportamiento; no se copia código ni se depende de su stack.
- Toda reutilización relevante se registrará en un ADR.

## Consecuencias

- Se evita reinvención innecesaria sin acoplar Brain a proyectos ajenos.
- Antes de incorporar un componente hay una puerta de auditoría explícita.
