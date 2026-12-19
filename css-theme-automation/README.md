# `global.css` — guía de uso

Sistema de diseño de **gitmanual** en una sola hoja de estilos: landing, catálogo de manuales, página de manual, Deep Inspection, Pro, diálogos y chat.

- Sin framework, sin build y sin JavaScript propio: `global.css` solo pinta. Los estados y los overlays los controla tu app.
- Tema claro único (`color-scheme: light`). No hay modo oscuro.
- Demo interactiva de referencia: [`index.html`](./index.html) · capturas: [`preview-desktop.png`](./preview-desktop.png), [`preview-gallery.png`](./preview-gallery.png), [`preview-mobile.png`](./preview-mobile.png).

## 1. Arranque rápido

### 1.1 Enlaza la hoja

```html
<link rel="stylesheet" href="./global.css">
```

### 1.2 Define las tres fuentes (obligatorio)

`global.css` **no carga fuentes**. Los tokens `--display`, `--sans` y `--mono` empiezan por `var(--font-display)`, `var(--font-sans)` y `var(--font-mono)`; si no defines esas tres variables, pierdes la tipografía del sistema. Hazlo antes o después de enlazar el CSS:

```html
<link rel="preconnect" href="https://fonts.googleapis.com">
<link rel="preconnect" href="https://fonts.gstatic.com" crossorigin>
<link
  href="https://fonts.googleapis.com/css2?family=Archivo:wght@500;600;700;800;900&family=IBM+Plex+Mono:wght@400;500;600;700&display=swap"
  rel="stylesheet">

<style>
  :root {
    --font-display: "Archivo";
    --font-sans: "Archivo";
    --font-mono: "IBM Plex Mono";
  }
</style>
```

La demo usa `Archivo` para display y texto, e `IBM Plex Mono` para monoespaciada. En una app con `next/font` basta con exponer esas variables en `:root`. Si las fuentes no cargan, el CSS cae a `ui-sans-serif` / `ui-monospace` mientras las variables tengan un nombre válido.

### 1.3 Esqueleto de página

```html
<body>
  <a class="skip" href="#main">Saltar al contenido</a>

  <header class="nav">
    <div class="wrap nav-inner"><!-- logo, buscador, enlaces --></div>
  </header>

  <main id="main">
    <!-- secciones .wrap -->
  </main>

  <footer class="footer">
    <div class="wrap"><!-- .footer-grid, .footer-base --></div>
  </footer>
</body>
```

- `.wrap` centra con `max-width: 1180px` y `padding: 0 24px`. No hay utilidades de grid ni de espaciado: los layouts se piden con la clase del componente.
- `html { scroll-padding-top: 80px }` deja hueco para la nav sticky al saltar a un ancla.
- `:focus-visible` ya tiene anillo naranja global.
- `prefers-reduced-motion` desactiva animaciones y transiciones (regla global al final del CSS).

## 2. Tokens

### 2.1 Color

| Variable | Valor | Uso típico |
|---|---|---|
| `--paper` | `#f2f3f5` | Fondo de página |
| `--sheet` | `#ffffff` | Tarjetas, paneles, diálogos |
| `--ink` | `#15161a` | Texto, bordes, sombras |
| `--pencil` | `#5f6470` | Texto secundario |
| `--line` | `#dfe2e8` | Bordes suaves |
| `--line-strong` | `#c4c9d2` | Bordes y discontinuas marcadas |
| `--wrench` | `#ff6b2c` | Acento principal, botón primario, foco |
| `--wrench-2` | `#e0561c` | Acento oscuro, enlaces de acción |
| `--yes` | `#2fd394` | Éxito / funciona |
| `--maybe` | `#ffc53d` | Aviso / funciona con matices |
| `--no` | `#ff5a5f` | Error / no funciona |
| `--sky` | `#a9d8ff` | Información / alternativa |
| `--steel` | `#7d879b` | Mejora, neutro (no es estado) |
| `--steel-soft` | `#dde2ec` | Fondo suave de mejora |
| `--code` | `#15161a` | Fondo de bloques de código |

A estos se suman `--hard` (`3px 3px 0 var(--ink)`), `--ease`, `--drawer` (`420px`), `--ui` y las fuentes `--display`, `--sans`, `--mono`.

### 2.2 Tipografía y tamaño

| Token | Valor | Clase asociada |
|---|---|---|
| `--fs-label` | `11px` | Etiquetas mono en mayúsculas |
| `--fs-meta` | `12.5px` | Metadatos |
| `--fs-small` | `14px` | Texto pequeño |
| `--fs-body` | `15px` | Cuerpo |
| `--fs-title` | `17px` | Títulos de tarjeta |
| `--fs-lead` | `18px` | Entradilla `.lead` |
| `--fs-h3` | `20px` | Título de sección |
| `--fs-h2` | `24px` | Título grande de sección |

```html
<p class="eyebrow">Etiqueta superior</p>
<h1 class="display">Titular enorme</h1>      <!-- clamp(42px, 5.6vw, 76px), 800 -->
<h2 class="display-md">Titular medio</h2>   <!-- clamp(30px, 4.2vw, 48px), 800 -->
<p class="lead">Entradilla, máximo 52ch y color pencil.</p>
<p class="note">Nota secundaria.</p>
<p class="mono">texto monoespaciado</p>
```

Otras utilidades sueltas: `.empty` (texto atenuado), `.muted`, `.num` (cifras mono), `.count` (contador en píldora), `.sr-only` (solo lectores de pantalla), `.skip` (enlace de salto), `.link` (botón/enlace de texto naranja), `.open-link`.

## 3. Navegación

```html
<div class="launch">
  <span>Nuevo: <b>Deep Inspection</b>.</span>
  <a href="/inspection/">Ver informe →</a>
  <button class="launch-x" type="button" aria-label="Cerrar aviso">×</button>
</div>

<header class="nav">
  <div class="wrap nav-inner">
    <a class="wordmark" href="/">gitmanual</a>

    <form class="nav-search" role="search">
      <input type="search" placeholder="Buscar un repo: owner/name" aria-label="Buscar">
      <kbd>/</kbd>
    </form>

    <nav class="nav-links" aria-label="Principal">
      <a href="/" aria-current="page">Inicio</a>
      <a href="/manuals/"><span class="nav-full">Manuales</span><span class="nav-short">Repos</span></a>
      <a class="nav-pro" href="/pro/">Pro</a>
      <a class="nav-ext" href="/developers/">Developers</a>

      <a class="nav-gh" href="https://github.com/…">
        <span class="nav-gh-label">Star</span>
        <span class="nav-stars">★ 4.2k</span>
      </a>

      <details class="account">
        <summary aria-label="Tu cuenta"><img src="/avatar.png" alt=""></summary>
        <div class="account-list">
          <p class="account-who"><b>destroyer</b> <span class="account-pro">Pro</span></p>
          <a href="/profile/saved/">Mis repos guardados</a>
          <a href="/pro/">Plan y facturación</a>
          <button class="account-out" type="button">Cerrar sesión</button>
        </div>
      </details>
    </nav>
  </div>
</header>
```

