# Product

<!-- impeccable:product-schema 1 -->

## Platform

adaptive

## Users

Un único usuario técnico (homelab27) que trabaja en macOS y usa varios agentes (Claude Code, Qoder, Qwen Code, OpenCode, Codex) sobre el mismo conocimiento. Asume conocimiento del producto; no necesita onboarding guiado.

## Product Purpose

Brain es una wiki markdown local-first: memoria, documentación, decisiones y traspasos en repositorios git por cerebro, con CLI, MCP, hook y web finos encima. El éxito es que cualquier agente recupere el conocimiento correcto y que el usuario mantenga el control del dato sin depender de un proveedor ni de una base de datos opaca.

## Positioning

El LLM y el harness son intercambiables y el conocimiento son ficheros markdown legibles por cualquiera. Esa separación es lo que un producto vecino atado a un agente o a una base de datos propia no puede copiar sin renunciar a su modelo.

## Operating Context

- macOS Apple Silicon como entorno principal; Linux y Windows como portabilidad.
- Uso diario desde CLI, terminal, Finder, web local y agentes; MCP opcional para harnesses.
- Repositorios propios, ADRs y documentación técnica como fuentes de verdad.
- Sin IA obligatoria: la wiki, la búsqueda FTS5 y el doctor funcionan sin proveedor externo.

## Capabilities and Constraints

- Versión 2.0.0 markdown-first: fuente de verdad en `~/.brain/brains/<slug>/wiki/`; índice FTS5 derivado y reconstruible; git como historial.
- CLI, MCP STDIO, hook de sesión acotado por presupuesto y web de solo lectura en loopback.
- Exportación de SQLite 1.x con `brain export`; el `brain.db` original se conserva.
- Sin telemetría. Retirados en 2.0.0: TUI, embeddings, LLM/generación, scanner y grafo de código, daemon, doctor/curator/audit, jobs, API REST e instalador multi-harness.

## Brand Commitments

- Nombre: Brain.
- Local-first y sin telemetría obligatoria.
- Interfaz macOS nativa adaptativa, claro/oscuro automático (fijado por el usuario el 2026-12-07).
- Tono sobrio y directo; sin estética de panel de administración.

## Evidence on Hand

`docs/adr/0020-markdown-first.md`, `docs/GUIA.md`, README, `crates/brain-storage/templates/AGENTS.md`, 39 tests Rust y 13 del plugin DSH en verde y CI en Linux/macOS. No inventar métricas, clientes ni testimonios.

## Product Principles

1. El conocimiento es duradero; las herramientas son reemplazables.
2. Lo local es el valor por defecto; la red es una elección explícita.
3. La interfaz desaparece: prioriza encontrar, leer y decidir.
4. Toda acción destructiva es reversible o exige confirmación.
5. La IA propone; el humano verifica.

## Accessibility & Inclusion

Navegación completa por teclado, foco visible, contraste AA, respeto a `prefers-reduced-motion` y textos en español e inglés.
