# Agent Bridge — guía por harness

`brain agents` conecta el servidor MCP de Brain (`brain --brain <slug> mcp`) con cada cliente. Con `--instructions` añade el bloque de reglas a `AGENTS.md`, con `--hooks` instala hooks de sesión y con `--skills` copia las skills nativas de Brain. Todo es opt-in, hace backup y es reversible.

```bash
brain agents detect .
brain agents install <harness> . --brain <slug> --instructions --hooks --skills --dry-run
brain agents install <harness> . --brain <slug> --instructions --hooks --skills
brain agents uninstall <harness> .
```

Aliases: `claude` → `claude-code`, `qwen` → `qwen-code`, `coder` → `qoder`, `deepseek` → `dsh`, `github-copilot` → `copilot`, `gemini` → `gemini-cli`.

| Harness | Configuración MCP | Hooks | Skills | Ámbito | Alias |
|---|---|---|---|---|---|
| `claude-code` | `.mcp.json` | `.claude/settings.json` | `~/.claude/skills` | proyecto | `claude` |
| `cursor` | `.cursor/mcp.json` | — | — | proyecto | — |
| `qwen-code` | `.qwen/settings.json` | `.qwen/settings.json` | `~/.qwen/skills` | proyecto | `qwen` |
| `qoder` | `.qoder/mcp.json` | `.qoder/settings.json` | `~/.agents/skills` | proyecto | `coder` |
| `codex` | `CODEX_HOME/config.toml` | `CODEX_HOME/hooks.json` | `CODEX_HOME/skills` | global | — |
| `opencode` | `opencode.json` | — | — | proyecto | — |
| `copilot` | `.github/mcp.json` | `.github/hooks/brain.json` | `.github/skills` | proyecto | `github-copilot` |
| `pi` | `.pi/mcp.json` | — | — | proyecto | `pi-agent` |
| `dsh` | `DSH_HOME/profiles/<perfil>/cordis.patch.yml` | — | `DSH_HOME/skills` | global | `deepseek` |
| `gemini-cli` | `.gemini/settings.json` | — | — | proyecto | `gemini` |

## Hooks de sesión

`--hooks` escribe dos hooks en el archivo de configuración del harness, sin tocar hooks ajenos:

- `SessionStart`: ejecuta `brain --brain <slug> agents hook start`, que construye un Context Pack de solo lectura (límite 2000 tokens) y lo entrega como contexto adicional: `hookSpecificOutput.additionalContext` en Claude, Qoder y Qwen; `additionalContext` nativo en Copilot.
- `Stop`/`sessionEnd`: ejecuta `brain --brain <slug> agents hook end`, que devuelve un `systemMessage` proponiendo `brain_session_summary` (en Copilot el cierre se resuelve con `brain-cerrar`, porque `sessionEnd` no procesa salida). Nunca escribe conocimiento ni bloquea el cierre.

El comando embebido usa ruta absoluta al binario y al slug; si mueves `brain` o cambias de brain, reinstala. Los hooks se añaden una sola vez (se detectan por el marcador `agents hook start`/`agents hook end`) y `--dry-run` imprime el JSON exacto que se escribiría.

Si un harness no expone hooks estables en su versión, `--hooks` se omite con un aviso en las acciones del instalador.

### Estado de hooks por harness

Verificado el 2026-12-08 contra las versiones instaladas (mecanismo y formato); el disparo real dentro de cada TUI queda pendiente de uso:

| Harness | Inicio | Cierre | Estado |
|---|---|---|---|
| `claude-code` | `hookSpecificOutput.additionalContext` | `systemMessage` con recordatorio | listo |
| `qoder` | `hookSpecificOutput.additionalContext` | `systemMessage` con recordatorio | listo |
| `qwen-code` | `hookSpecificOutput.additionalContext` | `systemMessage` con recordatorio | listo |
| `codex` | `hookSpecificOutput.additionalContext` | `systemMessage` con recordatorio | listo |
| `copilot` | `additionalContext` nativo en `.github/hooks/brain.json` | sin hook: `sessionEnd` no procesa salida | 0.0.372 descarta la salida de `sessionStart`; el formato es el documentado y funcionará al actualizar |
| `dsh` | — | — | sin mecanismo estable en 0.1.1-rc.2 |
| resto | — | — | sin soporte de hooks |

Todos los hooks son solo lectura en Brain: el inicio construye un Context Pack sin registrarlo y el cierre nunca escribe conocimiento.

## Skills nativas

`--skills` instala `brain-retomar` y `brain-cerrar` en el directorio de skills del harness. Si la skill ya existe, no se sobrescribe y se avisa; `uninstall` elimina solo los archivos registrados en `agent-installs.json` y sus directorios vacíos.

## Compatibilidad verificada

Comprobado el 2026-12-08 contra las versiones instaladas en macOS (configuración y eventos disponibles en el binario; la ejecución dentro de cada TUI queda pendiente de confirmar en uso real):