Patrones que aplica el CSS:

- `.nav` es sticky (`top: 0`, `z-index: 20`) con fondo translúcido y `backdrop-filter`.
- El enlace activo se marca con `aria-current="page"` (fondo blanco y borde interior).
- `.nav-pro` añade el punto naranja con `::after`. `.nav-pro-have` quita el punto y colorea el icono (para quien ya es Pro).
- `.nav-ext` lleva separador vertical y se oculta en móvil.
- `.nav-search` se oculta por debajo de 960px; `kbd` desaparece al enfocar el input. `.nav-search.bad` pinta el borde rojo.
- `.nav-full` / `.nav-short` intercambian la etiqueta larga/corta por debajo de 560px.
- `.nav-gh` es el botón partido de GitHub: label + contador. Es el icono SVG lo que se mete dentro de `.nav-gh-label`.
- `.account` es un `<details>` dentro de `.nav-links`; `.account summary` pinta el avatar circular. `.account-list` es el desplegable.
- `.launch` es la franja negra superior. El botón `.launch-x` no cierra nada por sí solo: elimina el nodo (o la clase) con JS.

## 4. Hero, landing y diagrama

```html
<section class="hero">
  <div class="wrap hero-grid">
    <div>
      <p class="eyebrow">Manuales de instalación · open source</p>
      <h1 class="display">Instala cualquier repo. <span class="assembly">Sin sustos.</span></h1>
      <p class="lead">El veredicto antes de empezar y los pasos exactos.</p>

      <form class="addr addr-lg">
        <label class="addr-bar">
          <span class="addr-host"><b>git</b>manual.dev/</span>
          <input type="text" placeholder="owner/repo" aria-label="Repositorio">
        </label>
        <button class="btn btn-go" type="submit">Abrir manual →</button>
      </form>

      <p class="try">Prueba: <a href="/supabase/supabase/">supabase/supabase</a></p>
      <p class="trick">Antes: <s>leer 40 READMEs</s> · Ahora: <b>un manual</b></p>
    </div>

    <div class="manual">
      <div class="manual-top"><span>gitmanual / supabase</span><span><span class="dot yes"></span> Verificado</span></div>
      <div class="explode">
        <ul class="parts-float">
          <li style="left:16%; top:0; --i:0"><b>Docker</b><small>1 pieza</small></li>
        </ul>
        <svg class="box">…</svg>
        <span class="sticker sticker-yes">Funciona<small>en 4 pasos</small></span>
      </div>
      <div class="manual-foot"><span>4 pasos · 12 min</span><a class="open-link" href="#">Abrir manual →</a></div>
    </div>
  </div>
</section>
```

Notas del diagrama:

- `.manual` es la "hoja" con puntos; `.manual-top` y `.manual-foot` son sus barras.
- `.explode` fija la altura del dibujo (380px; 340px en móvil). El SVG de la caja va con `class="box"`; las solapas, con `.flap` / `.flap-back` / `.flap-front`.
- `.parts-float` es una lista absoluta: cada `<li>` necesita `left`, `top` y `--i` (retardo de animación). En móvil se oculta `<small>`.
- `.sticker` va posicionado abajo a la derecha. Variantes: `sticker-yes`, `sticker-maybe` (cuadrado redondeado) y `sticker-no`.
- `.assembly` es el título con relleno naranja y contorno de tinta.
- `.addr` se usa también fuera del hero: `addr-lg` para el hero, `addr-sm` para variantes compactas. `.addr-bar` es el campo con sombra dura; `.addr-host` muestra el host. En móvil el host se oculta. `.addr-error` va dentro del formulario (ocupa toda la fila).
- `.try` son enlaces-píldora de ejemplo; `.trick` es la línea con tachado y acento.

### Banda de tres pasos

```html
<section class="band">
  <div class="wrap">
    <h2 class="display-md">Del repo a “funciona” en tres hojas.</h2>
    <ol class="pages">
      <li class="page">
        <span class="page-n">01</span>
        <svg class="art" viewBox="0 0 160 96">…</svg>
        <h3>Pega la URL</h3>
        <p>Texto de apoyo.</p>
      </li>
    </ol>
  </div>
</section>
```

`.band` es la sección negra; `.pages` es la rejilla de tres `.page` (se apilan en móvil). `.page-n` es el número naranja gigante. `.art` / `.art-t` estilan los SVG ilustrativos.

### Buscador de repos en la landing

`.filters` define una rejilla de 5 columnas: búsqueda (`.filter-q`, con lupa dibujada en el fondo) + 4 `<select>`/inputs. Cada campo es `.filter` con `.filter-label`. `.filter-q` ocupa toda la fila en <=960px y la rejilla pasa a 2 columnas. Los selects ya llevan flecha SVG propia.

## 5. Botones, enlaces y grupos

```html
<button class="btn btn-go" type="button">Empezar gratis</button>
<button class="btn" type="button">Ver demo</button>
<button class="btn btn-sm" type="button">Pequeño</button>
<button class="btn" type="button" disabled>Deshabilitado</button>
<button class="btn done" type="button">✓ Copiado</button>
<button class="btn" type="button"><span class="spinner" aria-hidden="true"></span> Instalando</button>
<a class="btn" href="/pro/">Enlace con forma de botón</a>
<button class="link" type="button">Enlace de texto</button>
```

| Clase | Efecto |
|---|---|
| `.btn` | Botón secundario blanco, borde tinta y sombra dura al hover |
| `.btn-go` | Variante primaria naranja (`--wrench`) |
| `.btn-sm` | Tamaño compacto |
| `.btn.done` / `.copy.done` | Estado completado verde |
| `.spinner` | Rueda de carga; hereda `currentColor` |
| `.star-btn` | Variante amarilla para pedir estrella |
| `.link` | Enlace/botón subrayado naranja, sin caja |

Grupos de selección:

