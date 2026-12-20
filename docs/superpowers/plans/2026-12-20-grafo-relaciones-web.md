# Grafo de relaciones en Brain Web — Plan de implementación

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** tercera vista "Grafo" en el catálogo de Brain Web que muestra nodos (páginas) y aristas (`related` + `[[wiki-link]]`) del brain activo.

**Architecture:** endpoint `/data/brains/{brain}/graph` en `web.rs` que reúne páginas y relaciones; tercera opción en el `view-toggle` existente que renderiza un SVG con un mini simulador de fuerzas en JS vanilla. Click en nodo abre el dialog de detalle ya existente.

**Tech Stack:** axum + serde_json (backend), JS vanilla + SVG (frontend), sin dependencias nuevas.

**Spec:** `docs/superpowers/specs/2026-12-20-grafo-relaciones-web-design.md`

## Global Constraints

- Sin dependencias nuevas: `Cargo.toml` no cambia; nada de CDNs ni fuentes externas (CSP `default-src 'self'`).
- Workspace Rust 1.88; verificación: `cargo fmt --all --check && cargo clippy --workspace --all-targets -- -D warnings && cargo test --workspace`.
- Cada cambio sube versión semver en `Cargo.toml` y `Cargo.lock` (MINOR funcionalidad): 2.2.0 → 2.3.0, y el `version` de `plugins/brain/.claude-plugin/plugin.json` debe coincidir.
- Commits en Conventional Commits en español, en rama nueva (`feat/web-grafo`), nunca en `main`.
- Estilo de la web: gitmanual, tema light/dark heredado, clases `kind-*` reutilizadas para colores.
- Trabajo de pruebas/dev nunca en `~/.brain` real.

## Review Focus

- Brain sin ninguna relación (135 páginas todas sueltas): el grafo muestra mensaje vacío, no un SVG roto ni errores JS. → pinado en Task 3, test del caso vacío del frontend y render de `#status`.
- Arista huérfana (target borrado) o auto-referencia (`a → a`): se descartan en el endpoint, no se renderizan nodos fantasma. → pinado en Task 1, tests `graph_descarta_aristas_huerfanas_y_auto_aristas`.
- Página archivada con relaciones hacia activas: con `status` por defecto solo entran nodos activos, pero la arista se mantiene si ambos extremos existen tras el filtro. → pinado en Task 1, test `graph_filtra_por_status`.
- Búsqueda activa + cambio a vista grafo: el grafo se muestra completo (la búsqueda no aplica), al volver a tarjetas se restauran los resultados previos. → pinado en Task 2, test JS `graph_view_ignora_busqueda_activa`.
- Nombre de archivo con caracteres raros en `id` (URL): `openDetail` ya hace `encodeURIComponent`; los slugs reales van en atributos `data-id`. → pinado en Task 2, test JS de click en nodo.

---

### Task 1: Endpoint `/data/brains/{brain}/graph`

**Files:**
- Modify: `crates/brain-api/src/web.rs` (handler + ruta + tests del módulo `tests` existente, línea ~211 de router, línea ~396 de handlers)

**Interfaces:**
- Consumes: `BrainStore::new(root).open(brain)` → `open_active`, `repo.list_pages(&PageFilter::default())` → `Vec<Page>` con `page.related: Vec<Relation>` y `page.body`, `extract_wiki_links(&str) -> Vec<String>` (ya en repo.rs, es `fn` privada — si no es accesible, duplicar su lógica de 20 líneas en web.rs o hacerla `pub(crate)` en repo.rs y exportarla en brain-storage/lib.rs; preferir publicarla).
- Produces: handler `async fn graph(State, Path, Query<GraphQuery>) -> ApiResult<Value>`; ruta `"/data/brains/{brain}/graph"`; JSON `{"nodes": [{"id","kind","title","status"}], "edges": [{"source","target","type"}]}`.

- [ ] **Step 1: Escribir tests fallidos en `mod tests` de web.rs**

Usar el `setup()` existente. Añadir al `Page` "uno" una relación: `repo` no lo permite tras crear; en su lugar construir en setup la página con `Page::new(...).with_related("related_to", "dos")`. Los tests:

