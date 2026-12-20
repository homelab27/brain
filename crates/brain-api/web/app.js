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
      positions[i].x = Math.max(-200, Math.min(1100, positions[i].x + vx));
      positions[i].y = Math.max(-200, Math.min(720, positions[i].y + vy));
    }
  }
  return positions;
}

const GRAPH_EDGE_STYLES = {
  related_to: { label: "Relacionado con", style: "edge-related" },
  wiki_link: { label: "Enlaza en el texto", style: "edge-wiki" },
  documents: { label: "Documenta", style: "edge-documents" },
  solves: { label: "Resuelve", style: "edge-solves" },
  supports: { label: "Apoya", style: "edge-supports" },
  contradicts: { label: "Contradice", style: "edge-contradicts" },
  supersedes: { label: "Sustituye", style: "edge-supersedes" },
  derived_from: { label: "Derivado de", style: "edge-derived" },
  governed_by: { label: "Regulado por", style: "edge-governed" },
};
const graphEdgeMeta = (type) => GRAPH_EDGE_STYLES[type] || GRAPH_EDGE_STYLES.related_to;

function fitGraph(svg, positions, zoomState) {
  if (!positions.length) return;
  const xs = positions.map((p) => p.x);
  const ys = positions.map((p) => p.y);
  const minX = Math.min(...xs) - 60, maxX = Math.max(...xs) + 60;
  const minY = Math.min(...ys) - 50, maxY = Math.max(...ys) + 40;
  const rect = svg.getBoundingClientRect();
  const width = Math.max(rect.width, 10);
  const height = Math.max(rect.height, 10);
  const scale = Math.min(width / (maxX - minX), height / (maxY - minY), 1.6);
  zoomState.k = Math.max(0.1, scale);
  zoomState.x = width / 2 - ((minX + maxX) / 2) * zoomState.k;
  zoomState.y = height / 2 - ((minY + maxY) / 2) * zoomState.k;
  svg.dataset.zoom = String(zoomState.k);
  svg.dataset.zoomX = String(zoomState.x);
  svg.dataset.zoomY = String(zoomState.y);
  applyGraphZoom(svg, zoomState);
}

function applyGraphZoom(svg, zoomState) {
  svg.setAttribute("viewBox", `${-zoomState.x / zoomState.k} ${-zoomState.y / zoomState.k} ${svg.clientWidth / zoomState.k} ${svg.clientHeight / zoomState.k}`);
  svg.querySelectorAll(".graph-label").forEach((text) => {
    text.style.fontSize = `${Math.max(10, Math.min(14, 11 / zoomState.k))}px`;
  });
}