```html
<div class="seg" role="group" aria-label="Sistema">
  <button type="button" class="on">macOS</button>
  <button type="button">Linux</button>
</div>

<div class="view-switch" role="group" aria-label="Vista">
  <button type="button" aria-current="page">Todos <span class="count">128</span></button>
  <button type="button">Rising <span class="count">12</span></button>
</div>

<div class="picker" role="group" aria-label="Dificultad">
  <button type="button" class="on">Todas</button>
</div>

<div class="dl-systems" role="group" aria-label="Sistema">
  <button type="button" class="on">macOS</button>
</div>

<div class="pro-toggle" role="group" aria-label="Periodo">
  <button type="button" class="on" data-period="monthly">Mensual</button>
  <button type="button" data-period="annual">Anual <small>−20%</small></button>
</div>
```

**Ojo con los estados:** `.seg`, `.picker`, `.dl-systems` y `.pro-toggle` usan la clase `.on` en el botón activo. `.view-switch` usa `aria-current="page"`. El JS del proyecto solo tiene que mover la clase/atributo; el CSS no lo hace. `.pro-toggle` no actualiza precios: la demo lo hace a mano con `data-monthly` / `data-annual`.

`.tabs` es otra cosa: pestañas con borde inferior y pestaña activa `button.on` + `aria-selected`. El contenido de cada panel se muestra/oculta con `hidden` desde JS.

## 6. Catálogo de manuales

### Tarjeta de repo

```html
<ul class="shelf-grid">
  <li>
    <a class="shelf-card" href="/supabase/supabase/">
      <div class="shelf-top">
        <span class="shelf-owner">supabase / supabase</span>
        <span class="shelf-stars">★ 72.4k</span>
      </div>
      <h3 class="shelf-name">supabase</h3>
      <p class="shelf-desc">Postgres, auth y almacenamiento en un solo sitio.</p>
      <div class="shelf-spec">
        <span class="chip">TypeScript</span>
        <span class="shelf-level">Media</span>
        <span class="shelf-time">12 min</span>
      </div>
      <div class="shelf-foot">
        <span class="ok">✓ 1.840 lo instalaron</span>
        <span class="shelf-open">Abrir manual →</span>
      </div>
    </a>
  </li>
</ul>
```

- La tarjeta es un `<a>` que ocupa todo. `.shelf-card` es flex en columna, con borde 2px, sombra dura y sombra naranja al hover. `.shelf-desc` se corta a 3 líneas y `.shelf-open` aparece al hover (siempre visible en móvil).
- `.shelf-spec` es una fila; `.shelf-time` se oculta cuando la tarjeta mide menos de 300px (container query) y `.chip` se recorta con elipsis.
- `.shelf-grid` es de 3 columnas; 2 en <=960px, 1 en <=560px.
- `.shelf-ghost` es el esqueleto de carga: tres `<i>` con brillo animado. Mete la sombra y el borde suaves que ya trae `.shelf-card`.
- `.shelf` / `.shelf-head` / `.shelf-page` / `.shelf-page-head` / `.shelf-actions` / `.shelf-count` / `.shelf-empty` / `.pager` montan la página de catálogo. El paginador usa `.btn` y `aria-disabled="true"` para el botón inactivo.
- `.view-switch` va a la derecha de `.shelf-head` para alternar Todos / Rising.

### Rising y sistemas

```html
<ol class="rising-list">
  <li>
    <a class="rising-card" href="#">
      <span class="rising-rank">1</span>
      <span class="rising-body">
        <span class="rising-name">open-webui</span>
        <span class="rising-owner">open-webui / open-webui</span>
        <span class="rising-desc">Interfaz para tus modelos locales.</span>
        <span class="rising-meta">
          <span class="rising-stars">★ 94k</span>
          <span>6 min</span>
          <span class="rising-tag">+18%</span>
        </span>
      </span>
    </a>
  </li>
</ol>
```

`.rising-list` es de 3 columnas (2 en <=960px, 1 en <=560px). `.systems-grid` con `.system-card` / `.system-head` / `.system-icon` / `.system-name` / `.system-total` / `.system-lists` / `.system-more` es la rejilla "Explora por sistema". `.lists-grid` y `.list-card` son las tarjetas de listas; `.alts` y `.related` son los "también te puede servir" del manual.

El filtrado real (buscar, selects, orden, contador, estado vacío) es JS: la demo `index.html` lo implementa con `data-*` en las tarjetas. El CSS solo describe el aspecto del campo y de la tarjeta.

## 7. Página de manual

En la app real, el contenedor de la página de manual es `<main class="report wrap">` (o `.report` dentro de un `.wrap`). `.report` añade padding propio y, en <=760px, reordena cabecera, veredicto, spec, Start here, PDF y sidebar. Sin `.report`, el orden es simplemente el del HTML.

### Cabecera, chips y datos

```html
<div class="sheet-head">
  <div>
    <h1 class="display-md repo-title"><span class="owner">supabase /</span> supabase</h1>
    <p class="lead">Postgres, auth y almacenamiento.</p>
    <div class="chips">
      <a class="chip" href="/lists/typescript/">TypeScript</a>
      <span class="chip ghost">Docker</span>
      <a class="chip ghost" href="#">MIT</a>
    </div>
    <p class="community"><span class="community-ok">✓</span> <b>1.840</b> lo instalaron · <a href="#">¿Te funcionó?</a></p>
  </div>

  <div class="head-side">
    <div class="facts">
      <p class="facts-h">Antes de empezar</p>
      <dl class="facts-grid">
        <div class="fact fact-yes"><dt>Docker</dt><dd><b>Sí</b><span>v24 o superior</span></dd></div>
        <div class="fact fact-maybe"><dt>RAM</dt><dd><b>4 GB</b><span>8 GB si usas Studio</span></dd></div>
        <div class="fact fact-no"><dt>Windows</dt><dd><b>No</b><span>solo macOS y Linux</span></dd></div>
      </dl>
    </div>
  </div>
</div>
```

- Los `<div>` dentro de `<dl>` son grupos válidos de `dt`/`dd` (HTML5). `.fact-yes/maybe/no` pinta el punto del `<b>`.
- `.sheet-head` es rejilla asimétrica `1fr / 440px`; se remata con borde inferior. `.head-side` apila la columna derecha y `.sheet-head .facts` fuerza una sola columna de datos.
- `.spec` es la tabla de especificaciones de dos columnas:

```html
<dl class="spec">
  <div><dt>Dificultad</dt><dd>Media</dd></div>
  <div><dt>Tiempo</dt><dd>12 minutos</dd></div>
  <div><dt>Sistema</dt><dd>Docker</dd></div>
  <div><dt>Lenguaje</dt><dd>TypeScript</dd></div>
</dl>
```

