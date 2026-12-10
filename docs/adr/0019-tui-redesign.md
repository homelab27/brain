# ADR-0019: rediseño de la TUI

- Estado: aceptado
- Fecha: 2026-12-10
- Versión: 0.17.0

## Contexto

La TUI nació como un único fichero con vistas planas, colores inline y detalle en texto plano. Con el crecimiento de Brain, el CLI ofrece muchas más capacidades que la TUI y el contenido Markdown se lee sin jerarquía visual. El usuario pidió una experiencia profesional, con versión visible, más operaciones, tema claro/oscuro y resaltado de Markdown.

## Decisiones

### Búsqueda como pantalla principal

La TUI abre en un prompt de búsqueda centrado, inspirado en las herramientas de búsqueda de terminal: título, input redondeado con acento, filtros y atajos. Al pulsar `Enter` se muestra una tabla de resultados a ancho completo; `Enter` sobre un resultado abre el detalle en un popup. El conocimiento navegable, las sesiones y la salud quedan como secciones secundarias (`1`, `3`, `4`). Escribir siempre funciona porque el prompt arranca enfocado y cualquier acceso al buscador lo vuelve a enfocar.

### Módulos y estado separado

`brain-tui` se divide en `app`, `event`, `keymap`, `markdown`, `theme`, `views`, `worker` y `widgets` (estos dos últimos agrupados en `views` y utilidades cuando el alcance es pequeño). `App` no posee `Storage`: envía `Cmd` y recibe `AppEvent`. Esto permite probar el reducer y el render sin base de datos.

### Worker dedicado

Un hilo posee la conexión SQLite y ejecuta todas las operaciones. La UI usa `event::poll` con timeout de 33 ms, drena eventos con `try_recv` y nunca bloquea en disco. Cada petición lleva una generación para descartar resultados obsoletos.

### Tema semántico con degradación

La paleta sigue `DESIGN.md` con roles (`surface`, `text`, `accent`, `success`, `warning`, `danger`, `info`) y variantes clara/oscura. `ThemePreference::{Auto, Dark, Light}` permite alternar con `t`. La detección automática usa `BRAIN_TUI_THEME`, `COLORFGBG` y un fallback oscuro. La salida degrada de truecolor a 256 colores y a monocromo con `NO_COLOR` o `TERM=dumb`. El fondo global se deja en `Reset` para no teñir la terminal.

### Markdown propio sobre pulldown-cmark

`pulldown-cmark` aporta CommonMark y extensiones GFM (tablas, task lists, footnotes, tachado). Se transforma a un AST propio y se renderiza con `ratatui`, con wrap manual mediante `unicode-width`. Los bloques de código se resaltan con `syntect` (`default-fancy`, sin Oniguruma) usando temas alineados con la paleta. Límites: 1 MiB por documento y 2.000 líneas por bloque.

### Contenido no confiable

Todo el Markdown se sanea antes de renderizar: se eliminan `ESC`, controles C0, `\r` y controles bidi. Nunca se ejecutan secuencias de terminal provenientes del contenido de Brain.

### Registro único de acciones

`keymap.rs` define las acciones, sus atajos, categoría y si escriben. La ayuda y la paleta de comandos se generan desde ese registro. `--read-only` filtra las acciones de escritura tanto en el reducer como en la paleta.

### Escritura segura

La primera entrega incluye crear memoria/decisión/discovery/corrección, editar título/resumen/contenido, añadir o quitar etiquetas y archivar con confirmación. Toda edición envía `expected_revision`; un conflicto se presenta como error recuperable. El borrado queda fuera de la TUI.

## Consecuencias

- La TUI gana peso binario por `syntect`; se medirá con `cargo bloat` y existe la puerta de moverlo tras una feature si supera el umbral acordado.
- Más módulos que mantener, pero con tests puros de estado, parser y render.
- La búsqueda vectorial/híbrida y las operaciones no interactivas (`serve`, `mcp`, backups, migraciones) siguen en el CLI; la paleta puede mostrar su comando copiable.
- El escritorio Tauri no cambia: su render Markdown sigue siendo React.
