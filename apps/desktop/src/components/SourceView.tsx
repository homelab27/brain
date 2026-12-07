export function SourceView({ text }: { text: string }) {
  const lines = text.split("\n");
  return (
    <div className="source-view">
      <div className="source-gutter" aria-hidden="true">
        {lines.map((_, index) => (
          <span key={index}>{index + 1}</span>
        ))}
      </div>
      <pre className="source-code">{text}</pre>
    </div>
  );
}
