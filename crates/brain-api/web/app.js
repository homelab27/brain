"use strict";

const byId = (id) => document.getElementById(id);
const form = byId("search-form");
const query = byId("query");
const brain = byId("brain");
const kind = byId("kind");
const submit = byId("submit");
const results = byId("results");
const catalog = byId("catalog");
const heading = byId("results-heading");
const backToCatalog = byId("back-to-catalog");
const count = byId("count");
const countLabel = byId("count-label");
const statusNode = byId("status");
const detail = byId("detail");
const navSearchForm = byId("nav-search-form");
const navSearch = byId("nav-search");
const catalogSection = byId("catalogo");
const kinds = new Map(Array.from(kind.options, ({ value, text }) => [value, text]));
const groupLabels = new Map(Array.from(kind.options, ({ value, dataset }) => [value, dataset.group]));
const viewButtons = Array.from(document.querySelectorAll("[data-view]"));

let listRequest;
let detailRequest;
let currentQuery = "";
let currentView = "cards";
let lastHits = [];
let lastBase = "";
let searching = false;
let graphRequest;

function showStatus(message) {
  statusNode.textContent = message;
  statusNode.hidden = !message;
}

async function get(path, signal) {
  const response = await fetch(path, { signal });
  if (!response.ok) {
    const body = await response.json().catch(() => null);
    throw new Error(body?.message || "No se pudo consultar Brain.");
  }
  return response.json();
}

function element(tag, className, value) {
  const node = document.createElement(tag);
  node.className = className;
  node.textContent = value;
  return node;
}

function kindClass(kind) {
  return `chip kind-${kind}`;
}

function resultCard(hit, base) {
  const button = element("button", "result shelf-card", "");
  button.type = "button";
  button.setAttribute("aria-haspopup", "dialog");
  const kindLabel = kinds.get(hit.kind) || hit.kind;
  const archived = hit.status === "archived";

  const top = element("span", "shelf-top", "");
  top.append(element("span", "shelf-owner", hit.slug || `Brain / ${kindLabel}`));
  top.append(element("span", "shelf-stars", archived ? "Archivado" : "Activo"));

  const spec = element("span", "shelf-spec", "");
  spec.append(element("span", kindClass(hit.kind), kindLabel));

  const foot = element("span", "shelf-foot", "");
  foot.append(element("span", archived ? "shelf-time" : "ok", archived ? "Archivado" : "✓ Disponible"));
  foot.append(element("span", "shelf-open", "Abrir →"));

  const desc = element("span", "shelf-desc", "");
  if (hit.snippet) {
    const fragments = hit.snippet.split(/»([^«]+)«/);
    fragments.forEach((text, index) => {
      desc.append(index % 2 ? element("mark", "", text) : text);
    });
  } else if (hit.summary) {
    desc.textContent = hit.summary;
  }

  button.append(top, element("span", "shelf-name", hit.title), desc, spec, foot);
  button.addEventListener("click", () => openDetail(base, hit.id));
  return button;
}

function resultTable(hits, base) {
  const wrap = element("div", "result-table-wrap", "");
  const table = document.createElement("table");
  table.className = "result-table";
  const thead = document.createElement("thead");
  const headRow = document.createElement("tr");
  for (const [label, className] of [["Tipo", ""], ["Título", ""], ["Slug", "col-slug"], ["Estado", ""]]) {
    const th = element("th", className, label);
    th.scope = "col";
    headRow.append(th);
  }
  thead.append(headRow);
  const tbody = document.createElement("tbody");
  for (const hit of hits) {
    const archived = hit.status === "archived";
    const kindLabel = kinds.get(hit.kind) || hit.kind;
    const row = document.createElement("tr");
    const kindCell = document.createElement("td");
    kindCell.append(element("span", kindClass(hit.kind), kindLabel));
    const titleCell = document.createElement("td");
    const titleButton = element("button", "table-title", hit.title);
    titleButton.type = "button";
    titleButton.setAttribute("aria-haspopup", "dialog");
    titleButton.addEventListener("click", () => openDetail(base, hit.id));
    titleCell.append(titleButton);
    const summaryText = hit.summary || (hit.snippet ? hit.snippet.replace(/[»«]/g, "") : "");
    if (summaryText) titleCell.append(element("span", "table-summary", summaryText));
    const slugCell = element("td", "table-slug col-slug", hit.slug || "—");
    const statusCell = document.createElement("td");
    statusCell.append(element("span", archived ? "table-status archived" : "table-status ok", archived ? "Archivado" : "Activo"));
    row.append(kindCell, titleCell, slugCell, statusCell);
    tbody.append(row);
  }
  table.append(thead, tbody);
  wrap.append(table);
  return wrap;
}