### Veredicto `.fit`

```html
<div class="fit fit-yes">
  <span class="fit-stamp">✓</span>
  <div class="fit-body">
    <p class="eyebrow">¿Funcionará en tu máquina?</p>
    <h2>Sí, con Docker y 4 GB de RAM.</h2>
    <ul><li>Docker 24+</li></ul>
    <details class="fit-list"><summary>Ver sistemas probados</summary><p class="note">macOS, Ubuntu, Debian.</p></details>
  </div>
  <div class="fit-device">
    <p class="eyebrow">Tu sistema</p>
    <div class="seg"><button class="on" type="button">macOS</button></div>
  </div>
</div>
```

Variantes de color: `fit-yes`, `fit-maybe`, `fit-no` (en el mismo elemento que `.fit`). El sello `.fit-stamp` es el círculo con letra; admite `✓`, `~`, `×`. En móvil el sello se coloca como pegatina en la esquina y el bloque pasa a una columna.

### Pasos y código

```html
<div class="sheet">
  <div class="sheet-main">
    <div class="tabs" role="tablist" aria-label="Método de instalación">
      <button type="button" class="on" role="tab" aria-selected="true" data-tab="install-docker">
        Docker <span class="count">recomendado</span>
      </button>
      <button type="button" role="tab" aria-selected="false" data-tab="install-source">Desde fuente</button>
    </div>

    <div id="install-docker" role="tabpanel">
      <ol class="steps">
        <li class="step">
          <span class="step-n">1</span>
          <div class="step-body">
            <h3>Clona el repositorio</h3>
            <div class="code">
              <pre>git clone https://github.com/supabase/supabase.git</pre>
              <button class="copy" type="button">Copiar</button>
            </div>
            <p class="tip">La primera vez tarda 2–3 minutos.</p>
            <p class="warn">Nunca subas .env a Git.</p>
          </div>
        </li>
      </ol>
    </div>

    <div id="install-source" role="tabpanel" hidden>…</div>
  </div>

  <aside class="sheet-side">
    <div class="parts">…</div>
    <div class="side-card">…</div>
  </aside>
</div>
```

**Importante en `.code`:** el CSS global estiliza `code` con fondo claro y borde. Dentro de `.code pre` va **texto plano**, sin envolverlo en `<code>`, o quedaría ilegible sobre el fondo oscuro:

```html
<div class="code">
  <pre>docker compose up -d</pre>
  <button class="copy" type="button">Copiar</button>
</div>
```

- `.steps` es una lista sin puntos; cada `.step` es una rejilla número + cuerpo. `.step-n` es el número naranja gigante; en móvil se coloca encima.
- `.code` es el bloque oscuro con radio y botón `.copy` absoluto arriba a la derecha. `.code pre` ya trae scroll horizontal y en <=560px hace wrap. `.copy.done` se pone verde al copiar (lo activa tu JS).
- `.tip` añade automáticamente el prefijo "Tip"; `.warn` es texto de aviso naranja oscuro.
- `.tabs` + paneles: el CSS solo pinta la pestaña activa. Tu JS debe alternar `.on`, `aria-selected` y `hidden` en los paneles.
- `.setup-btns` (junto a `.steps-head`) agrupa botones de método alternativo; `.setup-how` es la línea de "usa `docker compose`…".
- `.sheet` es `minmax(0,1fr) / 340px` con `.sheet-side` sticky (`top: 84px`). En <=960px pasa a una columna y la sidebar deja de ser sticky. En <=760px se desmonta en flex: `.sheet-main` primero, `.parts` después y el resto de `.sheet-side` al final. Si el manual es source-first, añade `sheet-source` a `.sheet` para que `.parts` vaya antes de los pasos.
- `.panel` es la tarjeta de contenido plegable. Como `<details class="panel"><summary><h3>…</h3></summary>…</details>` el CSS dibuja el `+` / `−` en el `h3`. `.panel.ai` es la variante discontinua con etiqueta `.ai-tag`.
- `.asset` + `.method` (`method-recommended`, `method-alternative`, `method-optional`, `method-library`, `method-step`) describen métodos de instalación y `.pm-cmd` sus comandos.

### Lista de piezas y sidebar

```html
<div class="parts">
  <h3 class="parts-h">Piezas</h3>
  <ul>
    <li><span class="qty">1×</span><div><b>Docker Engine</b><span class="kind">herramienta · v24+</span></div></li>
  </ul>
  <details class="env">
    <summary>2 variables de entorno</summary>
    <ul>
      <li><code>POSTGRES_PASSWORD</code><span class="secret">Secreto</span></li>
      <li><code>STUDIO_PORT</code><span class="optional">Opcional</span></li>
    </ul>
  </details>
</div>
```

`.parts` lleva sombra dura; `.parts li` es `qty | contenido`. `.env` es un `<details>` dentro de `.parts` (no un `<li>`): sus filas van en `<ul>` y los badges son `.secret` (rojo) y `.optional` (discontinuo).

Las `.side-card` son tarjetas blancas con borde suave. Pueden llevar `.side-sub`, `.side-facts` (dl de 2 columnas), `.hints`, `.files`, `.scripts`, `.community` y un `.btn` a ancho completo al final. `.contrib-strip` espera avatares `<img>` circulares.

### Start here y formas de entrar

```html
<div class="start">
  <h2 class="start-h">Start here</h2>
  <div class="start-grid">
    <a class="door best" href="#docker">
      <span class="door-tag">Recomendado</span>
      <b>Docker Compose</b>
      <span class="door-sub">4 pasos · 12 min</span>
    </a>
    <a class="door" href="#source">
      <span class="door-tag">Alternativa</span>
      <b>Desde fuente</b>
      <span class="door-sub">Node 20 + pnpm</span>
    </a>
  </div>
  <p class="start-more">¿No hay método para tu sistema? <a href="#">Pídelo aquí</a></p>
  <p class="start-heads"><span class="start-heads-tag">Necesitas</span> Docker 24+ y 4 GB de RAM.</p>
</div>
```

`.door.best` se pinta naranja y añade la pegatina **"Best start"** con `::after`; `.start-heads` es la línea amarilla de requisitos; `.start-script` es el bloque discontinuo para un comando.

### Avisos y comunidad

