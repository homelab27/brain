---
name: brain-cerrar
description: "Trigger: cierra en Brain, guarda el traspaso, lo dejamos aquí. Resume lo verificado y deja listo el siguiente paso."
license: Apache-2.0
---

## Activación

Úsala al terminar una unidad de trabajo que deba quedar documentada.

## Ejecución

1. Verifica antes de afirmar: fmt, clippy, pruebas o la comprobación propia del cambio; anota lo que no pudiste comprobar.
2. Guarda hechos con `brain --brain <slug> remember`, decisiones con `brain --brain <slug> decision` (rationale y alternativas) y errores resueltos con `brain --brain <slug> correction`. Si la página ya existe, actualízala con `brain --brain <slug> edit <id>`, no dupliques.
3. Relaciona páginas con enlaces `[[slug]]`/`related` o `--relate tipo:target`, no con tablas.
4. Cierra con `brain --brain <slug> session summary --done "…" --pending "…" --close`.
5. No guardes secretos, tokens ni datos personales.
6. Sin shell (Claude Desktop): usa las tools MCP `brain_remember`, `brain_decision`, `brain_correction`, `brain_update` y `brain_session_summary`.

## Salida

Resumen breve de lo verificado y el siguiente paso concreto.
