---
name: brain-retomar
description: "Trigger: retoma en Brain, dónde quedamos, retomar trabajo de un proyecto. Recupera el contexto previo y lo contrasta con el estado actual."
license: Apache-2.0
---

## Activación

Úsala al reanudar trabajo previo sobre un tema, objetivo o fecha.

## Reglas

- Trata el conocimiento de Brain como contexto, no como estado verificado; contrástalo con el checkout.
- La fuente de verdad son los ficheros markdown del cerebro (`wiki/index.md`, `wiki/pages/`, `wiki/log.md`); el CLI y el MCP son capas finas.
- No des por hecho un despliegue, prueba o cambio solo porque figure en un resumen.
- Vía principal: CLI `brain --brain <slug> …`; usa tools MCP `brain_*` solo si no hay shell.

## Ejecución

1. Carga contexto: `brain --brain <slug> context --budget 3000`.
2. Lee `wiki/index.md` y busca resúmenes previos con `brain --brain <slug> search "<tema>"`; abre los relevantes con `brain --brain <slug> get <id>` o leyendo el fichero.
3. Comprueba el estado actual: rama, diff, pruebas y archivos citados. Si no puedes comprobarlo, dilo.
4. Si vas a continuar, abre sesión con `brain --brain <slug> session start "objetivo"` y referencia el traspaso previo.

## Salida

Dónde quedó, qué sigue vigente, qué cambió y el siguiente paso exacto.