- `.gone-line`: aviso rojo con borde izquierdo grueso (manual desactualizado).
- `.tip`, `.warn`, `.stamp-line`, `.start-heads`, `.key-error`, `.community`, `.community-ok`.
- `.dl-toggle` + `.dl-systems`: selector de sistema para descargar la guía.
- `.get-row` / `.get-item` / `.get-price`: bloque "PDF y Deep Inspection, un solo desbloqueo" con etiquetas largas/cortas de contenedor.
- `.unlock` + `.unlock-card` (`.unlock-once` resalta pago único): comparativa de desbloqueo de un repo o Pro.

## 8. Deep Inspection

Las clases empiezan por `insp-`. Lo mínimo para incrustar la vista previa en la sidebar de un manual:

```html
<div class="insp-preview">
  <p class="insp-preview-top">Deep Inspection</p>
  <p class="insp-preview-call v-yes">✓ Se puede instalar</p>
  <p class="insp-preview-counts">12 hallazgos · 3 bloqueantes</p>

  <div class="insp-sevbar small" role="img" aria-label="3 bloqueantes, 3 mejoras, 2 pasadas">
    <span class="sb-seg b-blocker" style="flex: 0 0 18%"></span>
    <span class="sb-seg b-improvement" style="flex: 0 0 22%"></span>
    <span class="sb-seg b-pass" style="flex: 0 0 24%"></span>
  </div>

  <ul>
    <li><span class="insp-sev s-critical">Crítico</span> <span>Sin healthcheck en <code>docker-compose.yml</code></span></li>
    <li><span class="insp-sev s-medium">Medio</span> <span>Puerto 5432 expuesto</span></li>
  </ul>

  <a class="btn btn-go insp-preview-go" href="#">Ver informe completo →</a>
</div>
```

- `.insp-preview-call` cambia de color con `v-yes`, `v-maybe`, `v-no`.
- La barra `.insp-sevbar` es flex: cada `.sb-seg` necesita su ancho (`flex`, `width` o `style`). Colores: `b-blocker` / `s-critical` (rojo), `b-important` / `s-moderate` (amarillo), `b-improvement` (acero), `b-pass` (verde), `b-unchecked` / `s-unknown` (rayado). Sinónimos de severidad: `s-critical`, `s-high`, `s-medium`, `s-moderate`, `s-low`, `s-unknown`.
- Las etiquetas `.insp-tag` repiten el patrón: `b-blocker`, `b-important`, `b-improvement`, `b-pass`, `b-unchecked`, `b-info`, `b-know`.
- `.insp-sev` pinta la píldora de severidad en tablas y listas; `.sev` es el hueco del icono de severidad (el SVG o símbolo lo pones tú).
- El informe completo se monta con `.insp`, `.insp-head`, `.insp-title-row`, `.insp-grades` / `.insp-grade` + `g-A`…`g-F`, `.insp-triage`, `.insp-call` (`v-*`), `.insp-fix`, `.insp-check`, `.insp-table`, `.insp-bars`, `.insp-vulns`, `.insp-locked`, `.insp-plan`, `.insp-path`, `.insp-strip-*` y `.insp-nav`. Las tarjetas y gráficos tienen clases propias (`ich-*`, `man-arch*`) y los estados bloqueados usan `.insp-locked-card` / `.insp-locked-sketch`.
- En <=900px, `.insp-details`, `.insp-foot` y `.insp-locked` pasan a una columna; las gradas bajan a 2 columnas; la tabla usa `.insp-table-wrap` con scroll.

## 9. Pro y planes

```html
<section class="pro">
  <div class="wrap">
    <div class="pro-head">
      <p class="eyebrow">GitManual Pro</p>
      <h2 class="display-md">Todo desbloqueado.</h2>
      <p class="lead">…</p>
    </div>

    <div class="pro-toggle" role="group" aria-label="Facturación">
      <button type="button" class="on" data-period="monthly">Mensual</button>
      <button type="button" data-period="annual">Anual <small>−20%</small></button>
    </div>

    <div class="pro-plans">
      <div class="pro-card">…</div>
      <div class="pro-card pro-card-pro">
        <span class="pro-badge">Más popular</span>
        <h2>Pro</h2>
        <p class="pro-price"><strong data-monthly="9 €" data-annual="86 €">9 €</strong><span data-monthly="/ mes" data-annual="/ año">/ mes</span></p>
        <ul class="pro-feats pro-feats-pro">
          <li><span class="pro-feat-icon">✓</span><span><strong>Deep Inspection ilimitado</strong><small>Todos los hallazgos.</small></span></li>
        </ul>
        <button class="btn btn-go pro-btn" type="button">Hacerme Pro</button>
      </div>
      <div class="pro-card pro-card-team">
        <span class="pro-badge pro-badge-soon">Pronto</span>
        <h2>Equipo</h2>
        …
      </div>
    </div>

    <div class="pro-preview">
      <!-- .pro-preview-text + .pro-preview-pages con tres .pro-page -->
    </div>
  </div>
</section>
```

- `.pro-plans` es de 3 columnas; 2 en <=1020px y 1 en <=760px (la tarjeta Pro pasa primera). `.pro-card` es blanca y suave; `.pro-card-pro` lleva borde tinta y sombra; `.pro-card-team` es discontinua y azulada.
- `.pro-badge` está posicionado absoluto; ponlo dentro de la tarjeta. `.pro-badge-soon` lo pinta azul.
- `.pro-price` espera `strong` para el número y `span` para el periodo. `.pro-toggle` lo pinta el CSS; actualizar los importes es de tu JS (la demo usa `data-monthly` y `data-annual`).
- `.pro-feats` es la lista con iconos; `.pro-feats-pro` colorea los iconos. `.pro-btn` ocupa todo el ancho.
- `.pro-preview` es el bloque "lo que recibes" con las tres hojas `.pro-page` y las piezas `.sk-*` (mockup). `.pro-thanks`, `.pro-pending`, `.pro-joined`, `.pro-once` y `.pro-faq` cubren estados y preguntas.

## 10. Diálogos, PDF y formularios

Los overlays usan `<dialog>` nativo:

```html
<dialog class="contact rp-dialog" id="reportDialog">
  <div class="contact-box">
    <div class="contact-head">
      <div><h2>Reportar un problema</h2><p>Cuéntanos qué falló.</p></div>
      <button class="contact-close" type="button" aria-label="Cerrar" data-close>×</button>
    </div>

    <form class="rp-body" method="dialog">
      <fieldset class="rp-kinds">
        <legend>Tipo de problema</legend>
        <label class="on"><input type="radio" name="kind" checked> Comando roto</label>
        <label><input type="radio" name="kind"> Paso que falta</label>
      </fieldset>
      <label class="rp-field">
        <span>Repositorio <span class="rp-req">*</span></span>
        <input type="text" value="supabase/supabase" required>
      </label>
      <div class="rp-pair"><!-- dos .rp-field --></div>
      <div class="rp-foot">
        <button class="btn btn-go" type="submit">Enviar reporte</button>
        <button class="btn" type="button" data-close>Cancelar</button>
      </div>
    </form>
  </div>
</dialog>
```

