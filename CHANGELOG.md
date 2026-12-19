# Changelog

Historial de versiones. Las release publicadas corresponden a las etiquetas `v*` del repositorio; el registro completo de fases previas a la 1.1.0 vive en el historial de Git y en `docs/adr/`.

## 1.7.0

- `brain web` abre automáticamente la web en el navegador por defecto (`open`/`cmd start`/`xdg-open`).
- Si el puerto está ocupado por otra sesión previa de `brain web`, el proceso anterior se detiene y el servidor arranca de nuevo; si lo ocupa otro proceso, se avisa del conflicto sin matarlo.

## 1.6.0

- Auto-relación best-effort al guardar (`remember`, `decision`, `discovery`, `correction`) en MCP, API y CLI: guarda el embedding del item nuevo, crea relación `related_to` (`origin=curator`) por similitud alta o etiqueta compartida y propuesta Curator para similitud intermedia. Config `[auto_relate]` opt-in (`enabled = false` por defecto); sin embeddings configurados, sin perfil o con el proveedor caído la relación se crea por etiquetas compartidas.
- Backfill `brain auto-relate backfill` para relacionar items ya guardados: usa embeddings actualizados si existen y, si no, etiquetas compartidas; idempotente y con dedupe de relaciones y propuestas.
- Instrucciones de agentes: relacionar tras guardar con `brain_relate` usando el tipo semántico correcto.
- `brain-embeddings`: `embed_texts_with_timeout` para acotar la latencia de la auto-relación.

## 1.5.0

- Brain Web: cabecera con botones de icono (buscador, ayuda y tema con luna/sol según el estado), cierre de modales con icono «X» y modal más ancho en escritorio.
- Release: el workflow y `scripts/release-local.sh` compilan macOS arm64/x64, Linux x86_64 y Windows x86_64; paquetes `.tar.gz` (`.zip` en Windows) con checksums verificados antes de publicar.

## 1.4.2

- Añade favicon de cerebro a Brain Web, servido en `/favicon.svg` y referenciado en la página de búsqueda y en la ayuda.

## 1.4.1

- Corrige el plugin: `.gitignore` excluía `plugins/brain/.mcp.json`, así que no se registraba el servidor MCP. Se añade la negación y se publica la 1.4.1.

## 1.4.0

- Marketplace de Claude en el propio repo y plugin `brain` con MCP, hooks de sesión y skills.
- `scripts/brain.sh` resuelve o descarga el binario de la release según plataforma y verifica `SHA256SUMS`.
- `scripts/release-local.sh` comprueba que la versión del plugin coincide con `Cargo.toml` y valida con `claude plugin validate`.

## 1.3.1

- Release de cierre de versión sin cambios funcionales: publica el estado de `main` tras la 1.3.0.

## 1.3.0

- Ayuda integrada en Brain Web con índice, inicio rápido, guía de uso y ejemplos copiables.
- Referencia del CLI generada por el binario, con filtro de comandos y subcomandos.

## 1.2.1

- Esquinas redondeadas en las tarjetas, paneles, controles y detalle de Brain Web.

## 1.2.0

- Catálogo completo por brain, agrupado por tipo, con filtro y acceso al detalle de cada registro.
- Pie de página con Destroyer, el año actual y la versión de Brain.

## 1.1.0

- Buscador web local de solo lectura con `brain web`. Permite seleccionar un brain activo, buscar por texto, filtrar por tipo y abrir el contenido de cada resultado.
- Tema neobrutalista inspirado en GitManual, con modo claro y oscuro y fuentes integradas.
- La web funciona sin token. La API de integraciones conserva la autenticación Bearer.