async function openDetail(base, id) {
  detailRequest?.abort();
  const request = new AbortController();
  detailRequest = request;
  byId("detail-kind").className = "chip";
  byId("detail-kind").textContent = "";
  byId("detail-slug").textContent = "";
  byId("detail-title").textContent = "Cargando…";
  byId("detail-summary").textContent = "";
  byId("detail-content").hidden = true;
  detail.showModal();
  try {
    const item = await get(`${base}/items/${encodeURIComponent(id)}`, request.signal);
    if (request.signal.aborted) return;
    byId("detail-kind").className = kindClass(item.kind);
    byId("detail-kind").textContent = kinds.get(item.kind) || item.kind;
    byId("detail-slug").textContent = [item.slug, ...item.tags].join(" · ");
    byId("detail-title").textContent = item.title;
    byId("detail-summary").textContent = item.summary;
    byId("detail-content").textContent = item.content;
    byId("detail-content").hidden = !item.content;
  } catch (error) {
    if (!request.signal.aborted) byId("detail-title").textContent = error.message;
  }
}

detail.addEventListener("close", () => detailRequest?.abort());

// --- Grafo de relaciones ---

// Simulación de fuerzas: repulsión O(n²), atracción de aristas y centrado.
// Pura: no muta entradas; devuelve [{x, y}] alineado con nodes.
function computeForces(nodes, edges, iterations) {
  const count = nodes.length;
  if (!count) return [];
  const k = 60;
  const k2 = k * k;
  const random = (seed) => {
    // Determinista: cuadrícula 12 columnas centrada en el lienzo.
    const columns = 12;
    return {
      x: 450 + ((seed % columns) - columns / 2 + 0.5) * 70,
      y: 260 + (Math.floor(seed / columns) - 6 + 0.5) * 70,
    };
  };
  const positions = nodes.map((_, seed) => random(seed));
  const index = new Map(nodes.map((node, i) => [node.id, i]));
  for (let step = 0; step < iterations; step++) {
    const fx = new Array(count).fill(0);
    const fy = new Array(count).fill(0);
    for (let first = 0; first < count; first++) {
      for (let second = first + 1; second < count; second++) {
        const dx = positions[first].x - positions[second].x;
        const dy = positions[first].y - positions[second].y;
        const distance = Math.max(Math.hypot(dx, dy), 1);
        const strength = k2 / distance;
        fx[first] += (dx / distance) * strength;
        fy[first] += (dy / distance) * strength;
        fx[second] -= (dx / distance) * strength;
        fy[second] -= (dy / distance) * strength;
      }
    }
    for (const edge of edges) {
      const first = index.get(edge.source);
      const second = index.get(edge.target);
      if (first === undefined || second === undefined) continue;
      const dx = positions[second].x - positions[first].x;
      const dy = positions[second].y - positions[first].y;
      const distance = Math.max(Math.hypot(dx, dy), 1);
      const strength = distance * distance / k;
      fx[first] += (dx / distance) * strength;
      fy[first] += (dy / distance) * strength;
      fx[second] -= (dx / distance) * strength;
      fy[second] -= (dy / distance) * strength;
    }
    for (let i = 0; i < count; i++) {
      // Centrado débil hacia el centro del lienzo; clamp evita divergencia.
      fx[i] += (450 - positions[i].x) * 0.01;
      fy[i] += (260 - positions[i].y) * 0.01;
      const cap = 30;
      const vx = Math.max(-cap, Math.min(cap, fx[i] * 0.85));
      const vy = Math.max(-cap, Math.min(cap, fy[i] * 0.85));
      positions[i].x = Math.max(20, Math.min(880, positions[i].x + vx));
      positions[i].y = Math.max(14, Math.min(506, positions[i].y + vy));
    }
  }
  return positions;
}