```js
document.querySelector('[data-dialog="reportDialog"]')
  .addEventListener('click', () => document.querySelector('#reportDialog').showModal());
```

- `.contact` es el `<dialog>` base (fondo transparente, borde 0, ancho 560px); `.contact::backdrop` oscurece y desenfoca. `.contact-box` es la caja real; `.contact-head`, `.contact-close` y `.contact[open] .contact-box` (animación de entrada) ya están resueltos.
- `.rp-dialog` hace el diálogo de reporte de 600px. `.rp-body` es el formulario; `.rp-kinds` las píldoras de tipo (`.on` en la etiqueta activa; el radio va oculto); `.rp-field` los campos; `.rp-pair` dos columnas; `.rp-trap` el honeypot; `.rp-foot` la acción.
- `.pdf-dialog` es el diálogo de la guía (760px). Usa `.pdf-body`, `.pdf-side`, `.pdf-inside`, `.pdf-for`, `.pdf-preview` con tres `.pdf-sheet` (`pdf-sheet-1/2/3`), `.pdf-grid`, `.pdf-qr`, `.pdf-foot`, `.pdf-system`, `.pdf-remember`, `.pdf-actions` y `.pdf-note`. En <=640px el preview desaparece y queda el texto.
- Los formularios de newsletter son `.nl-form` / `.nl-label` / `.nl-row` / `.nl-note` / `.nl-problem` / `.nl-sent`; `.nl-foot` es la variante sin caja para el footer (<=520px apila input y botón).
- `.rp-*` y `.nl-*` no validan nada: la validación es HTML/JS tuya.

### Tablas y documentación

```html
<div class="doc-table-wrap">
  <table class="doc-table">
    <thead><tr><th>Variable</th><th>Obligatoria</th><th>Valor</th></tr></thead>
    <tbody>
      <tr><th scope="row"><code>POSTGRES_PASSWORD</code></th><td><span class="required">Requerida</span></td><td>…</td></tr>
    </tbody>
  </table>
</div>
```

`.doc-table-wrap` da el borde y el scroll horizontal; `.doc-table` es la tabla. En <=560px las celdas reducen padding y el `code` rompe línea. `.required` es la etiqueta naranja de obligatorio.

Para páginas de texto: `.doc`, `.doc-head`, `.doc-updated`, `.doc-body` (máximo 680px), `.doc-wide`; `.prose` para Markdown renderizado (títulos, pre, tablas, imágenes). `.doc-form` es el contenedor de formulario de documentación.

### Preguntas frecuentes y cómo funciona

- `.how` / `.how-head` / `.how-h2`: cabecera de sección de contenido.
- `.how-flow`: 4 tarjetas numeradas unidas con flechas `→` por `::after` (pasa a 2 columnas en <=960px y 1 en <=560px).
- `.how-verdicts` + `.how-verdict`: tres veredictos con `.fit-stamp` más pequeño.
- `.how-faq` + `<details><summary>…</summary><div class="how-a">…</div></details>`: el acordeón usa `summary::after` con `+` que rota al abrir.
- `.how-cta`: tarjeta final centrada con `.how-cta-btns`.

## 11. Mapa de familias del CSS

No todas las clases son de landing. El CSS está organizado por página; usa el prefijo como mapa:

| Prefijo / bloque | Dónde se usa |
|---|---|
| `.hero`, `.band`, `.shelf*`, `.rising*`, `.systems*`, `.lists*`, `.how*`, `.footer*` | Landing y páginas públicas |
| `.report`, `.sheet*`, `.steps*`, `.step*`, `.parts*`, `.side*`, `.fit*`, `.facts*`, `.spec`, `.chips*`, `.start*`, `.door*`, `.tabs` | Manual de un repo |
| `.insp*`, `.ich-*`, `.man-arch*`, `.sev`, `.sb-seg`, `.insp-tag` | Deep Inspection: informe, gráficos y previews |
| `.pro*`, `.unlock*`, `.get-*`, `.dl-toggle`, `.dl-systems` | Precios, desbloqueo y PDF |
| `.account*`, `.nav*`, `.launch*`, `.footer*` | Chrome común |
| `.chat-*`, `.ai-tag`, `.risk` | Drawer de chat con IA |
| `.contact*`, `.rp-*`, `.pdf-*` | Diálogos modales y guía PDF |
| `.doc*`, `.doc-table*`, `.nl-*`, `.how-faq`, `.prose` | Documentación, legal, FAQ y newsletter |
| `.fb*` | Página de Finds (feed tipo Facebook) |
| `.adv*` | Página `/advertise` |
| `.api*`, `.endpoint*`, `.tryit`, `.try-*` | Página de developers y probador de API |
| `.saved*`, `.bulk-*`, `.status-pill`, `.rel*`, `.row-menu`, `.undo-toast` | Perfil: repos guardados y tabla editable |
| `.admin-*`, `.em-*`, `.sp-*`, `.views-admin`, `.star-*` | Administración, emails de admin, patrocinios y estrellas |
| `.about*`, `.hw-*`, `.community*`, `.contrib*` | Cabecera del manual, hardware, contribuidores |
| `.alts`, `.related`, `.lists-group`, `.system-*` | Recomendaciones y navegación por listas |

Los bloques `.fb-*`, `.adv-*`, `.api-*`, `.saved-*`, `.admin-*` y `.sp-*` son opcionales: si no construyes esas páginas, no afectan a la landing. Están en el mismo CSS porque comparten tokens y patrón visual.

### Widgets sueltos que ya existen

- `.asset` / `.asset.primary` / `.asset-head` / `.asset-name` / `.more` — ficha de asset descargable.
- `.scripts` / `.files` — scripts y árboles de archivos en monoespaciada.
- `.about-lead` / `.about-text-line` / `.about-more` — resumen plegable del README (`.about[open]`).
- `.fit-list`, `.device-more`, `.badge-more` — `<details>` auxiliares.
- `.share-btns`, `.featured`, `.badge-*` — compartir y badges del manual.
- `.save-btn` / `.save-tip` / `.save-wrap` / `.title-row` — guardar repo (estado `.on`).
- `.undo-toast`, `.bulk-bar`, `.saved-table`, `.row-menu` — acciones masivas y menús contextuales.
- `.star-ask`, `.star-btn`, `.star-nudge` — pedir estrella de GitHub.
- `.chat-example`, `.chat-empty`, `.chat-how` — estados del chat y ejemplos sugeridos.

