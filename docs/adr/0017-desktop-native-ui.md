# ADR-017: Interfaz de escritorio macOS nativa y bundle .app

- Estado: reemplazado (2026-12-13). El escritorio se retiró en v1.0.0; Brain queda como CLI, TUI, API y MCP (issue #2).
- Fecha: 2026-12-07

## Contexto

La primera UI del escritorio era funcional pero oscura y con aspecto de panel de administración. Además, el binario suelto se lanzaba desde terminal y no se comportaba como una aplicación de macOS.

## Decisión

- Dirección visual fijada por el usuario: macOS nativo adaptativo, con claro/oscuro automático, tipografía del sistema, materiales translúcidos y un único acento azul.
- Layout de aplicación: sidebar de navegación, toolbar con búsqueda y Context Playground, lista y detalle de conocimiento, barra de estado.
- Se mantienen las funciones existentes: conexión con la API local, búsqueda, detalle y Context Packs.
- El contenido se renderiza como Markdown (GFM) con resaltado de sintaxis, números de línea y conmutador Render/Fuente.
- Icono de aplicación con marca de red en azul profundo, generado en todos los tamaños de macOS y Windows.
- Bundle Tauri activo (`bundle.active = true`) con iconos completos generados, categoría Productividad y ventana 1280×820.
- La app se distribuye como `Brain.app`; se instala en `/Applications` y se abre desde Finder/Spotlight, sin terminal.

## Consecuencias

- La experiencia se percibe como una app de macOS, no como una web en una ventana.
- El bundle no está firmado ni notarizado; distribución a terceros requeriría firma.
- No hay cambios de comportamiento ni de contratos de API; 54 tests siguen en verde.
