import { LogoMark } from "./Icons";

type Props = {
  baseUrl: string;
  token: string;
  busy: boolean;
  message: string;
  error: boolean;
  onBaseUrl: (value: string) => void;
  onToken: (value: string) => void;
  onConnect: () => void;
};

export function ConnectionScreen({
  baseUrl,
  token,
  busy,
  message,
  error,
  onBaseUrl,
  onToken,
  onConnect,
}: Props) {
  return (
    <main className="connect-screen">
      <section className="connect-card">
        <div className="connect-brand">
          <LogoMark size={44} />
          <div>
            <h1>Brain</h1>
            <p>Conocimiento local-first</p>
          </div>
        </div>
        <p className="connect-copy">
          Conecta con la API local para abrir tu biblioteca y construir contexto
          para tus agentes.
        </p>
        <form
          className="connect-form"
          onSubmit={(event) => {
            event.preventDefault();
            onConnect();
          }}
        >
        <label className="field">
          <span>URL de la API</span>
          <input
            value={baseUrl}
            onChange={(event) => onBaseUrl(event.target.value)}
            spellCheck={false}
            autoCapitalize="off"
            autoCorrect="off"
          />
        </label>
        <label className="field">
          <span>Token</span>
          <input
            type="password"
            value={token}
            onChange={(event) => onToken(event.target.value)}
            placeholder="Contenido de ~/.brain/api.token"
            spellCheck={false}
          />
        </label>
        <button
          className="button primary block"
          type="submit"
          disabled={busy || !token}
        >
          {busy ? "Conectando…" : "Conectar"}
        </button>
        </form>
        <p className={`connect-message${error ? " danger" : ""}`}>{message}</p>
        <p className="connect-hint">
          La API solo escucha en loopback. Arranca con{" "}
          <code>brain serve</code>.
        </p>
      </section>
    </main>
  );
}