| Harness | Versión | Hooks | Skills |
|---|---|---|---|
| Claude Code | 2.1.339 | sí (`SessionStart`, `Stop`) | sí |
| Qoder | 1.1.106 | sí (`SessionStart`, `Stop`) | sí |
| Qwen Code | 1.0.0-preview.2 | sí (`SessionStart`, `Stop`) | sí |
| Codex | 0.167.0 | sí (`SessionStart`, `Stop`) | sí |
| DeepSeek Harness | 0.1.1-rc.2 | no: sin mecanismo estable en plugins | sí |
| GitHub Copilot CLI | 0.0.372 | sí (`sessionStart`; 0.0.372 descarta su salida, hace falta una versión que consuma `additionalContext`) | sí |

## GitHub Copilot CLI

```bash
brain agents install copilot . --brain brain --instructions --hooks --skills --dry-run
brain agents install copilot . --brain brain --instructions --hooks --skills
```

- MCP: `.github/mcp.json`.
- Hooks: `.github/hooks/brain.json` con `version: 1` y `hooks.sessionStart` (formato nativo de Copilot). El comando usa `agents hook start --format copilot` y devuelve `{"additionalContext": ...}`.
- Skills: `.github/skills/`. Copilot también descubre `~/.copilot/skills`, `~/.claude/skills`, `.claude/skills` y directorios de `skill_directories`, pero Agent Bridge solo escribe y desinstala lo suyo.
- Limitación verificada: en 0.0.372 el binario carga y ejecuta `sessionStart` pero descarta su salida; el contrato instalado (`additionalContext`) es el documentado por GitHub y surtirá efecto en versiones que lo consuman. El cierre de sesión se apoya en la skill `brain-cerrar` y el bloque de `AGENTS.md`.

Escribe `.github/mcp.json` (formato propio de Copilot CLI, que no lee `.vscode/mcp.json`):

```json
{
  "mcpServers": {
    "brain": {
      "type": "local",
      "command": "/Users/TU_USUARIO/.local/bin/brain",
      "args": ["--brain", "brain", "mcp"],
      "tools": ["*"]
    }
  }
}
```

- También acepta `.mcp.json` en la raíz o en directorios intermedios; usamos `.github/mcp.json` para no chocar con Claude Code.
- Copilot carga la configuración de proyecto solo tras confiar en la carpeta; en modo prompt puede requerir `GITHUB_COPILOT_PROMPT_MODE_WORKSPACE_MCP=true`.
- Alternativa global gestionada por Copilot (no por Agent Bridge):
  ```bash
  copilot mcp add brain -- /Users/TU_USUARIO/.local/bin/brain --brain brain mcp
  copilot mcp list
  ```
  Escribe `~/.copilot/mcp-config.json`.
- Desinstalar con Agent Bridge restaura el archivo previo; si instalaste con `copilot mcp add`, usa `copilot mcp remove brain`.

## Codex

Codex solo lee configuración global:

```bash
brain agents install codex . --brain brain --instructions --hooks --skills
```

Destinos: `CODEX_HOME/config.toml` (`[mcp_servers.brain]`), `CODEX_HOME/hooks.json` (`hooks.SessionStart` y `hooks.Stop`) y `CODEX_HOME/skills/`. Verifica con `codex mcp get brain`.

## DeepSeek Harness (dsh)

```bash
brain agents install dsh . --brain brain --instructions --skills
```

Inserta un `@deepseek-ai/dsh-mcp-client` stdio en el perfil `desktop` (`DSH_HOME` o `~/.dsh`). Para otro perfil: `DSH_PROFILE=tui brain agents install dsh ...`. El bloque va delimitado por `# agent-bridge:begin/end`; desinstalar solo elimina ese bloque. `--hooks` se omite con aviso: la versión verificada no expone un mecanismo estable. Las skills van a `DSH_HOME/skills`.

## Pi

```bash
brain agents install pi . --brain brain --instructions
```

Escribe `.pi/mcp.json`; Pi lo lee cuando confías en el proyecto. `AGENTS.md` también se aplica.

## Notas comunes

- `agent-installs.json` registra cada archivo y skill escrito por Brain; la desinstalación restaura los archivos byte a byte o elimina los creados, sin tocar entradas ajenas.
- `brain agents list` distingue soporte (`HOOKS_SOPORTE`, `SKILLS_SOPORTE`) de instalación (`HOOKS_INST`, `SKILLS_INST`); `--json` expone `hooks_supported`, `skills_supported`, `hooks_installed` y `skills_installed`.
- El binario y el slug quedan embebidos: si mueves `brain` o cambias de brain, reinstala.
- La API key de embeddings (`OPENCODE_API_KEY`) debe estar en el entorno del proceso del harness para `mode=vector|hybrid`; el MCP lee el nombre configurado en `[embeddings].api_key_env`.
- `brain agents detect .` muestra destino, existencia, instalación, hooks y skills. Los archivos de configuración locales están en `.gitignore` cuando contienen rutas de máquina.
- Si el harness ya está instalado, `install` se niega: desinstala primero y reinstala con `--hooks`/`--skills`.
- Los hooks no escriben en Brain sin confirmación: el inicio solo construye un Context Pack y el cierre solo recuerda cerrar la sesión.