## 12. Chat con IA

```html
<button class="chat-fab" id="chatFab" type="button" aria-controls="chatDrawer" aria-expanded="false">
  Pregunta al manual <span class="ai-tag">AI</span>
</button>
<div class="chat-scrim" id="chatScrim"></div>

<aside class="chat-drawer" id="chatDrawer" aria-label="Chat con la IA">
  <div class="chat-drawer-head">
    <h2>Pregunta al manual <span class="ai-tag">AI</span></h2>
    <button class="chat-close" type="button" aria-label="Cerrar chat">×</button>
  </div>
  <div class="chat-drawer-body">
    <div class="chat-log">
      <p class="chat-q">¿Puedo instalarlo sin Docker?</p>
      <div class="chat-a">
        <p class="chat-reading">Leyendo <code>README.md</code></p>
        <div class="prose"><p>Respuesta…</p></div>
        <div class="chat-code">
          <p class="risk">⚠ Comando con riesgo.</p>
          <div class="code"><pre>docker compose up -d</pre><button class="copy" type="button">Copiar</button></div>
        </div>
        <div class="chat-cite"><p><strong>Fuente:</strong> README.md</p></div>
      </div>
    </div>
    <form class="chat-form">
      <textarea rows="2" placeholder="Pregunta…" aria-label="Mensaje"></textarea>
      <div class="chat-form-bar">
        <span class="chat-hint">Enter para enviar · Shift+Enter línea nueva</span>
        <button class="btn btn-sm btn-go" type="submit">Enviar</button>
      </div>
    </form>
    <p class="chat-left">Respuestas generadas por IA. Puede equivocarse.</p>
  </div>
</aside>
```

El CSS da estilos y transiciones; el estado lo lleva tu JS:

| Estado | Qué mover |
|---|---|
| Abrir | Añade `.open` a `.chat-drawer` y `.chat-scrim`; añade `chat-open` a `<html>`; oculta `.chat-fab` con `hidden` |
| Cerrar | Quita las clases y vuelve a mostrar el botón |
| Mensajes | Añade `.chat-q` y `.chat-a` dentro de `.chat-log` (el log tiene scroll propio) |
| Cargando | `.chat-reading` dentro de `.chat-a` |
| Error | `.chat-error`; avisos `.chat-notice` |
| Código con riesgo | `.chat-code.risky` + `.risk` antes del `.code` |
| Nuevo | `.chat-new` es la pegatina del FAB; el badge se puede quitar |

Con `html.chat-open`, a partir de 1100px el body reserva `padding-right: var(--drawer)` (420px) para que el chat no tape el contenido. Por debajo de 560px el drawer se convierte en hoja inferior al 92dvh. En dispositivos sin hover, `.chat-hint` se oculta. El FAB se oculta con `[hidden]`.

## 13. Footer

```html
<footer class="footer">
  <div class="wrap">
    <div class="footer-grid">
      <div class="footer-brand">
        <a class="wordmark" href="/">gitmanual</a>
        <p>Manuales de instalación para proyectos open source.</p>
        <div class="footer-help">
          <button class="link footer-report" type="button">¿Algo no funciona? Cuéntanoslo</button>
        </div>
        <form class="nl-form nl-foot">…</form>
      </div>
      <div class="footer-col"><h2>Explorar</h2><a href="#">Manuales</a></div>
      <div class="footer-col"><h2>Proyecto</h2><a href="#">Patrocinar</a></div>
    </div>
    <div class="footer-base">
      <span>© 2026 gitmanual.</span>
      <div class="footer-legal"><a href="#">Privacidad</a><a href="#">Términos</a></div>
    </div>
  </div>
</footer>
```

`.footer` va sobre blanco con borde superior tinta; `.footer-grid` es `1.6fr 1fr 1fr`; en <=760px pasa a 2 columnas y `.footer-brand` ocupa las dos. `.footer-col` apila enlaces; `.footer-legal` agrupa los legales en `.footer-base`. `.footer-badge` es para una imagen de badge.

## 14. Responsive: qué cambia y dónde

Los breakpoints son `max-width` (salvo el caso del chat):

| Ancho | Cambios principales |
|---|---|
| `>= 1100px` | Con `html.chat-open`, el body reserva el ancho del drawer |
| `<= 1200px` | `.endpoint` (API) a una columna y código estático |
| `<= 1020px` | `.pro-plans` a 2 columnas; `.pro-preview` a 1 columna |
| `<= 960px` | `.hero-grid`, `.sheet`, `.sheet-head` a 1 columna; `.nav-search` oculta; `.filters` a 2 columnas; `.shelf-grid` y `.lists-grid` a 2; `.rising-list` a 2; `.how-flow` a 2; `.fit` a 2 columnas con dispositivo debajo |
| `<= 900px` | API e informe Deep Inspection a 1 columna; `.insp-details`, `.insp-foot`, `.insp-locked` a 1 |
| `<= 760px` | Página de manual (`.report`) reordena bloques; `.sheet` pasa a flex y `.parts` se coloca después de pasos (o antes con `.sheet-source`); `.hero` reduce padding; `.pages` a 1 columna; `.footer-grid` a 2 con marca a todo el ancho; `.pro-plans` a 1 (Pro primero); `.how-faq`/`.saved-table` cambian a formato bloque |
| `<= 640px` | El preview del PDF desaparece; `.pdf-body` a 1 columna; `.adv-*` según sus reglas; `.get-item` a ancho completo |
| `<= 560px` | `.nav-inner` envuelve (logo arriba y enlaces en fila propia); `.nav-gh` y `.nav-ext` ocultos; `.nav-full` oculto y `.nav-short` visible; `.shelf-grid`, `.rising-list`, `.systems-grid`, `.lists-grid` y `.alts ul` a 1 columna; `.view-switch` a ancho completo; `.facts-grid` a 2; `.addr-host` oculto; `.step` a 1 columna; `.unlock` a 1; `.how-flow` a 1 |
| `<= 520px` | `.nl-row` apila input y botón |
| `<= 340px` | Nav más compacta y sin punto del Pro |

Además:

