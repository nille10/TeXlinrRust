/**
 * Logik der Vervollständigung im Notizfeld (Java: `view.TextCompletion`), ohne Editor.
 *
 * - nach `\cite:` die Zitierschlüssel (nach einem Komma weitere Schlüssel),
 * - nach `\präfix:` die Labels der Abbildungen,
 * - nach `\` und Buchstaben die Kürzel selbst (`cite:`, `fig:` …).
 */
import type { CompletionItem } from "../lib/ipc";

export type CompletionKind = "cite" | "figure" | "shortcut";

export interface CompletionContext {
  kind: CompletionKind;
  /** Beginn des zu ersetzenden Texts (absolute Position im Dokument). */
  start: number;
  typed: string;
}

const CITE = /(?<!\\)\\cite:([\p{L}\p{N}_:.\-,]*)$/u;
const LABEL = /(?<!\\)\\([\p{L}\p{N}_-]+:[\p{L}\p{N}_:-]*)$/u;
const WORD = /(?<!\\)\\([A-Za-z]+)$/;

export const MAX_ROWS = 8;

/**
 * Bestimmt den Kontext am Cursor. `before` ist der Text vom Zeilenanfang bis zum Cursor,
 * `lineStart` die Position des Zeilenanfangs.
 */
export function findContext(before: string, lineStart: number): CompletionContext | null {
  const cite = CITE.exec(before);
  if (cite) {
    const keys = cite[1];
    const comma = keys.lastIndexOf(",");
    const groupStart = cite.index + cite[0].length - keys.length;
    return { kind: "cite", start: lineStart + groupStart + comma + 1, typed: keys.substring(comma + 1) };
  }
  const label = LABEL.exec(before);
  if (label) {
    return { kind: "figure", start: lineStart + label.index + 1, typed: label[1] };
  }
  const word = WORD.exec(before);
  if (word) {
    return { kind: "shortcut", start: lineStart + word.index + 1, typed: word[1] };
  }
  return null;
}

/** Erst Vorschläge, die mit dem Getippten beginnen (ohne Groß-/Kleinschreibung), dann die, die es enthalten. */
export function filterItems(all: CompletionItem[], typed: string): CompletionItem[] {
  const t = typed.toLowerCase();
  const starts: CompletionItem[] = [];
  const contains: CompletionItem[] = [];
  for (const item of all) {
    const s = item.insert.toLowerCase();
    if (s.startsWith(t)) starts.push(item);
    else if (t !== "" && s.includes(t)) contains.push(item);
  }
  return [...starts, ...contains];
}

/** Die Kürzel: `cite:` (wenn es Quellen gibt) und die Präfixe der Abbildungs-Labels. */
export function shortcutItems(figures: CompletionItem[], citations: CompletionItem[], typed: string): CompletionItem[] {
  const all = new Map<string, CompletionItem>();
  if (citations.length > 0) all.set("cite:", { insert: "cite:", detail: "Quelle zitieren" });
  for (const figure of figures) {
    const colon = figure.insert.indexOf(":");
    if (colon > 0) {
      const prefix = figure.insert.substring(0, colon + 1);
      if (!all.has(prefix)) all.set(prefix, { insert: prefix, detail: "Abbildung einfügen" });
    }
  }
  return [...all.values()].filter((item) => item.insert.startsWith(typed));
}

/**
 * Vorschläge für den Kontext, oder `null`, wenn die Auswahl geschlossen bleibt (nichts gefunden
 * oder der einzige Vorschlag ist schon vollständig getippt).
 */
export function candidates(
  ctx: CompletionContext,
  figures: CompletionItem[],
  citations: CompletionItem[],
): CompletionItem[] | null {
  const items = ctx.kind === "cite" ? filterItems(citations, ctx.typed)
    : ctx.kind === "figure" ? filterItems(figures, ctx.typed)
      : shortcutItems(figures, citations, ctx.typed);
  if (items.length === 0) return null;
  if (items.length === 1 && ctx.kind !== "shortcut"
    && items[0].insert.toLowerCase() === ctx.typed.toLowerCase()) return null;
  return items;
}
