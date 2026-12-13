# Brain para Claude

Plugin de [Brain](https://github.com/homelab27/brain) para Claude Code y Claude Desktop. Aporta:

- Servidor MCP `brain` (STDIO) con las herramientas de memoria, búsqueda, wiki y sesiones.
- Hooks `SessionStart` y `Stop`: cargan el contexto del Brain al empezar y recuerdan cerrar la sesión.
- Skills `brain-retomar` y `brain-cerrar`.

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

Los skills y las skills/MCP local funcionan en Claude Code y en Desktop/Cowork local; las sesiones cloud de claude.ai no ejecutan MCP por STDIO.

## Binario de Brain

`scripts/brain.sh` resuelve el binario en este orden:

1. `BRAIN_BIN` (ruta explícita).
2. `brain` en `PATH`.
3. `~/.local/bin/brain`.
4. Binario descargado en `${CLAUDE_PLUGIN_DATA}/bin/brain-<version>`.
5. Descarga del asset `brain-v<version>-aarch64-apple-darwin.tar.gz` o `x86_64-apple-darwin`, verificada con `SHA256SUMS.txt`.

La descarga usa `gh` si está disponible; si no, `curl` con `GITHUB_TOKEN` (o `GH_TOKEN`). Para fijar otro Brain por defecto: `BRAIN_BRAIN=<slug>`.

## Actualizar

```bash
claude plugin marketplace update homelab27
claude plugin update brain@homelab27
```

En Desktop, actualiza desde la ficha del marketplace. El auto-update de marketplaces de terceros está desactivado por defecto; actívalo en `/plugin` o en la UI de plugins.

## Convivencia con `brain agents install claude`

`brain agents install claude ... --hooks --skills` sigue disponible como vía manual. No uses ambas cosas a la vez: duplicarías hooks y skills en la misma sesión.