- `@container (max-width: 300px)` oculta `.shelf-time` dentro de `.shelf-card` (que es `container-type: inline-size`).
- `@container (max-width: 639px)` intercambia `.lbl-full` / `.lbl-short` en `.get-row`.
- `prefers-reduced-motion: reduce` anula animaciones y transiciones.
- `@media print` oculta `.views-admin` y `.star-nudge`.

## 15. Estados, atributos y JavaScript

El CSS no incluye ni ejecuta JS. Estas son las palancas que debes mover:

| Patrón | Clase / atributo |
|---|---|
| Pestaña activa | `button.on`, `aria-selected="true"` y panel sin `hidden` |
| Grupo activo | `.on` en `.seg`, `.picker`, `.dl-systems`, `.pro-toggle` |
| Vista activa | `aria-current="page"` en `.view-switch` y `.nav-links` |
| Enlace actual | `aria-current="page"` |
| Botón completado / copiado | `.done` |
| Cargando | `<span class="spinner">` |
| Plegado | `<details open>` / `[hidden]` |
| Chat abierto | `.open` en drawer y scrim + `chat-open` en `<html>` + `fab.hidden` |
| Guardado | `.save-btn.on` (y `.save-tip` si quieres mostrar aviso) |
| Menú contextual | `<details class="row-menu" open>` |
| Modal | `dialog.showModal()` / `dialog.close()` |
| Estado vacío | `.shelf-empty`, `.saved-empty`, `.chat-empty`, `.hw-empty`, `.insp-empty` |

Copia de código autónoma para pestañas:

```js
document.querySelectorAll('.tabs [data-tab]').forEach((btn) => {
  btn.addEventListener('click', () => {
    const tabs = btn.closest('.tabs');
    tabs.querySelectorAll('[data-tab]').forEach((b) => {
      const active = b === btn;
      b.classList.toggle('on', active);
      b.setAttribute('aria-selected', String(active));
      const panel = document.getElementById(b.dataset.tab);
      if (panel) panel.hidden = !active;
    });
  });
});
```

La demo `index.html` trae implementados filtros de catálogo, tabs, toggles, copiar, diálogos y chat. Tómalo como referencia, no como dependencia.

## 16. Accesibilidad y buenas prácticas

- Usa `<button type="button">` para acciones y `<a href>` para navegación; `.btn` funciona en ambos, pero el CSS no convierte un `<div>` en control accesible.
- Mantén el `aria-label` en botones que solo llevan icono (`.chat-close`, `.contact-close`, `.launch-x`) y `aria-current` en la navegación.
- Los `<dialog>` deben tener `aria-labelledby` o `aria-label`; el foco y Esc los gestiona el navegador. Cierra también al hacer clic en el backdrop si lo implementas.
- Las pestañas necesitan `role="tablist"`, `role="tab"`, `aria-selected` y `role="tabpanel"`; el CSS solo pinta.
- Respeta `.sr-only` para texto solo de lector y `.skip` como primer enlace.
- Pasar de `.sticker` decorativo a información: el veredicto ya está en texto; si quitas el texto, añade `aria-label`.
- No indiques mensajes solo con color: el CSS acompaña con formas (`✓ ~ ×`), puntos y etiquetas; mantén esos textos.
- Los `<img>` de avatares y logos necesitan `alt`; los SVG decorativos, `aria-hidden="true"`.
- Reutiliza tokens (`var(--wrench)`, etc.) en estilos propios en vez de hardcodear hex.

## 17. Cómo ampliar sin romper el sistema

1. **No edites `global.css` para una página concreta.** Crea clases propias (idealmente con prefijo de la página) y apóyate en las variables.
2. Reutiliza un patrón completo: borde tinta 1.5–2px, radio 10–18px, sombra dura `--hard` o `4px 4px 0 var(--ink)`, hover que desplaza con `translate` y amplía la sombra.
3. Respeta la escala tipográfica; si necesitas un tamaño nuevo, decláralo como variable local o usa `clamp()` con moderación.
4. Para estados de veredicto usa `--yes`, `--maybe`, `--no` (y `--sky`/`--steel` para información/mejora), no colores nuevos.
5. Si añades un bloque interactivo, documenta la clase de estado (`.on`, `[aria-current]`, `[hidden]`, `.open`) y su contrato.
6. En tu capa de página, evita sobrescribir componentes globales con `!important`; cambia el marcado o añade una clase modificadora.

### Clases extra de la demo

`index.html` añade en su `<style>` solo lo propio de la maqueta: `.sec`, `.sec-tint` (ritmo de secciones), `.demo-grid`, `.demo-stack`, `.demo-row`, `.swatches`, `.swatch` (galería), `.nav-opt` (ocultar Developers a <=900px), `.shelf-empty` (rejilla) y `padding-bottom` extra en `.footer` para que el FAB del chat no tape los legales. No forman parte de `global.css`.

## 18. Receta: montar una landing como la demo

Orden recomendado:

1. `.launch` (opcional) → `.nav` con `.wrap.nav-inner`.
2. `.hero` con `.wrap.hero-grid` (texto + `.manual`).
3. `.band` con `.pages` (tres `.page`).
4. `.shelf` con `.shelf-head`, `.view-switch`, `.filters`, `.shelf-grid` y `.pager`.
5. `.rising` con `.rising-list`.
6. `.systems` con `.systems-grid`.
7. Manual: `.report` → `.sheet-head`, `.fit`, `.sheet` (`.sheet-main` + `.sheet-side`), `.panel`, `.tabs`, `.steps`, `.code`.
8. `#inspection` con `.insp-preview`.
9. `.pro` con `.pro-toggle`, `.pro-plans`, `.pro-preview`.
10. `.how-faq` / `.how-cta`.
11. Galería de componentes (opcional).
12. `.footer`.
13. Overlays al final del `<body>`: `.chat-fab` + `.chat-scrim` + `.chat-drawer` y los `<dialog>`.

Para una página de manual real, la estructura la marca `.report` + `.sheet-head` + `.fit` + `.sheet`; para un catálogo, `.shelf-page` + `.shelf-page-head` + `.filters` + `.shelf-grid`; para contenido legal, `.doc` + `.doc-body`.

## 19. Archivos

| Archivo | Qué es |
|---|---|
| `global.css` | Hoja de estilos completa (no modificar) |
| `index.html` | Demo de uso y referencia de JS |
| `README.md` | Esta guía |
| `preview-desktop.png`, `preview-gallery.png`, `preview-mobile.png` | Capturas de la demo |
