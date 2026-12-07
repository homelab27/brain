# Agent Bridge — guía por harness

`brain agents` conecta el servidor MCP de Brain (`brain --brain <slug> mcp`) con cada cliente y, con `--instructions`, añade el bloque de reglas a `AGENTS.md`. Siempre hace backup y es reversible.

```bash
brain agents detect .
brain agents install <harness> . --brain <slug> --instructions --dry-run
brain agents install <harness> . --brain <slug> --instructions
brain agents uninstall <harness> .
```

Aliases: `claude` → `claude-code`, `qwen` → `qwen-code`, `coder` → `qoder`, `deepseek` → `dsh`, `github-copilot` → `copilot`, `gemini` → `gemini-cli`.

| Harness | Configuración | Ámbito | Alias |
|---|---|---|---|
| `claude-code` | `.mcp.json` | proyecto | `claude` |
| `cursor` | `.cursor/mcp.json` | proyecto | — |
| `qwen-code` | `.qwen/settings.json` | proyecto | `qwen` |
| `qoder` | `.qoder/mcp.json` | proyecto | `coder` |
| `codex` | `CODEX_HOME` o `~/.codex/config.toml` | global | — |
| `opencode` | `opencode.json` | proyecto | — |
| `copilot` | `.github/mcp.json` | proyecto | `github-copilot` |
| `pi` | `.pi/mcp.json` | proyecto | `pi-agent` |
| `dsh` | `DSH_HOME` o `~/.dsh/profiles/<perfil>/cordis.patch.yml` | global | `deepseek` |
| `gemini-cli` | `.gemini/settings.json` | proyecto | `gemini` |

## GitHub Copilot CLI

Soporte implementado; **no se instala automáticamente**.

```bash
brain agents install copilot . --brain brain --instructions --dry-run
brain agents install copilot . --brain brain --instructions
```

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
brain agents install codex . --brain brain --instructions
```

Destino: `CODEX_HOME/config.toml` o `~/.codex/config.toml` (`[mcp_servers.brain]`). Verifica con `codex mcp get brain`.

## DeepSeek Harness (dsh)

```bash
brain agents install dsh . --brain brain --instructions
```

Inserta un `@deepseek-ai/dsh-mcp-client` stdio en el perfil `desktop` (`DSH_HOME` o `~/.dsh`). Para otro perfil: `DSH_PROFILE=tui brain agents install dsh ...`. El bloque va delimitado por `# agent-bridge:begin/end`; desinstalar solo elimina ese bloque.

## Pi

```bash
brain agents install pi . --brain brain --instructions
```

Escribe `.pi/mcp.json`; Pi lo lee cuando confías en el proyecto. `AGENTS.md` también se aplica.

## Notas comunes

- El binario y el slug quedan embebidos: si mueves `brain` o cambias de brain, reinstala.
- La API key de embeddings (`OPENCODE_API_KEY`) debe estar en el entorno del proceso del harness para `mode=vector|hybrid`; el MCP lee el nombre configurado en `[embeddings].api_key_env`.
- `brain agents detect .` muestra destino, existencia e instalación. Los archivos de configuración locales están en `.gitignore` cuando contienen rutas de máquina.