// Devuelve un SVG con el grafo interactivo, o null si no hay nodos.
function renderGraphSvg(data, base) {
  if (!data.nodes.length) return null;
  const svg = document.createElementNS("http://www.w3.org/2000/svg", "svg");
  svg.setAttribute("viewBox", "0 0 900 520");
  svg.setAttribute("role", "application");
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
    const meta = graphEdgeMeta(edge.type);
    const path = document.createElementNS("http://www.w3.org/2000/svg", "path");
    // Curva cuadrática suave entre extremos.
    const mx = (first.x + second.x) / 2 - (second.y - first.y) * 0.12;
    const my = (first.y + second.y) / 2 + (second.x - first.x) * 0.12;
    path.setAttribute("d", `M${first.x} ${first.y} Q${mx} ${my} ${second.x} ${second.y}`);
    path.setAttribute("class", `graph-edge ${meta.style}`);
    path.dataset.source = edge.source;
    path.dataset.target = edge.target;
    path.dataset.type = edge.type;
    edgesGroup.append(path);
  }

  for (let i = 0; i < data.nodes.length; i++) {
    const node = data.nodes[i];
    const position = positions[i];
    const group = document.createElementNS("http://www.w3.org/2000/svg", "g");
    group.setAttribute(
      "class",
      `graph-node kind-${node.kind}${node.status !== "active" ? " is-archived" : ""}`,
    );
    group.dataset.id = node.id;
    group.setAttribute("transform", `translate(${position.x} ${position.y})`);
    const circle = document.createElementNS("http://www.w3.org/2000/svg", "circle");
    circle.setAttribute("r", 6 + (degree.get(node.id) || 0) * 1.5);
    const text = document.createElementNS("http://www.w3.org/2000/svg", "text");
    text.setAttribute("class", "graph-label");
    text.setAttribute("dx", 0);
    text.setAttribute("dy", 4);
    const title = node.title.length > 28 ? `${node.title.slice(0, 27)}…` : node.title;
    text.textContent = title;
    group.append(circle, text);
    group.setAttribute("tabindex", "0");
    group.setAttribute("role", "button");
    group.setAttribute("aria-label", node.title);
    group.addEventListener("click", () => openGraphCard(base, node.id));
    group.addEventListener("keydown", (event) => {
      if (event.key === "Enter" || event.key === " ") {
        event.preventDefault();
        openGraphCard(base, node.id);
      }
    });
    group.addEventListener("pointerenter", () => highlight(node.id, true));
    group.addEventListener("pointerleave", () => highlight(node.id, false));
    // Arrastrar el nodo individual.
    group.addEventListener("pointerdown", (event) => {
      event.stopPropagation();
      const start = { x: event.clientX, y: event.clientY, nx: position.x, ny: position.y };
      try { group.setPointerCapture(event.pointerId); } catch { /* dispatch sintético */ }
      group.classList.add("dragging");
      const move = (moveEvent) => {
        const scale = Number(svg.dataset.zoom) || 1;
        const dx = (moveEvent.clientX - start.x) / scale;
        const dy = (moveEvent.clientY - start.y) / scale;
        position.x = start.nx + dx;
        position.y = start.ny + dy;
        group.setAttribute("transform", `translate(${position.x} ${position.y})`);
        redrawEdgesFrom(node.id);
      };
      const up = () => {
        try { group.releasePointerCapture(event.pointerId); } catch { /* dispatch sintético */ }
        group.classList.remove("dragging");
        group.removeEventListener("pointermove", move);
        group.removeEventListener("pointerup", up);
      };
      group.addEventListener("pointermove", move);
      group.addEventListener("pointerup", up);
    });
    nodesGroup.append(group);
  }

  const zoomState = () => ({
    k: Number(svg.dataset.zoom) || 1,
    x: Number(svg.dataset.zoomX) || 0,
    y: Number(svg.dataset.zoomY) || 0,
  });
  const setZoom = (state) => {
    svg.dataset.zoom = String(state.k);
    svg.dataset.zoomX = String(state.x);
    svg.dataset.zoomY = String(state.y);
    applyGraphZoom(svg, state);
  };
  svg.addEventListener("wheel", (event) => {
    event.preventDefault();
    const rect = svg.getBoundingClientRect();
    const state = zoomState();
    const factor = event.deltaY < 0 ? 1.15 : 1 / 1.15;
    const pointer = { x: event.clientX - rect.left, y: event.clientY - rect.top };
    const world = { x: (pointer.x - state.x) / state.k, y: (pointer.y - state.y) / state.k };
    state.k = Math.max(0.08, Math.min(4, state.k * factor));
    state.x = pointer.x - world.x * state.k;
    state.y = pointer.y - world.y * state.k;
    setZoom(state);
    svg.dispatchEvent(new CustomEvent("graphzoom", { detail: { k: state.k } }));
  }, { passive: false });

  let pan = null;
  svg.addEventListener("pointerdown", (event) => {
    if (event.button !== 0) return;
    pan = { px: event.clientX, py: event.clientY, x: zoomState().x, y: zoomState().y };
    svg.setPointerCapture(event.pointerId);
    svg.classList.add("grabbing");
  });
  svg.addEventListener("pointermove", (event) => {
    if (!pan) return;
    const state = zoomState();
    state.x = pan.x + (event.clientX - pan.px);
    state.y = pan.y + (event.clientY - pan.py);
    setZoom(state);
  });
  svg.addEventListener("pointerup", (event) => {
    if (svg.releasePointerCapture) svg.releasePointerCapture(event.pointerId);
    pan = null;
    svg.classList.remove("grabbing");
  });

  svg.append(edgesGroup, nodesGroup);
  svg.dataset.zoom = "1";
  svg.dataset.zoomX = "0";
  svg.dataset.zoomY = "0";
  return svg;

  // Redibuja las aristas tocadas por un nodo arrastrado.
  function redrawEdgesFrom(id) {
    for (const path of edgesGroup.children) {
      if (path.dataset.source !== id && path.dataset.target !== id) continue;
      const first = positions[index.get(path.dataset.source)];
      const second = positions[index.get(path.dataset.target)];
      if (!first || !second) continue;
      const mx = (first.x + second.x) / 2 - (second.y - first.y) * 0.12;
      const my = (first.y + second.y) / 2 + (second.x - first.x) * 0.12;
      path.setAttribute("d", `M${first.x} ${first.y} Q${mx} ${my} ${second.x} ${second.y}`);
    }
  }
}

