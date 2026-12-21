# Brain local para DeepSeek Harness

Plugin nativo host-only de Brain para DSH 0.3.0-rc.4. Porta al harness lo que el plugin de Claude hace con `SessionStart`/`Stop`, sin depender de transcripts.

## Qué hace

- **Contexto al iniciar**: en `agent/created`, si el `AGENTS.md` más cercano declara `BRAIN_USE: local`, ejecuta `brain --brain <slug> context --budget <n>` y llama a `agent.inject(...)` antes de la primera petición.
- **Recordatorio de cierre**: en `agent/turn-stopping`, si hubo trabajo sin escritura en Brain, hace un único `agent.steer(...)`: guarda o responde «nada que guardar».
- **Detección de escritura**: tools `brain_*` de escritura, `write`/`edit`/`apply_patch` sobre `~/.brain/brains/<slug>/` y comandos `brain` de escritura por shell.
- No inyecta en subagentes.

## Configuración

`enabled` (`true`), `budget` (`3000`), `timeoutMs` (`15000`), `reminder` (`true`), `binary` (`brain`), `slug` (opcional), `brainHome` (`$BRAIN_HOME`/`~/.brain`).

## Límites

- Un solo recordatorio por agente.
- No detecta escrituras de Brain hechas por scripts que no llamen a `brain`.
- Sin `BRAIN_USE: local` no se activa.