// Devuelve un SVG con el grafo, o null si no hay nodos.
function renderGraphSvg(data, base) {
  if (!data.nodes.length) return null;
  const svg = document.createElementNS("http://www.w3.org/2000/svg", "svg");
  svg.setAttribute("viewBox", "0 0 900 520");
  svg.setAttribute("role", "img");
  svg.classList.add("graph-view");

  const edgesGroup = document.createElementNS("http://www.w3.org/2000/svg", "g");
  const nodesGroup = document.createElementNS("http://www.w3.org/2000/svg", "g");
  const positions = computeForces(data.nodes, data.edges, 300);
  const index = new Map(data.nodes.map((node, i) => [node.id, i]));
  const degree = new Map(data.nodes.map((node) => [node.id, 0]));
  for (const edge of data.edges) {
    degree.set(edge.source, degree.get(edge.source) + 1);
    degree.set(edge.target, degree.get(edge.target) + 1);
  }

  for (const edge of data.edges) {
    const first = positions[index.get(edge.source)];
    const second = positions[index.get(edge.target)];
    if (!first || !second) continue;
    const line = document.createElementNS("http://www.w3.org/2000/svg", "line");
    line.setAttribute("x1", first.x);
    line.setAttribute("y1", first.y);
    line.setAttribute("x2", second.x);
    line.setAttribute("y2", second.y);
    line.setAttribute("class", "graph-edge");
    line.dataset.source = edge.source;
    line.dataset.target = edge.target;
    edgesGroup.append(line);
  }

  for (let i = 0; i < data.nodes.length; i++) {
    const node = data.nodes[i];
    const position = positions[i];
    const group = document.createElementNS("http://www.w3.org/2000/svg", "g");
    group.setAttribute("class", `graph-node kind-${node.kind}${node.status === "archived" ? " is-archived" : ""}`);
    group.dataset.id = node.id;
    group.setAttribute("transform", `translate(${position.x} ${position.y})`);
    const circle = document.createElementNS("http://www.w3.org/2000/svg", "circle");
    circle.setAttribute("r", 4 + (degree.get(node.id) || 0) * 2);
    const text = document.createElementNS("http://www.w3.org/2000/svg", "text");
    text.setAttribute("dx", 6);
    text.setAttribute("dy", 4);
    const title = node.title.length > 24 ? `${node.title.slice(0, 23)}…` : node.title;
    text.textContent = title;
    group.append(circle, text);
    group.setAttribute("tabindex", "0");
    group.setAttribute("role", "button");
    group.setAttribute("aria-label", node.title);
    group.addEventListener("click", () => openDetail(base, node.id));
    group.addEventListener("keydown", (event) => {
      if (event.key === "Enter" || event.key === " ") {
        event.preventDefault();
        openDetail(base, node.id);
      }
    });
    group.addEventListener("pointerenter", () => highlight(node.id, true));
    group.addEventListener("pointerleave", () => highlight(node.id, false));
    nodesGroup.append(group);
  }

  function highlight(id, on) {
    for (const group of nodesGroup.children) {
      const neighbor =
        group.dataset.id === id ||
        data.edges.some(
          (edge) =>
            (edge.source === id && edge.target === group.dataset.id) ||
            (edge.target === id && edge.source === group.dataset.id),
        );
      group.classList.toggle("dim", on && !neighbor);
      group.classList.toggle("lit", on && group.dataset.id === id);
    }
    for (const line of edgesGroup.children) {
      const touched = line.dataset.source === id || line.dataset.target === id;
      line.classList.toggle("lit", on && touched);
      line.classList.toggle("dim", on && !touched);
    }
  }

  svg.append(edgesGroup, nodesGroup);
  return svg;
}

function renderGraph(data, base) {
  const svg = renderGraphSvg(data, base);
  if (!svg) {
    showStatus("Sin relaciones que mostrar.");
    results.replaceChildren();
    return;
  }
  showStatus("");
  results.className = "result-list graph-wrap";
  results.replaceChildren(svg);
}

function renderCatalog(entries, base) {
  const groups = new Map();
  for (const entry of entries) {
    if (!groups.has(entry.kind)) groups.set(entry.kind, []);
    groups.get(entry.kind).push(entry);
  }

  const cards = document.createDocumentFragment();
  for (const key of new Set([...groupLabels.keys(), ...groups.keys()])) {
    const items = groups.get(key);
    if (!items) continue;
    const group = element("section", "catalog-group", "");
    const label = element("h3", "catalog-heading", groupLabels.get(key) || key);
    label.id = `catalog-group-${key}`;
    label.append(element("span", "count", String(items.length)));
    group.setAttribute("aria-labelledby", label.id);
    let list;
    if (currentView === "table") {
      list = resultTable(items, base);
    } else {
      list = element("div", "result-list shelf-grid", "");
      for (const entry of items) list.append(resultCard(entry, base));
    }
    group.append(label, list);
    cards.append(group);
  }
  catalog.replaceChildren(cards);
}

function renderEntries() {
  results.replaceChildren();
  catalog.replaceChildren();
  results.className = currentView === "table" ? "result-list" : "result-list shelf-grid";
  if (searching) {
    if (currentView === "table") {
      if (lastHits.length) results.append(resultTable(lastHits, lastBase));
    } else {
      results.replaceChildren(...lastHits.map((hit) => resultCard(hit, lastBase)));
    }
  } else {
    renderCatalog(lastHits, lastBase);
  }
}

function setView(view) {
  currentView = ["cards", "table", "graph"].includes(view) ? view : "cards";
  for (const button of viewButtons) {
    const active = button.dataset.view === currentView;
    button.classList.toggle("on", active);
    button.setAttribute("aria-pressed", String(active));
  }
  try {
    localStorage.setItem("brain-view", currentView);
  } catch {
    // La vista sigue activa en la página actual.
  }
  if (lastBase) loadEntries();
}

