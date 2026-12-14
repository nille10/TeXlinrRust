import { useEffect, useState } from "react";

type Rendered = { html: string } | { error: string } | null;

/** KaTeX wird erst beim ersten Bedarf geladen. */
async function render(formula: string): Promise<Rendered> {
  const [{ default: katex }] = await Promise.all([import("katex"), import("katex/dist/katex.min.css")]);
  try {
    return { html: katex.renderToString(formula, { displayMode: true, throwOnError: true, strict: "ignore" }) };
  } catch (e) {
    return { error: e instanceof Error ? e.message.replace(/^KaTeX parse error: /, "") : String(e) };
  }
}

/** Abgesetzte Formel als Vorschau (KaTeX). */
export function Formula({ formula }: { formula: string }) {
  const [out, setOut] = useState<Rendered>(null);
  useEffect(() => {
    let alive = true;
    void render(formula).then((r) => alive && setOut(r));
    return () => {
      alive = false;
    };
  }, [formula]);
  if (!out) return null;
  return "html" in out
    ? <div className="overflow-x-auto text-fg" dangerouslySetInnerHTML={{ __html: out.html }} />
    : <p className="text-[11px] text-muted">Keine Vorschau möglich: {out.error}</p>;
}
