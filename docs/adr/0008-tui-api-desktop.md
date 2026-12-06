# ADR-008: TUI, API local y escritorio

- Estado: aceptado
- Fecha: 2026-12-06

## Contexto

La fase 5 expone Brain a humanos y automatizaciones locales sin depender de servicios externos.

## Decisión

- TUI con Ratatui y Crossterm: brains, items, detalle, búsqueda BM25 y sesiones con navegación por teclado. La lógica de estado es independiente del terminal y se prueba sin TTY.
- API HTTP local con Axum, versión `/api/v1`, limitada a loopback. Se activa solo con `brain serve`; no hay servicio permanente por defecto.
- Autenticación mediante token Bearer. El token se lee de `BRAIN_API_TOKEN`, `--token` o `~/.brain/api.token` (0600); si no existe se genera. Nunca se sirve fuera de loopback.
- Endpoints: salud, brains, items, búsqueda, sesiones y alta de memoria. CORS permisivo porque la API exige token y solo escucha en loopback.
- IPC local: HTTP en loopback con token como transporte equivalente; un socket Unix queda como extensión futura.
- Escritorio con Tauri 2, React y Vite. Consume la API local, guarda URL y token en el almacén local del webview y muestra brains, búsqueda, listado y detalle.
- `apps/desktop/src-tauri` queda fuera del workspace raíz; CI compila el frontend y verifica el shell Tauri en macOS.

## Consecuencias

- Cualquier automatización local puede usar la API con un token sin exponer datos a la red.
- La TUI y el escritorio comparten el mismo dominio y almacenamiento que la CLI y MCP.
- El token del escritorio aún no usa el llavero del sistema; queda anotado para endurecerlo.
