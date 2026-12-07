import { useEffect, useRef, useState } from "react";

import { ConnectionScreen } from "./components/ConnectionScreen";
import { ContextView } from "./components/ContextView";
import { Icon, LogoMark } from "./components/Icons";
import { KnowledgeView } from "./components/KnowledgeView";
import type {
  Brain,
  ContextPack,
  ContextPackInfo,
  Item,
  SearchHit,
} from "./types";

const DEFAULT_URL = "http://127.0.0.1:8787";
type View = "knowledge" | "context";

export default function App() {
  const [baseUrl, setBaseUrl] = useState(
    () => localStorage.getItem("brain.baseUrl") ?? DEFAULT_URL,
  );
  const [token, setToken] = useState(
    () => localStorage.getItem("brain.token") ?? "",
  );
  const [connected, setConnected] = useState(false);
  const [brains, setBrains] = useState<Brain[]>([]);
  const [brain, setBrain] = useState("");
  const [items, setItems] = useState<Item[]>([]);
  const [hits, setHits] = useState<SearchHit[]>([]);
  const [query, setQuery] = useState("");
  const [item, setItem] = useState<Item | null>(null);
  const [message, setMessage] = useState("Conecta con la API local de Brain");
  const [error, setError] = useState(false);
  const [busy, setBusy] = useState(false);
  const [view, setView] = useState<View>("knowledge");
  const [contextTask, setContextTask] = useState("");
  const [budget, setBudget] = useState("6k");
  const [includeCode, setIncludeCode] = useState(true);
  const [pack, setPack] = useState<ContextPack | null>(null);
  const [packs, setPacks] = useState<ContextPackInfo[]>([]);
  const searchRef = useRef<HTMLInputElement>(null);

  const normalizedBase = baseUrl.replace(/\/$/, "");
  const currentBrain = brains.find((entry) => entry.slug === brain);

  function fail(cause: unknown) {
    setError(true);
    setMessage(cause instanceof Error ? cause.message : String(cause));
  }

  function succeed(next: string) {
    setError(false);
    setMessage(next);
  }

  async function request<T>(path: string, init?: RequestInit): Promise<T> {
    const headers: Record<string, string> = {
      Authorization: `Bearer ${token}`,
      ...(init?.headers as Record<string, string> | undefined),
    };
    if (init?.body) {
      headers["Content-Type"] = "application/json";
    }
    const response = await fetch(`${normalizedBase}${path}`, {
      ...init,
      headers,
    });
    if (!response.ok) {
      throw new Error(`${response.status}: ${await response.text()}`);
    }
    return (await response.json()) as T;
  }

  useEffect(() => {
    function onKey(event: KeyboardEvent) {
      if ((event.metaKey || event.ctrlKey) && event.key.toLowerCase() === "k") {
        event.preventDefault();
        searchRef.current?.focus();
      }
    }
    window.addEventListener("keydown", onKey);
    return () => window.removeEventListener("keydown", onKey);
  }, []);

  useEffect(() => {
    if (items.length > 0 && !item) {
      setItem(items[0]);
    }
  }, [items, item]);

  async function loadPacks(slug: string) {
    try {
      setPacks(
        await request<ContextPackInfo[]>(
          `/api/v1/brains/${encodeURIComponent(slug)}/context/packs?limit=10`,
        ),
      );
    } catch {
      setPacks([]);
    }
  }

  async function loadItems(slug: string) {
    try {
      setBrain(slug);
      setHits([]);
      setItem(null);
      setPack(null);
      const loaded = await request<Item[]>(
        `/api/v1/brains/${encodeURIComponent(slug)}/items?limit=50`,
      );
      setItems(loaded);
      await loadPacks(slug);
      succeed(`${loaded.length} items cargados`);
    } catch (cause) {
      fail(cause);
    }
  }

  async function connect() {
    setBusy(true);
    try {
      const health = await fetch(`${normalizedBase}/api/v1/health`).then(
        (response) => response.json(),
      );
      if (!health.ok) {
        throw new Error("La API no responde");
      }
      const list = await request<Brain[]>("/api/v1/brains");
      setBrains(list);
      setConnected(true);
      localStorage.setItem("brain.baseUrl", baseUrl);
      localStorage.setItem("brain.token", token);
      if (list.length > 0) {
        await loadItems(list[0].slug);
      }
      succeed(`Conectado · ${list.length} brains`);
    } catch (cause) {
      setConnected(false);
      fail(cause);
    } finally {
      setBusy(false);
    }
  }

  async function search(event: React.FormEvent) {
    event.preventDefault();
    if (!brain || !query.trim()) {
      return;
    }
    setBusy(true);
    try {
      const results = await request<SearchHit[]>(
        `/api/v1/brains/${encodeURIComponent(brain)}/search?q=${encodeURIComponent(query)}`,
      );
      setHits(results);
      succeed(`${results.length} resultados para “${query}”`);
      if (results.length > 0) {
        await openItem(results[0].slug);
      }
    } catch (cause) {
      fail(cause);
    } finally {
      setBusy(false);
    }
  }

  async function openItem(slug: string) {
    try {
      const detail = await request<Item>(
        `/api/v1/brains/${encodeURIComponent(brain)}/items/${encodeURIComponent(slug)}`,
      );
      setItem(detail);
    } catch (cause) {
      fail(cause);
    }
  }

  async function buildContext() {
    if (!brain || !contextTask.trim()) {
      return;
    }
    setBusy(true);
    try {
      const budgetTokens = budget.endsWith("k")
        ? Number.parseInt(budget) * 1000
        : Number.parseInt(budget);
      const result = await request<ContextPack>(
        `/api/v1/brains/${encodeURIComponent(brain)}/context`,
        {
          method: "POST",
          body: JSON.stringify({
            task: contextTask,
            budget_tokens: budgetTokens,
            include_code: includeCode,
          }),
        },
      );
      setPack(result);
      succeed(
        `Pack ${result.id.slice(0, 8)} · ${result.estimated_tokens}/${result.budget_tokens} tokens`,
      );
      await loadPacks(brain);
    } catch (cause) {
      fail(cause);
    } finally {
      setBusy(false);
    }
  }

  async function openPack(id: string) {
    try {
      setPack(
        await request<ContextPack>(
          `/api/v1/brains/${encodeURIComponent(brain)}/context/packs/${id}`,
        ),
      );
    } catch (cause) {
      fail(cause);
    }
  }

  function disconnect() {
    setConnected(false);
    setItem(null);
    setHits([]);
    setItems([]);
    setPack(null);
    setPacks([]);
    setMessage("Desconectado");
  }

  if (!connected) {
    return (
      <ConnectionScreen
        baseUrl={baseUrl}
        token={token}
        busy={busy}
        message={message}
        error={error}
        onBaseUrl={setBaseUrl}
        onToken={setToken}
        onConnect={connect}
      />
    );
  }

  return (
    <main className="app-shell">
      <header className="toolbar">
        <div className="toolbar-brand">
          <LogoMark size={22} />
          <span>Brain</span>
        </div>
        <span className="toolbar-divider" />
        <select
          className="brain-picker"
          value={brain}
          onChange={(event) => loadItems(event.target.value)}
          aria-label="Brain"
        >
          {brains.map((entry) => (
            <option key={entry.id} value={entry.slug}>
              {entry.name}
            </option>
          ))}
        </select>
        <div className="segmented view-switch" role="tablist">
          <button
            role="tab"
            aria-selected={view === "knowledge"}
            className={view === "knowledge" ? "active" : ""}
            onClick={() => setView("knowledge")}
          >
            Conocimiento
          </button>
          <button
            role="tab"
            aria-selected={view === "context"}
            className={view === "context" ? "active" : ""}
            onClick={() => setView("context")}
          >
            Contexto
          </button>
        </div>
        {view === "knowledge" ? (
          <form className="search-field" onSubmit={search}>
            <Icon name="search" size={15} />
            <input
              ref={searchRef}
              value={query}
              onChange={(event) => setQuery(event.target.value)}
              placeholder="Buscar en el conocimiento"
              aria-label="Buscar"
            />
            <kbd>⌘K</kbd>
          </form>
        ) : (
          <span className="toolbar-fill" />
        )}
        <span className="connection-dot ok" title="API local conectada" />
        <button
          className="icon-button"
          title="Desconectar"
          onClick={disconnect}
        >
          <Icon name="power" size={16} />
        </button>
      </header>

      <div className="workspace">
        <aside className="sidebar">
          <nav className="nav">
            <span className="section-label">Biblioteca</span>
            <button
              className={`nav-item${view === "knowledge" ? " active" : ""}`}
              onClick={() => setView("knowledge")}
            >
              <Icon name="knowledge" size={16} />
              Conocimiento
            </button>
            <button
              className={`nav-item${view === "context" ? " active" : ""}`}
              onClick={() => setView("context")}
            >
              <Icon name="context" size={16} />
              Contexto
            </button>
          </nav>
          <div className="sidebar-brain">
            <span className="section-label">Brain activo</span>
            <strong>{currentBrain?.name ?? brain}</strong>
            <span>
              {items.length} items · {packs.length} packs
            </span>
          </div>
          <div className="sidebar-footer">
            <span>Datos locales</span>
            <span className="local-pill">SQLite</span>
          </div>
        </aside>

        <section className="content">
          {view === "knowledge" ? (
            <KnowledgeView
              items={items}
              hits={hits}
              selected={item}
              onOpen={openItem}
            />
          ) : (
            <ContextView
              task={contextTask}
              budget={budget}
              includeCode={includeCode}
              busy={busy}
              pack={pack}
              packs={packs}
              onTask={setContextTask}
              onBudget={setBudget}
              onIncludeCode={setIncludeCode}
              onBuild={buildContext}
              onOpenPack={openPack}
            />
          )}
        </section>
      </div>

      <footer className={`statusbar${error ? " danger" : ""}`}>
        <span>{message}</span>
        <span className="status-hint">
          {view === "knowledge" ? "⌘K buscar" : "API local · sin telemetría"}
        </span>
      </footer>
    </main>
  );
}
