# Product

<!-- impeccable:product-schema 1 -->

## Platform

adaptive

## Users

Un único usuario técnico (homelab27) que trabaja en macOS y usa varios agentes (Claude Code, Qoder, Qwen Code, OpenCode, Codex) sobre el mismo conocimiento. Asume conocimiento del producto; no necesita onboarding guiado.

## Product Purpose

Brain es una infraestructura de conocimiento local-first: memoria, documentación, decisiones, grafo de código y contexto acotado para agentes. El éxito es que cualquier agente recupere el conocimiento correcto y que el usuario mantenga el control del dato sin depender de un proveedor.

## Positioning

El LLM y el harness son intercambiables; el conocimiento permanece en SQLite bajo control del usuario. Esa separación es lo que un producto vecino atado a un agente no puede copiar sin renunciar a su modelo.

## Operating Context

- macOS Apple Silicon como entorno principal; Linux y Windows como portabilidad.
- Uso diario desde Finder/Spotlight como aplicación, además de CLI, TUI, API local y MCP.
- Repositorios propios, ADRs y documentación técnica como fuentes de verdad.
- IA y embeddings opcionales; BM25 y grafos siempre operativos.

## Capabilities and Constraints

- Fases 0-14 implementadas y probadas; 88 tests automatizados.
- SQLite local, FTS5/BM25, grafo de conocimiento y código, Context Packs, Doctor/Curator.
- API solo en loopback con token; sin telemetría.
- La UI de escritorio consume la API local y convive con una vista de conocimiento y un Context Playground.
- Suposición registrada: el rediseño no añade funciones nuevas, solo interfaz y empaquetado.

## Brand Commitments

- Nombre: Brain.
- Local-first y sin telemetría obligatoria.
- Interfaz macOS nativa adaptativa, claro/oscuro automático (fijado por el usuario el 2026-12-07).
- Tono sobrio y directo; sin estética de panel de administración.

## Evidence on Hand

`docs/Brain-Prompt-Maestro.md`, 18 ADRs en `docs/adr/`, README, guía `docs/USO.md`, 88 tests y CI en verde. No inventar métricas, clientes ni testimonios.

## Product Principles

1. El conocimiento es duradero; las herramientas son reemplazables.
2. Lo local es el valor por defecto; la red es una elección explícita.
3. La interfaz desaparece: prioriza encontrar, leer y decidir.
4. Toda acción destructiva es reversible o exige confirmación.
5. La IA propone; el humano verifica.

## Accessibility & Inclusion

Navegación completa por teclado, foco visible, contraste AA, respeto a `prefers-reduced-motion` y textos en español e inglés.