// Panel lateral de detalle del grafo: reutiliza el endpoint de item existente.
function openGraphCard(base, id) {
  const panel = document.getElementById("graph-card");
  if (!panel) {
    openDetail(base, id);
    return;
  }
  panel.replaceChildren();
  panel.hidden = false;
  panel.append(graphCardSkeleton("Cargando…"));
  const request = new AbortController();
  graphRequest?.abort();
  graphRequest = request;
  get(`${base}/items/${encodeURIComponent(id)}`, request.signal)
    .then((item) => {
      if (request.signal.aborted) return;
      panel.replaceChildren(graphCardBody(item, id));
    })
    .catch(() => {
      if (!request.signal.aborted) panel.replaceChildren(graphCardSkeleton("No se pudo cargar el registro."));
    });
}

function graphCardSkeleton(message) {
  const box = element("div", "graph-card-box", "");
  box.append(element("p", "graph-card-loading", message));
  return box;
}

function graphCardBody(item, id) {
  const box = element("div", "graph-card-box", "");
  const close = element("button", "graph-card-close", "×");
  close.type = "button";
  close.setAttribute("aria-label", "Cerrar panel");
  close.addEventListener("click", closeGraphCard);
  const chip = element("span", kindClass(item.kind), kinds.get(item.kind) || item.kind);
  const statusLabel = { archived: "Archivado", superseded: "Sustituido" }[item.status] || "Activo";
  const status = element("span", item.status === "active" ? "table-status ok" : "table-status archived", statusLabel);
  const head = element("div", "graph-card-meta", "");
  head.append(chip, status);
  box.append(close, head);
  const title = element("h3", "graph-card-title", item.title);
  box.append(title);
  if (item.summary) box.append(element("p", "graph-card-summary", item.summary));
  if (item.content) box.append(element("pre", "graph-card-content", item.content));
  const open = element("button", "graph-card-open", "Abrir ficha completa →");
  open.type = "button";
  open.addEventListener("click", () => openDetail(lastBase, id));
  box.append(open);
  return box;
}

function closeGraphCard() {
  const panel = document.getElementById("graph-card");
  if (panel) {
    panel.hidden = true;
    panel.replaceChildren();
  }
  graphRequest?.abort();
}

