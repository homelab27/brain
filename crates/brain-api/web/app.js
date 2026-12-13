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
const status = byId("status");
const detail = byId("detail");
const theme = byId("theme");
const kinds = new Map(Array.from(kind.options, ({ value, text }) => [value, text]));
const groupLabels = new Map(Array.from(kind.options, ({ value, dataset }) => [value, dataset.group]));

let listRequest;
let detailRequest;
let currentQuery = "";

byId("footer-year").textContent = String(new Date().getFullYear());

function setTheme(dark) {
  document.documentElement.dataset.theme = dark ? "dark" : "light";
  theme.textContent = dark ? "Modo claro" : "Modo oscuro";
  theme.setAttribute("aria-pressed", String(dark));
}

const preferredTheme = matchMedia("(prefers-color-scheme: dark)");
function savedTheme() {
  try {
    return localStorage.getItem("brain-theme");
  } catch {
    return null;
  }
}
const initialTheme = savedTheme();
setTheme(initialTheme === "dark" || (!initialTheme && preferredTheme.matches));
preferredTheme.addEventListener("change", ({ matches }) => {
  if (!savedTheme()) setTheme(matches);
});
theme.addEventListener("click", () => {
  const dark = document.documentElement.dataset.theme !== "dark";
  setTheme(dark);
  try {
    localStorage.setItem("brain-theme", dark ? "dark" : "light");
  } catch {
    // El tema sigue activo en la página actual.
  }
});

function showStatus(message) {
  status.textContent = message;
  status.hidden = !message;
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

function resultCard(hit, base) {
  const row = document.createElement("li");
  const button = element("button", "result", "");
  button.type = "button";
  button.setAttribute("aria-haspopup", "dialog");
  const top = element("span", "result-top", "");
  top.append(element("span", "chip", kinds.get(hit.kind) || hit.kind));
  if (hit.status === "archived") {
    top.append(element("span", "chip archived", "Archivado"));
  }
  top.append(element("span", "slug", hit.slug));
  button.append(top, element("span", "result-title", hit.title));
  if (hit.snippet) {
    const snippet = element("span", "result-snippet", "");
    const fragments = hit.snippet.split(/»([^«]+)«/);
    fragments.forEach((text, index) => {
      snippet.append(index % 2 ? element("mark", "", text) : text);
    });
    button.append(snippet);
  } else if (hit.summary) {
    button.append(element("span", "result-snippet", hit.summary));
  }
  button.addEventListener("click", () => openDetail(base, hit.id));
  row.append(button);
  return row;
}

async function openDetail(base, id) {
  detailRequest?.abort();
  const request = new AbortController();
  detailRequest = request;
  byId("detail-kind").textContent = "";
  byId("detail-slug").textContent = "";
  byId("detail-title").textContent = "Cargando…";
  byId("detail-summary").textContent = "";
  byId("detail-content").hidden = true;
  detail.showModal();
  try {
    const item = await get(`${base}/items/${encodeURIComponent(id)}`, request.signal);
    if (request.signal.aborted) return;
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
    const label = element("h3", "", groupLabels.get(key) || key);
    label.id = `catalog-group-${key}`;
    label.append(element("span", "count", String(items.length)));
    group.setAttribute("aria-labelledby", label.id);
    const list = element("ul", "result-list catalog-list", "");
    for (const entry of items) list.append(resultCard(entry, base));
    group.append(label, list);
    cards.append(group);
  }
  catalog.replaceChildren(cards);
}

async function loadEntries() {
  listRequest?.abort();
  results.replaceChildren();
  catalog.replaceChildren();
  count.textContent = "";
  count.removeAttribute("aria-label");
  const searching = Boolean(currentQuery);
  heading.textContent = searching ? "Resultados" : "Catálogo";
  backToCatalog.hidden = !searching;
  const request = new AbortController();
  listRequest = request;
  const base = `/data/brains/${encodeURIComponent(brain.value)}`;
  const parameters = new URLSearchParams();
  if (searching) parameters.set("q", currentQuery);
  if (kind.value) parameters.set("kind", kind.value);
  showStatus(searching ? "Buscando…" : "Cargando catálogo…");
  try {
    const path = searching ? "search" : "items";
    const hits = await get(`${base}/${path}?${parameters}`, request.signal);
    if (request.signal.aborted) return;
    if (searching) {
      results.replaceChildren(...hits.map((hit) => resultCard(hit, base)));
    } else {
      renderCatalog(hits, base);
    }
    count.textContent = searching && hits.length === 50 ? "50 mostrados" : String(hits.length);
    count.setAttribute("aria-label", `${hits.length} registros mostrados`);
    const emptyMessage = searching ? "Sin resultados para esta búsqueda." : "No hay registros para mostrar.";
    showStatus(hits.length ? "" : emptyMessage);
  } catch (error) {
    if (!request.signal.aborted) showStatus(error.message);
  }
}

form.addEventListener("submit", (event) => {
  event.preventDefault();
  currentQuery = query.value.trim();
  loadEntries();
});
backToCatalog.addEventListener("click", () => {
  currentQuery = "";
  query.value = "";
  kind.value = "";
  loadEntries();
  heading.focus();
});
brain.addEventListener("change", () => {
  currentQuery = "";
  query.value = "";
  kind.value = "";
  loadEntries();
});
kind.addEventListener("change", loadEntries);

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
    loadEntries();
  } catch (error) {
    brain.replaceChildren(new Option("No disponible"));
    showStatus(error.message);
  }
}

initialize();