function syncQuery(value) {
  query.value = value;
  if (navSearch) navSearch.value = value;
}

async function loadEntries() {
  listRequest?.abort();
  graphRequest?.abort();
  results.replaceChildren();
  catalog.replaceChildren();
  count.textContent = "0";
  countLabel.textContent = "resultados";
  count.removeAttribute("aria-label");
  searching = Boolean(currentQuery);
  heading.textContent = currentView === "graph" ? "Grafo" : (searching ? "Resultados" : "Catálogo");
  backToCatalog.hidden = !searching || currentView === "graph";
  const request = new AbortController();
  listRequest = request;
  const base = `/data/brains/${encodeURIComponent(brain.value)}`;

  if (currentView === "graph") {
    showStatus("Cargando grafo…");
    try {
      const data = await get(`${base}/graph`, request.signal);
      if (request.signal.aborted) return;
      lastBase = base;
      renderGraph(data, base);
      count.textContent = String(data.nodes.length);
      count.setAttribute("aria-label", `${data.nodes.length} nodos en el grafo`);
      countLabel.textContent = `nodos · ${data.edges.length} relaciones`;
    } catch (error) {
      if (!request.signal.aborted) showStatus(error.message);
    }
    return;
  }

  const parameters = new URLSearchParams();
  if (searching) parameters.set("q", currentQuery);
  if (kind.value) parameters.set("kind", kind.value);
  showStatus(searching ? "Buscando…" : "Cargando catálogo…");
  try {
    const path = searching ? "search" : "items";
    const hits = await get(`${base}/${path}?${parameters}`, request.signal);
    if (request.signal.aborted) return;
    lastHits = hits;
    lastBase = base;
    renderEntries();
    count.textContent = String(hits.length);
    count.setAttribute("aria-label", `${hits.length} registros mostrados`);
    countLabel.textContent = searching && hits.length === 50 ? "mostrados" : (searching ? "resultados" : "registros en el catálogo");
    const emptyMessage = searching ? "Sin resultados para esta búsqueda." : "No hay registros para mostrar.";
    showStatus(hits.length ? "" : emptyMessage);
  } catch (error) {
    if (!request.signal.aborted) showStatus(error.message);
  }
}

function runSearch(value, { scroll = true } = {}) {
  currentQuery = value.trim();
  syncQuery(value);
  loadEntries();
  if (scroll) catalogSection?.scrollIntoView({ behavior: "smooth", block: "start" });
}

form.addEventListener("submit", (event) => {
  event.preventDefault();
  runSearch(query.value);
});

navSearchForm?.addEventListener("submit", (event) => {
  event.preventDefault();
  runSearch(navSearch.value);
});

document.querySelectorAll("[data-example]").forEach((link) => {
  link.addEventListener("click", (event) => {
    event.preventDefault();
    runSearch(link.dataset.example);
  });
});

byId("search-fab")?.addEventListener("click", (event) => {
  event.preventDefault();
  form.scrollIntoView({ behavior: "smooth", block: "center" });
  query.focus({ preventScroll: true });
});

backToCatalog.addEventListener("click", () => {
  currentQuery = "";
  syncQuery("");
  kind.value = "";
  loadEntries();
  heading.focus();
});
brain.addEventListener("change", () => {
  currentQuery = "";
  syncQuery("");
  kind.value = "";
  loadEntries();
});
kind.addEventListener("change", loadEntries);

for (const button of viewButtons) {
  button.addEventListener("click", () => setView(button.dataset.view));
}
try {
  const savedView = localStorage.getItem("brain-view");
  if (["table", "cards", "graph"].includes(savedView)) currentView = savedView;
} catch {
  // Vista por defecto.
}
for (const button of viewButtons) {
  const active = button.dataset.view === currentView;
  button.classList.toggle("on", active);
  button.setAttribute("aria-pressed", String(active));
}

async function initialize() {
  try {
    const data = await get("/data/brains");
    brain.replaceChildren(...data.brains.map(({ name, slug }) => new Option(name, slug)));
    if (!data.brains.length) {
      brain.append(new Option("Sin brains activos"));
      showStatus("Crea un brain desde el CLI para empezar.");
      return;
    }
    if (data.selected) brain.value = data.selected;
    for (const control of [brain, kind, query, submit]) control.disabled = false;
    const initialQuery = new URLSearchParams(location.search).get("q");
    if (initialQuery) {
      currentQuery = initialQuery.trim();
      syncQuery(initialQuery);
    }
    loadEntries();
  } catch (error) {
    brain.replaceChildren(new Option("No disponible"));
    showStatus(error.message);
  }
}

initialize();
