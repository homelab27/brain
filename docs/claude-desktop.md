# Brain en Claude Desktop: un servidor MCP, cerebro por Project

Claude Desktop configura los servidores MCP locales por usuario en un único fichero:

```
~/Library/Application Support/Claude/claude_desktop_config.json
```

Los Projects de Claude Desktop no tienen `mcpServers` propio ni pasan el directorio del proyecto al servidor MCP. Para que cada Project use su cerebro sin duplicar servidores, se configura una sola entrada `brain` en modo `--no-default-brain`: ignora `--brain` y `default_brain`, y exige el argumento `brain` (slug) en cada herramienta.

## Configuración global

Añade la entrada `brain` dentro de `mcpServers` (sin borrar los demás servidores):

```json
{
  "mcpServers": {
    "brain": {
      "command": "/ruta/absoluta/a/brain",
      "args": ["mcp", "--no-default-brain"]
    }
  }
}
```

Usa la ruta absoluta del binario 2.x. Cierra y reabre Claude Desktop tras guardar; o edítalo desde Settings → Developer → Edit Config.

## Instrucciones de cada Project

En las instrucciones del Project (Project instructions) declara su cerebro:

```text
BRAIN_SLUG: homelab-27
Usa las herramientas brain_* del servidor MCP brain.
En cada llamada pasa el argumento brain: "homelab-27".
La fuente de verdad son los ficheros markdown del cerebro; brain_context
devuelve su índice, log reciente y última sesión.
```

Cambia el slug por el que exista en `~/.brain/brains/<slug>/` (`brain list`). Si una llamada omite `brain`, Brain responde con error `indica el cerebro en el argumento brain (slug)...`; nunca cae en otro cerebro.

## Alternativa

Si prefieres no depender de que el modelo pase `brain` en cada llamada, declara un servidor por cerebro con nombre distinto (`brain-homelab-27` con `args: ["--brain", "homelab-27", "mcp"]`) y pide en cada Project que use solo el suyo. Coste: un proceso MCP por cerebro y todas las tools duplicadas en el selector.