```rust
#[tokio::test]
async fn graph_devuelve_nodos_y_aristas() {
    let (app, _dir) = setup();
    let body = get_json(&app, "/data/brains/demo/graph").await;
    assert_eq!(body["nodes"].as_array().unwrap().len(), 2);
    assert_eq!(body["edges"].as_array().unwrap().len(), 1);
    assert_eq!(body["edges"][0]["type"], "related_to");
}

#[tokio::test]
async fn graph_descarta_aristas_huerfanas_y_auto_aristas() {
    // setup con página "tres" relacionada a "fantasma" y a sí misma
    let (app, _dir) = setup_with_orphan();
    let body = get_json(&app, "/data/brains/demo/graph").await;
    assert_eq!(body["edges"].as_array().unwrap().len(), 0);
}

#[tokio::test]
async fn graph_filtra_por_status() {
    let (app, _dir) = setup();
    let body = get_json(&app, "/data/brains/demo/graph?status=all").await;
    let activos = get_json(&app, "/data/brains/demo/graph").await;
    assert!(body["nodes"].as_array().unwrap().len() >= activos["nodes"].as_array().unwrap().len());
}
```

(los dos setups auxiliares viven en el propio módulo de tests; el segundo marca la página `dos` como `archived` para probar el filtro por defecto).

- [ ] **Step 2: Ejecutar y ver fallo**

Run: `cargo test -p brain-api graph_ 2>&1 | tail -5`
Expected: FAIL — ruta 404 / handler no existe.

- [ ] **Step 3: Implementar handler**

En `web.rs`: `#[derive(Deserialize)] struct GraphQuery { status: Option<String> }`. Handler `graph`: `open_active` → `repo.list_pages(&PageFilter::default())` → filtrar nodos por status (`"all"` incluye archived y superseded; por defecto solo `status == "active"`) → `HashMap<String,()>` de ids válidos → aristas desde `page.related` (tipo real) y `extract_wiki_links(&page.body)` (tipo `"wiki_link"`), descartando las que tengan extremo fuera del set válido o `source == target` → nodos solo de páginas con aristas o todas (decisión: **todas las páginas activas son nodos**, aislados incluidos, es lo que pide "conocimiento de cada brain"). Ponytail en el handler: `shortcut: filtrar solo por status, no por tipo ni tags; añadir al añadir filtros de grafo`.

- [ ] **Step 4: Registrar ruta en `router()`**

`.route("/data/brains/{brain}/graph", get(graph))` junto a las rutas de datos existentes (línea ~214).

- [ ] **Step 5: Ejecutar tests y verificación de workspace**

Run: `cargo test -p brain-api 2>&1 | tail -3 && cargo clippy --workspace --all-targets -- -D warnings 2>&1 | tail -3`
Expected: PASS, sin warnings.

- [ ] **Step 6: Commit**

```bash
git add crates/brain-api/src/web.rs crates/brain-storage/src/repo.rs crates/brain-storage/src/lib.rs
git commit -m "feat(web): endpoint de grafo de relaciones por brain"
```

(ajustar `git add` a lo que realmente cambie: si `extract_wiki_links` ya era accesible, solo web.rs.)

### Task 2: Vista "Grafo" en el frontend

**Files:**
- Modify: `crates/brain-api/web/index.html` (view-toggle, línea ~105)
- Modify: `crates/brain-api/web/app.js` (lógica de vista + render grafo)
- Modify: `crates/brain-api/web/app.css` (estilos del grafo)
- Test: `crates/brain-api/web/app.test.html` (Create — runner de tests con asserts, sin framework)

**Interfaces:**
- Consumes: endpoint del Task 1 (`GET /data/brains/{brain}/graph?status=active`), funciones existentes `get(path, signal)`, `openDetail(base, id)`, `element(tag, className, value)`, clases CSS `kind-*`.
- Produces: `renderGraph(data, base)` que pinta SVG en `#results`; botón `[data-view="graph"]`; variable `currentView` acepta `"graph"`.

- [ ] **Step 1: Añadir botón Grafo al toggle en index.html**

Dentro de `seg view-toggle`, tras `view-table`:

```html
<button id="view-graph" type="button" data-view="graph" aria-pressed="false">Grafo</button>
```

- [ ] **Step 2: Crear runner de tests `app.test.html`**

Fichero estático con `<script src="app.js">` NO (app.js corre sobre DOM completo). Alternativa pragmática: extraer la lógica pura del grafo en funciones globales testeables (`computeForces(nodes, edges, iterations) -> posiciones`) en app.js, y `app.test.html` carga app.js con un DOM mínimo via fixture manual + asserts en `<script>` inline que se pintan en la página. Runner: `open app.test.html` y mirar "OK / FAIL" en la primera línea.

- [ ] **Step 3: Tests del simulador en app.test.html**

