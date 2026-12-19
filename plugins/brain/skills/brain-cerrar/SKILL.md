---
name: brain-cerrar
description: "Trigger: cierra en Brain, guarda el traspaso, lo dejamos aquí. Resume lo verificado y deja listo el siguiente paso."
license: Apache-2.0
---

## Activación

Úsala al terminar una unidad de trabajo que deba quedar documentada.

## Ejecución

1. Verifica antes de afirmar: fmt, clippy, pruebas o la comprobación propia del cambio; anota lo que no pudiste comprobar.
2. Guarda hechos con `brain_remember`, decisiones con `brain_decision` (rationale y alternativas) y errores resueltos con `brain_correction`. Relaciona páginas con enlaces `[[slug]]` o `related` en frontmatter si aplica, no con tablas.
3. Cierra con `brain_session_summary` (hecho, descubierto, decidido y pendiente) o `brain session summary`.
4. No guardes secretos, tokens ni datos personales.

## Salida

Resumen breve de lo verificado y el siguiente paso concreto.
