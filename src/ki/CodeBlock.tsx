import { useState } from "react";
import { Check, Copy } from "lucide-react";
import { ApplyBar, copyText as copy } from "./Apply";
import { Formula } from "./Formula";
import { cleanSnippet, formulasForPreview, isMath } from "./parse";

/**
 * Codeblock einer Antwort mit Kopieren-Knopf und (bei LaTeX) Formel-Vorschau. Ein komplettes
 * Dokument wird auf seinen Inhalt gekürzt, damit es direkt in einen Eintrag passt.
 */
export function CodeBlock({ code, lang, done, answerId }: { code: string; lang: string; done: boolean; answerId: number }) {
  const [copied, setCopied] = useState(false);
  const math = isMath(lang);
  const snippet = math && done ? cleanSnippet(code) : code;
  const shortened = snippet !== code.trim();
  const formulas = math && done && snippet ? formulasForPreview(snippet) : [];

  return (
    <div className="my-1.5 overflow-hidden rounded-lg border border-line bg-surface">
      {formulas.length > 0 && (
        <div className="flex flex-col gap-1 border-b border-line px-2.5 py-2" aria-label="Formel-Vorschau">
          {formulas.map((f, i) => <Formula key={i} formula={f} />)}
        </div>
      )}
      <div className="flex items-center justify-between border-b border-line bg-surface-2 px-2 py-0.5">
        <span className="font-mono text-[10.5px] text-faint">{lang === "text" ? "Text" : lang || "code"}</span>
        <button
          type="button"
          onClick={() => void copy(snippet).then(() => {
            setCopied(true);
            setTimeout(() => setCopied(false), 1500);
          })}
          className="inline-flex items-center gap-1 rounded px-1.5 py-0.5 text-[11px] text-muted hover:bg-hover hover:text-fg"
        >
          {copied ? <Check size={12} /> : <Copy size={12} />}
          {copied ? "Kopiert" : "Kopieren"}
        </button>
      </div>
      <pre className={`overflow-x-auto px-2.5 py-2 text-[12px] leading-relaxed whitespace-pre-wrap break-words
        text-fg ${lang === "text" ? "font-sans text-[12.5px]" : "font-mono"}`}><code className="font-[inherit]">{snippet}</code></pre>
      {done && snippet && (
        <div className="border-t border-line px-1 py-0.5">
          <ApplyBar text={snippet} answerId={answerId} />
        </div>
      )}
      {shortened && (
        <p className="border-t border-line px-2.5 py-1 text-[10.5px] text-faint">
          Angepasst (Präambel entfernt bzw. fehlendes \end ergänzt), damit der Ausschnitt in einen Eintrag passt.
        </p>
      )}
    </div>
  );
}
