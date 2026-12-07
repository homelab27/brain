import type { Item, SearchHit } from "../types";
import { Icon } from "./Icons";

type Props = {
  items: Item[];
  hits: SearchHit[];
  selected: Item | null;
  onOpen: (slug: string) => void;
};

function Badge({
  children,
  tone = "neutral",
}: {
  children: React.ReactNode;
  tone?: string;
}) {
  return <span className={`badge ${tone}`}>{children}</span>;
}

function statusTone(status: string) {
  if (status === "verified" || status === "accepted" || status === "active") {
    return "positive";
  }
  if (status === "pending_review" || status === "proposed") {
    return "warning";
  }
  if (status === "deprecated" || status === "superseded") {
    return "muted";
  }
  return "neutral";
}

function priorityTone(priority: string) {
  if (priority === "critical") return "danger";
  if (priority === "high") return "warning";
  return "muted";
}

export function KnowledgeView({ items, hits, selected, onOpen }: Props) {
  const list: (Item | SearchHit)[] = hits.length > 0 ? hits : items;
  const searching = hits.length > 0;

  return (
    <div className="knowledge-layout">
      <section className="list-pane">
        <header className="pane-header">
          <h2>{searching ? "Resultados" : "Conocimiento"}</h2>
          <span className="count">{list.length}</span>
        </header>
        <div className="list-scroll">
          {list.length === 0 && (
            <div className="empty-state">
              <Icon name="knowledge" size={22} />
              <strong>{searching ? "Sin resultados" : "Biblioteca vacía"}</strong>
              <p>
                {searching
                  ? "Prueba con otra consulta o cambia el modo de búsqueda."
                  : "Guarda una memoria o importa documentación para empezar."}
              </p>
            </div>
          )}
          {list.map((entry) => {
            const hit = "snippet" in entry ? (entry as SearchHit) : null;
            return (
              <button
                key={entry.id}
                className={`list-row${selected?.id === entry.id ? " selected" : ""}`}
                onClick={() => onOpen(entry.slug)}
              >
                <span className={`kind-dot kind-${entry.kind}`} />
                <span className="row-copy">
                  <span className="row-title">{entry.title}</span>
                  <span className="row-meta">
                    {entry.kind}
                    {entry.status ? ` · ${entry.status}` : ""}
                  </span>
                  {hit?.snippet && (
                    <span className="row-snippet">{hit.snippet}</span>
                  )}
                </span>
                {hit && (
                  <span className="row-score">{hit.score.toFixed(3)}</span>
                )}
              </button>
            );
          })}
        </div>
      </section>

      <article className="detail-pane">
        {selected ? (
          <>
            <header className="detail-header">
              <div className="badges">
                <Badge tone="accent">
                  {selected.card_type
                    ? `${selected.kind}:${selected.card_type}`
                    : selected.kind}
                </Badge>
                <Badge tone={statusTone(selected.status)}>
                  {selected.status}
                </Badge>
                {selected.priority !== "normal" && (
                  <Badge tone={priorityTone(selected.priority)}>
                    {selected.priority}
                  </Badge>
                )}
                <span className="revision">r{selected.revision}</span>
              </div>
              <h1>{selected.title}</h1>
              <p className="detail-slug">{selected.slug}</p>
              {selected.tags.length > 0 && (
                <p className="detail-tags">{selected.tags.join(" · ")}</p>
              )}
            </header>
            {selected.summary && (
              <p className="summary-block">{selected.summary}</p>
            )}
            <div className="prose">{selected.content}</div>
            <footer className="detail-footer">
              Actualizado {selected.updated_at.slice(0, 10)}
            </footer>
          </>
        ) : (
          <div className="empty-state detail-empty">
            <Icon name="knowledge" size={24} />
            <strong>Selecciona un item</strong>
            <p>Su contenido aparecerá aquí.</p>
          </div>
        )}
      </article>
    </div>
  );
}