```html
<script>
assert(computeForces([{id:"a"},{id:"b"}], [{source:"a",target:"b"}], 100).length === 2, "computeForces devuelve posiciones por nodo");
assert(dist(a,b) de dos nodos sin aristas es mayor que con arista tras N iteraciones, "arista acerca nodos");
assert(no NaN en posiciones, "sin NaN");
assert(renderGraph({nodes:[],edges:[]}, "/x") deja el mensaje de vacío visible, "caso vacío muestra mensaje");
</script>
```

- [ ] **Step 4: Ejecutar runner y ver fallo**

Run: abrir `app.test.html` en navegador.
Expected: FAIL — `computeForces` no existe.

- [ ] **Step 5: Implementar en app.js**

- Aceptar `"graph"` en `setView` (persistencia igual que las otras: `localStorage["brain-view"]`).
- En `loadEntries()`: si `currentView === "graph"`, fetch de `graph` en vez de `search/items`, ignorando `currentQuery` (si hay búsqueda activa, el grafo muestra su base completa; la cabecera dice "Grafo").
- `computeForces(nodes, edges, iterations)`: repulsión O(n²) `k²/d`, atracción de aristas `d²/k`, centrado débil al centro; fricción 0.85; k = 60. Suficiente para ~135 nodos.
- `renderGraph(data, base)`: SVG con `viewBox` calculado de posiciones; círculos con `fill` por clase CSS `kind-*` vía `class` y reglas CSS (`.graph-node.kind-wiki { fill: var(--kind-wiki) }`); radio 4 + grado*2; `<text>` con el título truncado a 24 caracteres; aristas `stroke: var(--ink); opacity: .15`; hover resalta vecinos (subir opacity, bajar el resto a 0.05); click → `openDetail(base, id)`.
- Caso vacío (0 aristas): `showStatus("Sin relaciones que mostrar.")` y SVG solo con nodos sueltos centrados en cuadrícula.

- [ ] **Step 6: Estilos en app.css**

`.graph-view` (svg width 100%, height 520px, `shape-rendering: geometricPrecision`), `.graph-node circle`, `.graph-node text` (font-size 11px, fill var(--ink)), `.graph-edge`, clases hover. Nada de color fijo: solo variables del tema.

- [ ] **Step 7: Ejecutar runner + verificación manual en browser**

Run: abrir app con `brain web` contra un brain real (`~/.brain/brains/brain`, 54 páginas con relaciones), probar: tarjetas→grafo→tabla→tarjetas, click en nodo abre dialog, hover resalta, tema light/dark.
Expected: grafo visible y navegable; sin errores en consola.

- [ ] **Step 8: Commit**

```bash
git add crates/brain-api/web/
git commit -m "feat(web): vista grafo de relaciones en el catálogo"
```

### Task 3: Versión, verificación completa y merge

**Files:**
- Modify: `Cargo.toml` (2.2.0 → 2.3.0), `Cargo.lock` (regenerar), `plugins/brain/.claude-plugin/plugin.json` (2.3.0)

**Interfaces:**
- Consumes: todo lo anterior.
- Produces: release candidate compilado y verificado en rama `feat/web-grafo`.

- [ ] **Step 1: Subir versión**

`Cargo.toml` `version = "2.3.0"`, `plugin.json` `"version": "2.3.0"`, `cargo build -p brain-api` para regenerar `Cargo.lock`.

- [ ] **Step 2: Verificación completa del workspace**

Run: `cargo fmt --all --check && cargo clippy --workspace --all-targets -- -D warnings && cargo test --workspace 2>&1 | tail -5`
Expected: PASS completo.

- [ ] **Step 3: Verificar versión de plugin coincidente**

Run: `scripts/release-local.sh --check-only 2>&1 | tail -3` (si existe ese flag; si no, comprobar a mano que `plugin.json` y `Cargo.toml` dicen 2.3.0).
Expected: OK.

- [ ] **Step 4: Merge a main y cierre**

Merge de `feat/web-grafo` a `main` tras verificación. La instalación del binario en `~/.local/bin/brain` solo aplica a cambios de CLI; este cambio es de la web embebida en el binario, así que `cargo build --release` e instalar igualmente (la web se sirve desde el binario). Conservar backup del binario anterior.

- [ ] **Step 5: Commit de versión**

```bash
git add Cargo.toml Cargo.lock plugins/brain/.claude-plugin/plugin.json
git commit -m "chore(release): versión 2.3.0"
```
