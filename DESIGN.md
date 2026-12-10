---
world: macOS-native-adaptive
mode: operate
---

# Brain — Sistema visual

## Dirección

Una aplicación macOS de conocimiento: superficies tranquilas, jerarquía tipográfica precisa, materiales del sistema y un único acento azul. Nada de estética de panel de administración ni de terminal disfrazada. La marca aparece en el detalle, no en el ruido.

Dirección fijada por el usuario: macOS nativo adaptativo (claro/oscuro automático).

## Paleta

Variables CSS con `prefers-color-scheme`.

| Rol | Claro | Oscuro |
|---|---|---|
| Fondo | `#f5f5f7` | `#1c1c1e` |
| Superficie | `#ffffff` | `#242426` |
| Sidebar | `rgba(246,246,248,0.82)` | `rgba(32,32,34,0.82)` |
| Texto | `#1d1d1f` | `#f5f5f7` |
| Secundario | `#6e6e73` | `#a1a1a6` |
| Terciario | `#8e8e93` | `#8e8e93` |
| Borde | `rgba(0,0,0,0.10)` | `rgba(255,255,255,0.10)` |
| Acento | `#0a84ff` | `#0a84ff` |
| Acento suave | `rgba(10,132,255,0.12)` | `rgba(10,132,255,0.18)` |
| Peligro | `#d70015` | `#ff6961` |
| Aviso | `#a35200` | `#ffb340` |
| Éxito | `#248a3d` | `#32d74b` |

El azul del sistema es el único acento de acción. El color semántico se usa en badges y avisos, nunca como decoración.

## Tipografía

- Familia: `-apple-system, BlinkMacSystemFont, "SF Pro Text", "Helvetica Neue", sans-serif`.
- Base 13.5px / 1.5; secundario 12px; metadatos 11px; títulos 17-22px, semibold.
- Medida de lectura 68ch máximo; `pre` solo para contenido técnico.
- Números tabulares en métricas y puntuaciones.

## Espaciado y forma

- Escala 4/8/12/16/24/32; grupos ajustados, separación generosa.
- Radios: controles 7px, superficies 12px, ventana nativa.
- Elevación: una sola sombra suave para tarjetas flotantes; el resto con borde de 1px.
- Sin sombras duras, sin halos, sin bordes de un solo lado.

## Layout

- Toolbar 52px: marca, selector de brain, segmentado Conocimiento/Contexto, búsqueda contextual y desconectar.
- Sidebar 220px con navegación y estado local.
- Lista 320px + detalle flexible en conocimiento.
- Context Playground: formulario 300px + resultado flexible.
- Barra de estado inferior 30px con mensajes y atajos.

## Componentes

- Botones 28px, radio 7px; primario azul, secundario superficie con borde, fantasma sin borde.
- Inputs 30px con borde interior y foco azul de 3px suave.
- Segmentado estilo macOS para presupuesto y vistas.
- Badges de 11px con tinte del color semántico, sin mayúsculas forzadas.
- Filas de lista seleccionables con tinte de acento, no tarjetas.
- Detalle: título, slug mono, badges, resumen como bloque tintado con borde completo, contenido a 68ch.
- Context Pack: restricciones primero, avisos y omitidos en `<details>`.

## Estados

- Vacío: icono dibujado, una frase, una acción.
- Cargando: botón deshabilitado + texto; sin spinners decorativos.
- Error: barra de estado o bloque de aviso con problema y recuperación.
- Foco: anillo azul visible; nunca `outline: none` sin sustituto.

## Movimiento

Una entrada suave de 160ms con `opacity` y `translateY(4px)` al cambiar de vista. Respetar `prefers-reduced-motion`.

## Copy

Verbos directos: Conectar, Buscar, Construir pack, Desconectar. Los errores nombran el problema y la salida. Sin emojis ni iconos Unicode; iconos SVG propios con trazo 1.6.

## Anti-patrones

Sin texto degradado, sin glass decorativo, sin tarjetas anidadas, sin métricas hero, sin kicker sobre títulos, sin modo oscuro neón, sin monospace como disfraz.

## Superficie

Modo Operate. La vista principal es conocimiento y el Context Playground. La firma es la jerarquía de Context Pack: restricciones visibles primero, presupuesto explícito y decisiones auditables.

## Apéndice: TUI terminal

La TUI aplica la misma dirección con los medios de un terminal:

| Rol | Oscuro | Claro |
|---|---|---|
| Fondo | `#1c1c1e` | `#f5f5f7` |
| Superficie | `#242426` | `#ffffff` |
| Superficie alterna | `#2c2c2e` | `#ececef` |
| Borde | `#3a3a3c` | `#d1d1d6` |
| Texto | `#f5f5f7` | `#1d1d1f` |
| Secundario | `#a1a1a6` | `#6e6e73` |
| Acento | `#0a84ff` | `#0a84ff` |
| Éxito | `#32d74b` | `#248a3d` |
| Aviso | `#ffb340` | `#a35200` |
| Peligro | `#ff6961` | `#d70015` |
| Información | `#64d2ff` | `#0071a4` |

Reglas:

- Detección automática con preferencia manual (`t` alterna). Sin truecolor, cada color se aproxima al cubo de 256; con `NO_COLOR` o `TERM=dumb` solo se usan modificadores.
- El fondo global se deja en `Reset`; las superficies y acentos se pintan por panel.
- La selección usa una barra `▍` y tinte de acento, nunca solo color.
- La cabecera muestra versión, schema, brain y estado de la base de datos. Las pestañas activas llevan acento y subrayado.
- Los badges de tipo y estado llevan texto además de color.
- El detalle fija título, metadatos, tags, resumen y pestañas; solo el contenido hace scroll.
- Markdown: headings con jerarquía, listas y citas con prefijos tipográficos, tablas alineadas, enlaces subrayados y código con resaltado de sintaxis.
- Sin emojis. Se permiten trazos `─ │ ▍ • ▸` y bullets tipográficos.

