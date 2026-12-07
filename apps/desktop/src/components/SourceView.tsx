import { useMemo } from "react";
import { toHtml } from "hast-util-to-html";
import { refractor } from "refractor";
import markdown from "refractor/markdown";

refractor.register(markdown);

export function SourceView({ text }: { text: string }) {
  const lines = text.split("\n");
  const highlighted = useMemo(
    () => toHtml(refractor.highlight(text, "markdown")),
    [text],
  );

  return (
    <div className="source-view">
      <div className="source-gutter" aria-hidden="true">
        {lines.map((_, index) => (
          <span key={index}>{index + 1}</span>
        ))}
      </div>
      <pre
        className="source-code language-markdown"
        dangerouslySetInnerHTML={{ __html: highlighted }}
      />
    </div>
  );
}
