# Brain para Claude

Plugin de [Brain](https://github.com/homelab27/brain) para Claude Code y Claude Desktop. Aporta:

- Skills CLI-first `brain`, `brain-retomar` y `brain-cerrar` (vía principal en Claude Code).
- Hook `SessionStart` que inyecta contexto acotado por presupuesto (índice, log reciente y última sesión) y hook `Stop` que bloquea una vez la salida si la sesión fue sustancial y no hubo escritura en Brain, pidiendo guardar o responder «nada que guardar».

La versión del plugin sigue la versión de Brain; cada release publica binarios nuevos.

## Instalación en Claude Code

```bash
claude plugin marketplace add homelab27/brain
claude plugin install brain@homelab27 --scope user
```

O desde la CLI interactiva: `/plugin marketplace add homelab27/brain` y `/plugin install brain@homelab27`.

## Instalación en Claude Desktop

1. `Customize > Plugins > Add > Add marketplace`.
2. Indica `homelab27/brain` (repo privado: conecta la GitHub App de Claude con acceso al repo).
3. Instala el plugin `brain`.

En Claude Code se usan las skills + CLI (`brain` en PATH o `~/.local/bin/brain`); el plugin no carga MCP. Claude Desktop no tiene shell: configura el MCP manual global (sección 8.4 de `docs/GUIA.md`). Las sesiones cloud de claude.ai no ejecutan MCP por STDIO.

## Binario de Brain

`scripts/brain.sh` resuelve el binario en este orden:

1. `BRAIN_BIN` (ruta explícita).
2. `brain` en `PATH`.
3. `~/.local/bin/brain`.
4. Binario descargado en `${CLAUDE_PLUGIN_DATA}/bin/brain-<version>`.
5. Descarga del asset `brain-v<version>-aarch64-apple-darwin.tar.gz` o `x86_64-apple-darwin`, verificada con `SHA256SUMS.txt`.

La descarga usa `gh` si está disponible; si no, `curl` con `GITHUB_TOKEN` (o `GH_TOKEN`). Para fijar otro cerebro por defecto: `BRAIN_BRAIN=<slug>`.

## Actualizar

```bash
claude plugin marketplace update homelab27
claude plugin update brain@homelab27
```

En Desktop, actualiza desde la ficha del marketplace. El auto-update de marketplaces de terceros está desactivado por defecto; actívalo en `/plugin` o en la UI de plugins.

## Skills sin plugin

```bash
brain skills install --scope user --agent all
brain skills install --scope project
```

`--scope` elige usuario o proyecto; `--agent` limita a `claude`, `codex`, `qwen`, `dsh`, `opencode`, `qoder`, `copilot` o `all`.

## Uso directo sin plugin

Los cerebros son repositorios markdown normales: cualquier agente puede leer `wiki/index.md` y las páginas con sus herramientas de ficheros. El CLI (`brain search`, `brain context`, `brain doctor`) es la vía principal y el MCP es fallback para clientes sin shell.
