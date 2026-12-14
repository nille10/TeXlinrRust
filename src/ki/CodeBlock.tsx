import { useEffect, useState } from "react";
import { Check, Copy } from "lucide-react";
import { inTauri, ipc } from "../lib/ipc";
import { formulaForPreview, isMath } from "./parse";

async function copy(text: string) {
  if (inTauri()) await ipc.copyText(text);
  else await navigator.clipboard.writeText(text);
}

type Preview = { html: string } | { error: string } | null;

/** KaTeX wird erst beim ersten Bedarf geladen. */
async function renderFormula(formula: string): Promise<Preview> {
  const [{ default: katex }] = await Promise.all([import("katex"), import("katex/dist/katex.min.css")]);
  try {
    return { html: katex.renderToString(formula, { displayMode: true, throwOnError: true, strict: "ignore" }) };
  } catch (e) {
    return { error: e instanceof Error ? e.message.replace(/^KaTeX parse error: /, "") : String(e) };
  }
}

/** Codeblock einer Antwort mit Kopieren-Knopf und (bei LaTeX) Formel-Vorschau. */
export function CodeBlock({ code, lang, done }: { code: string; lang: string; done: boolean }) {
  const [copied, setCopied] = useState(false);
  const [preview, setPreview] = useState<Preview>(null);
  const math = isMath(lang);

  useEffect(() => {
    if (!done || !math || !code.trim()) return;
    let alive = true;
    void renderFormula(formulaForPreview(code)).then((p) => alive && setPreview(p));
    return () => {
      alive = false;
    };
  }, [code, done, math]);

  return (
    <div className="my-1.5 overflow-hidden rounded-lg border border-line bg-surface">
      <div className="flex items-center justify-between border-b border-line bg-surface-2 px-2 py-0.5">
        <span className="font-mono text-[10.5px] text-faint">{lang || "code"}</span>
        <button
          type="button"
          onClick={() => void copy(code).then(() => {
            setCopied(true);
            setTimeout(() => setCopied(false), 1500);
          })}
          className="inline-flex items-center gap-1 rounded px-1.5 py-0.5 text-[11px] text-muted hover:bg-hover hover:text-fg"
        >
          {copied ? <Check size={12} /> : <Copy size={12} />}
          {copied ? "Kopiert" : "Kopieren"}
        </button>
      </div>
      <pre className="overflow-x-auto px-2.5 py-2 font-mono text-[12px] leading-relaxed whitespace-pre-wrap
        break-words text-fg"><code>{code}</code></pre>
      {math && preview && (
        <div className="border-t border-line px-2.5 py-2" aria-label="Formel-Vorschau">
          {"html" in preview
            ? <div className="overflow-x-auto text-fg" dangerouslySetInnerHTML={{ __html: preview.html }} />
            : <p className="text-[11px] text-muted">Keine Vorschau möglich: {preview.error}</p>}
        </div>
      )}
    </div>
  );
}
