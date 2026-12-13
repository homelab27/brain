"use strict";

const byId = (id) => document.getElementById(id);
const form = byId("search-form");
const query = byId("query");
const brain = byId("brain");
const kind = byId("kind");
const submit = byId("submit");
const results = byId("results");
const count = byId("count");
const status = byId("status");
const detail = byId("detail");
const theme = byId("theme");
const kinds = new Map(Array.from(kind.options, ({ value, text }) => [value, text]));

let searchRequest;
let detailRequest;
let hasSearched = false;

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

async function search() {
  searchRequest?.abort();
  results.replaceChildren();
  count.textContent = "";
  count.removeAttribute("aria-label");
  const term = query.value.trim();
  if (!term) {
    showStatus("Escribe una consulta para empezar.");
    return;
  }
  hasSearched = true;
  const request = new AbortController();
  searchRequest = request;
  const base = `/data/brains/${encodeURIComponent(brain.value)}`;
  const parameters = new URLSearchParams({ q: term });
  if (kind.value) parameters.set("kind", kind.value);
  showStatus("Buscando…");
  try {
    const hits = await get(`${base}/search?${parameters}`, request.signal);
    if (request.signal.aborted) return;
    results.replaceChildren(...hits.map((hit) => resultCard(hit, base)));
    count.textContent = hits.length === 50 ? "50 mostrados" : String(hits.length);
    count.setAttribute("aria-label", `${hits.length} resultados mostrados`);
    showStatus(hits.length ? "" : "Sin resultados para esta búsqueda.");
  } catch (error) {
    if (!request.signal.aborted) showStatus(error.message);
  }
}

form.addEventListener("submit", (event) => {
  event.preventDefault();
  search();
});
for (const filter of [brain, kind]) {
  filter.addEventListener("change", () => {
    if (hasSearched) search();
  });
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
    showStatus("Escribe una consulta para empezar.");
  } catch (error) {
    brain.replaceChildren(new Option("No disponible"));
    showStatus(error.message);
  }
}

initialize();
