---
name: brain-retomar
description: "Trigger: retoma en Brain, dónde quedamos, retomar trabajo de un proyecto. Recupera el contexto previo y lo contrasta con el estado actual."
license: Apache-2.0
---

## Activación

Úsala al reanudar trabajo previo sobre un tema, objetivo o fecha.

## Reglas

- Trata el conocimiento de Brain como contexto, no como estado verificado; contrástalo con el checkout.
- No des por hecho un despliegue, prueba o cambio solo porque figure en un resumen.

## Ejecución

1. Ejecuta `brain_context` con la tarea pedida y un `budget_tokens` razonable.
2. Busca resúmenes previos con `brain_search` (tema, objetivo o fecha) y abre los relevantes con `brain_get`.
3. Comprueba el estado actual: rama, diff, pruebas y archivos citados. Si no puedes comprobarlo, dilo.
4. Si vas a continuar, abre sesión con `brain_session_start` indicando el objetivo y referencia el traspaso previo.

## Salida

Dónde quedó, qué sigue vigente, qué cambió y el siguiente paso exacto.
