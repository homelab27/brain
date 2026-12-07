import { useEffect, useState } from "react";

import type { Item, SearchHit } from "../types";
import { Icon } from "./Icons";
import { MarkdownView } from "./MarkdownView";
import { SourceView } from "./SourceView";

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

function trimDuplicateTitle(content: string, title: string) {
  const lines = content.split("\n");
  const index = lines.findIndex((line) => line.trim().length > 0);
  if (index < 0) return content;
  const heading = lines[index].trim();
  const normalize = (value: string) =>
    value.replace(/^#+\s*/, "").trim().toLowerCase();
  if (!heading.startsWith("# ")) return content;
  if (normalize(heading) !== normalize(title)) return content;
  lines.splice(index, 1);
  return lines.join("\n").replace(/^\s*\n/, "");
}

export function KnowledgeView({ items, hits, selected, onOpen }: Props) {
  const list: (Item | SearchHit)[] = hits.length > 0 ? hits : items;
  const searching = hits.length > 0;
  const [mode, setMode] = useState<"rendered" | "source">("rendered");

  useEffect(() => {
    setMode("rendered");
  }, [selected?.id]);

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
              <div className="detail-top">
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
                <div
                  className="segmented compact"
                  role="group"
                  aria-label="Vista del contenido"
                >
                  <button
                    className={mode === "rendered" ? "active" : ""}
                    onClick={() => setMode("rendered")}
                  >
                    Render
                  </button>
                  <button
                    className={mode === "source" ? "active" : ""}
                    onClick={() => setMode("source")}
                  >
                    Fuente
                  </button>
                </div>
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
            {mode === "rendered" ? (
              <MarkdownView
                content={
                  trimDuplicateTitle(selected.content, selected.title) ||
                  "_Sin contenido._"
                }
              />
            ) : (
              <SourceView text={selected.content} />
            )}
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
