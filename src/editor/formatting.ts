/** Formatierungsknöpfe über dem Notizeditor (wie die Werkzeugleiste in TeXstudio). */
import { EditorSelection, type EditorState, type TransactionSpec } from "@codemirror/state";

export type FormatId = "bold" | "italic" | "underline" | "quotes" | "newline" | "paragraph";

type Format =
  /** Umschließt die Auswahl mit `before` … `after`; ohne Auswahl steht der Cursor dazwischen. */
  | { kind: "wrap"; before: string; after: string }
  /** Fügt `text` hinter der Auswahl ein; der Cursor steht danach. */
  | { kind: "insert"; text: string };

export const FORMATS: Record<FormatId, Format> = {
  bold: { kind: "wrap", before: "\\textbf{", after: "}" },
  italic: { kind: "wrap", before: "\\textit{", after: "}" },
  underline: { kind: "wrap", before: "\\underline{", after: "}" },
  quotes: { kind: "wrap", before: "\\glqq ", after: "\\grqq{}" },
  newline: { kind: "insert", text: "\\\\\n" },
  paragraph: { kind: "insert", text: "\n\n" },
};

/**
 * Änderung für einen Formatierungsknopf, für jede Auswahl (Mehrfachauswahl inklusive).
 * Umschließen behält den umschlossenen Text ausgewählt, damit mehrere Formate
 * nacheinander angewendet werden können (wie TeXstudio).
 */
export function formatChange(state: EditorState, id: FormatId): TransactionSpec {
  const format = FORMATS[id];
  const spec = state.changeByRange((range) => {
    if (format.kind === "insert") {
      const end = range.to + format.text.length;
      return {
        changes: { from: range.to, insert: format.text },
        range: EditorSelection.cursor(end),
      };
    }
    const { before, after } = format;
    const from = range.from + before.length;
    const to = range.to + before.length;
    return {
      changes: [
        { from: range.from, insert: before },
        { from: range.to, insert: after },
      ],
      range: range.empty ? EditorSelection.cursor(from) : EditorSelection.range(from, to),
    };
  });
  return { ...spec, scrollIntoView: true, userEvent: "input.format" };
}