// Devuelve un contenedor con leyenda, controles de zoom y el SVG; null si no hay nodos.
function renderGraphView(data, base) {
  if (!data.nodes.length) return null;
  const wrap = element("div", "graph-frame", "");
  wrap.id = "graph-frame";

  const head = element("div", "graph-head", "");
  const heading = element("div", "graph-head-text", "");
  const label = element("p", "graph-title", "Red de conocimiento");
  label.id = "graph-heading";
  heading.append(label);
  const detail = element("p", "graph-detail", `${data.nodes.length} nodos · ${data.edges.length} relaciones`);
  heading.append(detail);
  const actions = element("div", "graph-actions", "");
  const zoomOut = element("button", "graph-zoom", "−");
  zoomOut.type = "button";
  zoomOut.setAttribute("aria-label", "Alejar");
  const zoomValue = element("span", "graph-zoom-value", "100%");
  const zoomIn = element("button", "graph-zoom", "+");
  zoomIn.type = "button";
  zoomIn.setAttribute("aria-label", "Acercar");
  const reset = element("button", "graph-zoom-reset", "⟲");
  reset.type = "button";
  reset.setAttribute("aria-label", "Ajustar el grafo a la vista");
  actions.append(zoomOut, zoomValue, zoomIn, reset);
  head.append(heading, actions);

  const layout = element("div", "graph-layout", "");
  const stage = element("div", "graph-stage", "");
  const hint = element("p", "graph-hint", "Arrastra para mover · rueda para acercar · click en nodo para ficha");
  const svg = renderGraphSvg(data, base);
  if (!svg) return null;
  stage.append(svg);
  layout.append(stage);

  const aside = element("aside", "graph-aside", "");
  aside.id = "graph-card";
  aside.hidden = true;
  layout.append(aside);

  const legendKinds = [...new Set(data.nodes.map((node) => node.kind))];
  const edgeTypes = [...new Set(data.edges.map((edge) => edge.type))];
  const legend = element("div", "graph-legend", "");
  const kindsTitle = element("p", "graph-legend-title", "Elementos");
  legend.append(kindsTitle);
  for (const kind of legendKinds) {
    const row = element("span", "graph-legend-row", "");
    row.append(element("i", `graph-dot kind-${kind}`, ""));
    row.append(document.createTextNode(kinds.get(kind) || kind));
    legend.append(row);
  }
  if (edgeTypes.length) {
    const edgesTitle = element("p", "graph-legend-title", "Relaciones");
    legend.append(edgesTitle);
    for (const type of edgeTypes) {
      const meta = graphEdgeMeta(type);
      const row = element("span", "graph-legend-row", "");
      const line = element("i", `graph-line ${meta.style}`, "");
      row.append(line);
      row.append(document.createTextNode(meta.label));
      legend.append(row);
    }
  }
  layout.append(legend);

  wrap.append(head, layout, hint);

  const zoomLabel = () => {
    zoomValue.textContent = `${Math.round((Number(svg.dataset.zoom) || 1) * 100)}%`;
  };
  const nudgeZoom = (factor) => {
    graphScaleTo(svg, factor, svg.getBoundingClientRect());
    zoomLabel();
  };
  zoomIn.addEventListener("click", () => nudgeZoom(1.2));
  zoomOut.addEventListener("click", () => nudgeZoom(1 / 1.2));
  reset.addEventListener("click", () => {
    fitGraph(svg, positionsFor(svg), { k: 1, x: 0, y: 0 });
    zoomLabel();
  });
  svg.addEventListener("graphzoom", zoomLabel);
  requestAnimationFrame(() => {
    fitGraph(svg, positionsFor(svg), { k: 1, x: 0, y: 0 });
    zoomLabel();
  });
  return wrap;
}

// Utilidades de zoom compartidas con los handlers del SVG.
function graphScaleTo(svg, factor, rect) {
  const state = {
    k: Number(svg.dataset.zoom) || 1,
    x: Number(svg.dataset.zoomX) || 0,
    y: Number(svg.dataset.zoomY) || 0,
  };
  const previous = state.k;
  state.k = Math.max(0.08, Math.min(4, state.k * factor));
  state.x = rect.width / 2 - (rect.width / 2 - state.x) * (state.k / previous);
  state.y = rect.height / 2 - (rect.height / 2 - state.y) * (state.k / previous);
  svg.dataset.zoom = String(state.k);
  svg.dataset.zoomX = String(state.x);
  svg.dataset.zoomY = String(state.y);
  applyGraphZoom(svg, state);
  return state.k;
}

function positionsFor(svg) {
  return Array.from(svg.querySelectorAll(".graph-node")).map((group) => {
    const [x, y] = (group.getAttribute("transform") || "translate(0 0)").match(/-?[\d.]+/g)?.map(Number) || [0, 0];
    return { x, y };
  });
}

function renderGraph(data, base) {
  const view = renderGraphView(data, base);
  if (!view) {
    showStatus("Sin relaciones que mostrar.");
    results.replaceChildren();
    return;
  }
  showStatus("");
  results.className = "result-list graph-wrap";
  results.replaceChildren(view);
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
