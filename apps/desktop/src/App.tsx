import { useEffect, useState } from "react";

type Brain = {
  id: string;
  slug: string;
  name: string;
  status: string;
  description: string;
};

type Item = {
  id: string;
  slug: string;
  title: string;
  kind: string;
  card_type: string | null;
  status: string;
  priority: string;
  revision: number;
  summary: string;
  content: string;
  tags: string[];
  updated_at: string;
};

type SearchHit = {
  id: string;
  slug: string;
  title: string;
  kind: string;
  status: string;
  score: number;
  snippet: string;
};

type ContextItem = {
  id: string;
  kind: string;
  title: string;
  summary: string;
  content: string;
  score: number;
  status: string;
  tags: string[];
  path: string | null;
  reason: string;
};

type ContextPack = {
  id: string;
  brain: string;
  task: string;
  budget_tokens: number;
  estimated_tokens: number;
  over_budget: boolean;
  constraints: ContextItem[];
  knowledge: ContextItem[];
  code: ContextItem[];
  excluded: { id: string; title: string; reason: string }[];
  warnings: string[];
  created_at: string;
};

type ContextPackInfo = {
  id: string;
  task: string;
  budget_tokens: number;
  estimated_tokens: number;
  created_at: string;
};

const DEFAULT_URL = "http://127.0.0.1:8787";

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
  const [busy, setBusy] = useState(false);
  const [view, setView] = useState<"knowledge" | "context">("knowledge");
  const [contextTask, setContextTask] = useState("");
  const [budget, setBudget] = useState("6k");
  const [includeCode, setIncludeCode] = useState(true);
  const [pack, setPack] = useState<ContextPack | null>(null);
  const [packs, setPacks] = useState<ContextPackInfo[]>([]);

  const normalizedBase = baseUrl.replace(/\/$/, "");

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
    setBrain(slug);
    setHits([]);
    setItem(null);
    setPack(null);
    setItems(
      await request<Item[]>(
        `/api/v1/brains/${encodeURIComponent(slug)}/items?limit=50`,
      ),
    );
    await loadPacks(slug);
  }

  async function connect() {
    setBusy(true);
    try {
      const health = await fetch(`${normalizedBase}/api/v1/health`).then(
        (response) => response.json(),
      );
      if (!health.ok) {
        throw new Error("la API no responde");
      }
      const list = await request<Brain[]>("/api/v1/brains");
      setBrains(list);
      setConnected(true);
      localStorage.setItem("brain.baseUrl", baseUrl);
      localStorage.setItem("brain.token", token);
      if (list.length > 0) {
        await loadItems(list[0].slug);
      }
      setMessage(`Conectado: ${list.length} brains`);
    } catch (error) {
      setConnected(false);
      setMessage(error instanceof Error ? error.message : String(error));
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
      setMessage(`${results.length} resultados para "${query}"`);
      if (results.length > 0) {
        await openItem(results[0].slug);
      }
    } catch (error) {
      setMessage(error instanceof Error ? error.message : String(error));
    } finally {
      setBusy(false);
    }
  }

  async function openItem(slug: string) {
    const detail = await request<Item>(
      `/api/v1/brains/${encodeURIComponent(brain)}/items/${encodeURIComponent(slug)}`,
    );
    setItem(detail);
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
      setMessage(
        `Pack ${result.id.slice(0, 8)}: ${result.estimated_tokens}/${result.budget_tokens} tokens`,
      );
      await loadPacks(brain);
    } catch (error) {
      setMessage(error instanceof Error ? error.message : String(error));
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
    } catch (error) {
      setMessage(error instanceof Error ? error.message : String(error));
    }
  }

  if (!connected) {
    return (
      <main className="connect">
        <section className="panel">
          <h1>Brain</h1>
          <p>Conocimiento local-first. Conecta con la API de tu instalación.</p>
          <label>
            URL de la API
            <input value={baseUrl} onChange={(event) => setBaseUrl(event.target.value)} />
          </label>
          <label>
            Token
            <input
              type="password"
              value={token}
              onChange={(event) => setToken(event.target.value)}
              placeholder="contenido de ~/.brain/api.token"
            />
          </label>
          <button onClick={connect} disabled={busy || !token}>
            {busy ? "Conectando..." : "Conectar"}
          </button>
          <p className="message">{message}</p>
        </section>
      </main>
    );
  }

  const list = hits.length > 0 ? hits : items;
  return (
    <main className="app">
      <header>
        <div className="brand">Brain</div>
        <select value={brain} onChange={(event) => loadItems(event.target.value)}>
          {brains.map((entry) => (
            <option key={entry.id} value={entry.slug}>
              {entry.name} ({entry.slug})
            </option>
          ))}
        </select>
        <button
          className={view === "knowledge" ? "active" : "ghost"}
          onClick={() => setView("knowledge")}
        >
          Conocimiento
        </button>
        <button
          className={view === "context" ? "active" : "ghost"}
          onClick={() => setView("context")}
        >
          Contexto
        </button>
        {view === "knowledge" ? (
          <form onSubmit={search}>
            <input
              value={query}
              onChange={(event) => setQuery(event.target.value)}
              placeholder="Buscar en el conocimiento (BM25)"
            />
            <button type="submit" disabled={busy}>
              Buscar
            </button>
          </form>
        ) : (
          <span className="spacer" />
        )}
        <button
          className="ghost"
          onClick={() => {
            setConnected(false);
            setItem(null);
            setHits([]);
            setItems([]);
            setPack(null);
            setPacks([]);
          }}
        >
          Desconectar
        </button>
      </header>

      {view === "knowledge" ? (
        <div className="body">
          <aside>
            <h2>{hits.length > 0 ? "Resultados" : "Conocimiento"}</h2>
            <ul>
              {list.map((entry) => (
                <li key={entry.id}>
                  <button onClick={() => openItem(entry.slug)}>
                    <span className="kind">{entry.kind}</span>
                    <span className="title">{entry.title}</span>
                    {entry.status && <span className="status">{entry.status}</span>}
                  </button>
                </li>
              ))}
              {list.length === 0 && <li className="empty">Sin items.</li>}
            </ul>
          </aside>
          <section className="detail">
            {item ? (
              <>
                <div className="meta">
                  <span>{item.kind}</span>
                  {item.card_type && <span>{item.card_type}</span>}
                  <span>{item.status}</span>
                  <span>r{item.revision}</span>
                  <span>{item.priority}</span>
                </div>
                <h1>{item.title}</h1>
                <p className="slug">{item.slug}</p>
                {item.tags.length > 0 && (
                  <p className="tags">{item.tags.join(" · ")}</p>
                )}
                {item.summary && <p className="summary">{item.summary}</p>}
                <pre>{item.content}</pre>
              </>
            ) : (
              <p className="empty">Selecciona un item.</p>
            )}
          </section>
        </div>
      ) : (
        <div className="context-body">
          <aside className="context-side">
            <h2>Context Playground</h2>
            <textarea
              value={contextTask}
              onChange={(event) => setContextTask(event.target.value)}
              placeholder="Describe la tarea para construir el Context Pack..."
              rows={6}
            />
            <label>
              Presupuesto
              <select value={budget} onChange={(event) => setBudget(event.target.value)}>
                {["1k", "3k", "6k", "15k", "30k"].map((value) => (
                  <option key={value} value={value}>
                    {value}
                  </option>
                ))}
              </select>
            </label>
            <label className="check">
              <input
                type="checkbox"
                checked={includeCode}
                onChange={(event) => setIncludeCode(event.target.checked)}
              />
              Incluir código
            </label>
            <button onClick={buildContext} disabled={busy || !contextTask.trim()}>
              {busy ? "Construyendo..." : "Construir pack"}
            </button>
            <h3>Historial</h3>
            <ul className="history">
              {packs.map((entry) => (
                <li key={entry.id}>
                  <button onClick={() => openPack(entry.id)}>
                    <span>{entry.task}</span>
                    <span className="status">
                      {entry.estimated_tokens}/{entry.budget_tokens}
                    </span>
                  </button>
                </li>
              ))}
              {packs.length === 0 && <li className="empty">Sin packs.</li>}
            </ul>
          </aside>
          <section className="context-result">
            {pack ? (
              <>
                <div className="pack-head">
                  <h1>{pack.task}</h1>
                  <p>
                    {pack.estimated_tokens}/{pack.budget_tokens} tokens
                    {pack.over_budget && <strong> EXCEDIDO</strong>}
                  </p>
                </div>
                <h2>Restricciones ({pack.constraints.length})</h2>
                <ul className="pack-items">
                  {pack.constraints.map((entry) => (
                    <li key={entry.id}>
                      <span className="kind">{entry.kind}</span>
                      <span className="title">{entry.title}</span>
                      <span className="status">{entry.status}</span>
                      <p>{entry.summary}</p>
                    </li>
                  ))}
                </ul>
                <h2>Conocimiento ({pack.knowledge.length})</h2>
                <ul className="pack-items">
                  {pack.knowledge.map((entry) => (
                    <li key={entry.id}>
                      <span className="score">{entry.score.toFixed(4)}</span>
                      <span className="kind">{entry.kind}</span>
                      <span className="title">{entry.title}</span>
                      <span className="status">{entry.status}</span>
                      {entry.summary && <p>{entry.summary}</p>}
                    </li>
                  ))}
                </ul>
                <h2>Código ({pack.code.length})</h2>
                <ul className="pack-items">
                  {pack.code.map((entry) => (
                    <li key={entry.id}>
                      <span className="kind">{entry.kind}</span>
                      <span className="title">{entry.title}</span>
                      <span className="status">{entry.path}</span>
                    </li>
                  ))}
                </ul>
                {pack.warnings.length > 0 && (
                  <>
                    <h2>Avisos</h2>
                    <ul className="warnings">
                      {pack.warnings.map((warning) => (
                        <li key={warning}>{warning}</li>
                      ))}
                    </ul>
                  </>
                )}
                {pack.excluded.length > 0 && (
                  <>
                    <h2>Omitidos ({pack.excluded.length})</h2>
                    <ul className="warnings">
                      {pack.excluded.map((entry) => (
                        <li key={entry.id}>
                          {entry.title} ({entry.reason})
                        </li>
                      ))}
                    </ul>
                  </>
                )}
              </>
            ) : (
              <p className="empty">Construye un pack para ver su contenido.</p>
            )}
          </section>
        </div>
      )}
      <footer>{message}</footer>
    </main>
  );
}
