# Brain local para DeepSeek Harness

Plugin nativo (bundle Cordis host-only) de [Brain](https://github.com/homelab27/brain) para DeepSeek Harness 0.3.0-rc.4.

Sustituye al hook `SessionStart`/`Stop` del plugin de Claude, que DSH no tiene:

- **Al crear un agente** (`agent/created`): si el proyecto declara `BRAIN_USE: local` en su `AGENTS.md`, ejecuta `brain --brain <slug> context --budget <n>` y llama a `agent.inject(...)` con el contexto. Antes de la primera petición del modelo.
- **Al cerrar el turno** (`agent/turn-stopping`): si hubo trabajo sin escritura en Brain, hace un único `agent.steer(...)` recordando guardar o responder «nada que guardar». No usa transcript.
- **Qué cuenta como escritura**: tools `brain_remember`, `brain_decision`, `brain_discovery`, `brain_correction`, `brain_update`, `brain_session_summary` (con o sin prefijo `mcp__<server>__`), `write`/`edit` dentro de `~/.brain/brains/<slug>/`, `apply_patch` que toque ese directorio, o una llamada shell a `brain remember|decision|discovery|correction|update|session summary`.
- Los subagentes (`origin: subagent`) no reciben inyección propia.

## Requisitos

- DSH 0.3.0-rc.4 (el bundle declara `engines.dsh: ^0.3.0-rc.4`).
- Perfil DSH que incluya el servicio `subprocess` (los perfiles base ya lo traen).
- CLI `brain` en `PATH` (o `binary` en la config).

## Instalación

Desde la página **Plugins** de DSH: añade la carpeta local del plugin. O por CLI:

```bash
dsh plugin --profile desktop add link:/Users/destroyer/Homelab/proyectos/Brain/plugins/dsh-brain-local
```

Después, reinicia la sesión (o abre una nueva) para que se aplique el bundle. La fila se llama `brain-local`.

## Configuración

La fila `brain-local` acepta:

| Campo | Default | Descripción |
|---|---|---|
| `enabled` | `true` | Activa todo el plugin. |
| `budget` | `3000` | Presupuesto de tokens para `brain context --budget`. |
| `timeoutMs` | `15000` | Timeout de la llamada a `brain context`. |
| `reminder` | `true` | Activa el recordatorio de `turn-stopping`. |
| `binary` | `brain` | Binario o ruta de Brain. |
| `slug` | — | Fuerza el slug (si el proyecto ya declara `BRAIN_USE: local`). |
| `brainHome` | `$BRAIN_HOME` o `~/.brain` | Raíz de los cerebros. |

Ejemplo de override en el patch del perfil:

```yaml
- id: brain-local
  config:
    budget: 2500
    reminder: true
```

## Cuándo inyecta

1. Lee el `AGENTS.md` más cercano subiendo desde el `cwd` de la sesión, sin salir de la raíz del workspace (`.git`).
2. Exige `BRAIN_USE: local`; con `remoto`, la plantilla `local | remoto` o sin directiva no hace nada.
3. Slug: `config.slug` → `BRAIN_SLUG` → nombre del workspace.
4. Si falta el binario, falla la ejecución o el contexto viene vacío: avisa y sigue sin inyectar.

## Límites

- Una sola recordada por agente (`reminded` no se resetea).
- Una edición de Brain por otros medios (p. ej. un script dentro de bash que no llame a `brain ...`) puede no detectarse.
- `enabled: false`, project con `BRAIN_USE: remoto`, o agentes `subagent` no hacen nada.

## Desarrollo

Sin dependencias ni build:

```bash
cd plugins/dsh-brain-local
npm test
```
