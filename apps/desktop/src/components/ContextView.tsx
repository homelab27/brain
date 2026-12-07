import type { ContextPack, ContextPackInfo } from "../types";
import { Icon } from "./Icons";

type Props = {
  task: string;
  budget: string;
  includeCode: boolean;
  busy: boolean;
  pack: ContextPack | null;
  packs: ContextPackInfo[];
  onTask: (value: string) => void;
  onBudget: (value: string) => void;
  onIncludeCode: (value: boolean) => void;
  onBuild: () => void;
  onOpenPack: (id: string) => void;
};

const BUDGETS = ["1k", "3k", "6k", "15k", "30k"];

export function ContextView({
  task,
  budget,
  includeCode,
  busy,
  pack,
  packs,
  onTask,
  onBudget,
  onIncludeCode,
  onBuild,
  onOpenPack,
}: Props) {
  return (
    <div className="context-layout">
      <section className="context-form">
        <header className="pane-header">
          <h2>Context Playground</h2>
        </header>
        <div className="form-body">
          <label className="field">
            <span>Tarea</span>
            <textarea
              value={task}
              onChange={(event) => onTask(event.target.value)}
              placeholder="Describe la tarea para la que necesitas contexto…"
              rows={5}
            />
          </label>
          <div className="field">
            <span>Presupuesto</span>
            <div className="segmented" role="group" aria-label="Presupuesto">
              {BUDGETS.map((value) => (
                <button
                  key={value}
                  className={budget === value ? "active" : ""}
                  onClick={() => onBudget(value)}
                  type="button"
                >
                  {value}
                </button>
              ))}
            </div>
          </div>
          <label className="switch-row">
            <input
              type="checkbox"
              checked={includeCode}
              onChange={(event) => onIncludeCode(event.target.checked)}
            />
            <span className="switch" aria-hidden="true" />
            <span>Incluir símbolos de código</span>
          </label>
          <button
            className="button primary block"
            onClick={onBuild}
            disabled={busy || !task.trim()}
          >
            {busy ? "Construyendo…" : "Construir pack"}
          </button>
        </div>

        <div className="history">
          <div className="history-head">
            <span className="section-label">Historial</span>
            <Icon name="clock" size={14} />
          </div>
          {packs.length === 0 && (
            <p className="history-empty">Los packs construidos aparecerán aquí.</p>
          )}
          {packs.map((entry) => (
            <button
              key={entry.id}
              className={`history-row${
                pack?.id === entry.id ? " selected" : ""
              }`}
              onClick={() => onOpenPack(entry.id)}
            >
              <span className="history-task">{entry.task}</span>
              <span className="history-meta">
                {entry.estimated_tokens}/{entry.budget_tokens}
              </span>
            </button>
          ))}
        </div>
      </section>

      <section className="context-output">
        {pack ? (
          <>
            <header className="pack-header">
              <div>
                <h1>{pack.task}</h1>
                <p className="pack-subtitle">
                  {pack.created_at.slice(0, 16).replace("T", " · ")}
                </p>
              </div>
              <div className="pack-metrics">
                <span className="metric">
                  <strong>{pack.estimated_tokens}</strong>
                  <span>de {pack.budget_tokens} tokens</span>
                </span>
                <span className="metric">
                  <strong>{pack.constraints.length}</strong>
                  <span>restricciones</span>
                </span>
                {pack.over_budget && (
                  <span className="badge danger">Excedido</span>
                )}
              </div>
            </header>

            {pack.warnings.length > 0 && (
              <div className="warning-block">
                <Icon name="warning" size={16} />
                <div>
                  {pack.warnings.map((warning) => (
                    <p key={warning}>{warning}</p>
                  ))}
                </div>
              </div>
            )}

            <section className="pack-section">
              <h2>
                <Icon name="shield" size={15} /> Restricciones
                <span className="count">{pack.constraints.length}</span>
              </h2>
              {pack.constraints.length === 0 && (
                <p className="section-empty">Sin restricciones aplicables.</p>
              )}
              {pack.constraints.map((item) => (
                <div className="constraint-row" key={item.id}>
                  <div className="row-top">
                    <span className="kind">{item.kind}</span>
                    <span className="title">{item.title}</span>
                    <span className="badge positive">{item.status}</span>
                  </div>
                  {item.summary && <p>{item.summary}</p>}
                </div>
              ))}
            </section>

            <section className="pack-section">
              <h2>
                <Icon name="knowledge" size={15} /> Conocimiento
                <span className="count">{pack.knowledge.length}</span>
              </h2>
              {pack.knowledge.length === 0 && (
                <p className="section-empty">Sin conocimiento incluido.</p>
              )}
              {pack.knowledge.map((item) => (
                <div className="knowledge-row" key={item.id}>
                  <span className="score">{item.score.toFixed(3)}</span>
                  <div className="row-top">
                    <span className="kind">{item.kind}</span>
                    <span className="title">{item.title}</span>
                    <span className="badge muted">{item.status}</span>
                  </div>
                  {item.summary && <p>{item.summary}</p>}
                </div>
              ))}
            </section>

            <section className="pack-section">
              <h2>
                <Icon name="code" size={15} /> Código
                <span className="count">{pack.code.length}</span>
              </h2>
              {pack.code.length === 0 && (
                <p className="section-empty">Sin símbolos de código.</p>
              )}
              {pack.code.map((item) => (
                <div className="code-row" key={item.id}>
                  <span className="kind">{item.kind}</span>
                  <span className="title">{item.title}</span>
                  <span className="path">{item.path}</span>
                </div>
              ))}
            </section>

            {pack.excluded.length > 0 && (
              <details className="excluded">
                <summary>
                  Omitidos por presupuesto ({pack.excluded.length})
                </summary>
                <ul>
                  {pack.excluded.map((entry) => (
                    <li key={entry.id}>
                      {entry.title} — {entry.reason}
                    </li>
                  ))}
                </ul>
              </details>
            )}
          </>
        ) : (
          <div className="empty-state detail-empty">
            <Icon name="context" size={24} />
            <strong>Construye un Context Pack</strong>
            <p>
              Brain combinará restricciones, conocimiento y código dentro del
              presupuesto elegido.
            </p>
          </div>
        )}
      </section>
    </div>
  );
}
