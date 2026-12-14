/** Verbindung zum Notizeditor für Befehle von außen (Menü „Rückgängig“, Suche). */
import { isolateHistory, redo, undo } from "@codemirror/commands";
import { EditorView } from "@codemirror/view";
import type { NodeId } from "../lib/ipc";
import { setSearchMarks, type SearchMark } from "./searchMarks";

let current: EditorView | null = null;
let loaded: NodeId | null = null;
let queued: { node: NodeId; marks: SearchMark[]; pos: number } | null = null;
let queuedLine: { node: NodeId; line: number } | null = null;

export function registerEditor(view: EditorView | null): void {
  current = view;
  if (!view) loaded = null;
}

export function editorView(): EditorView | null {
  return current;
}

export function runEditorCommand(command: "undo" | "redo"): boolean {
  if (!current) return false;
  return command === "undo" ? undo(current) : redo(current);
}

function apply(view: EditorView, marks: SearchMark[], pos: number | null) {
  view.dispatch({
    effects: pos === null
      ? [setSearchMarks.of(marks)]
      : [setSearchMarks.of(marks), EditorView.scrollIntoView(Math.min(pos, view.state.doc.length), { y: "nearest", yMargin: 24 })],
  });
}

/** Der Editor hat den Eintrag `node` geladen; wartende Markierungen für ihn jetzt zeigen. */
export function editorLoaded(node: NodeId | null): void {
  loaded = node;
  if (current && queued && queued.node === node) {
    apply(current, queued.marks, queued.pos);
  }
  queued = null;
  if (current && queuedLine && queuedLine.node === node) {
    goToLine(current, queuedLine.line);
  }
  queuedLine = null;
}

function goToLine(view: EditorView, line: number) {
  const doc = view.state.doc;
  const target = doc.line(Math.max(1, Math.min(line + 1, doc.lines)));
  view.dispatch({
    selection: { anchor: target.from },
    effects: EditorView.scrollIntoView(target.from, { y: "center" }),
  });
  view.focus();
}

/** Setzt den Cursor an den Anfang von Zeile `line` (ab 0) des Eintrags `node`, sobald er geladen ist. */
export function showLine(node: NodeId, line: number): void {
  if (current && loaded === node) {
    queuedLine = null;
    goToLine(current, line);
  } else {
    queuedLine = { node, line };
  }
}

/** Zeile (ab 0), in der der Cursor im Eintrag `node` steht; `null`, wenn er nicht geladen ist. */
export function cursorLine(node: NodeId): number | null {
  if (!current || loaded !== node) return null;
  const state = current.state;
  return state.doc.lineAt(state.selection.main.head).number - 1;
}

/** Markierter Text im Eintrag `node` (leer, wenn nichts markiert oder der Eintrag nicht geladen ist). */
export function selectedText(node: NodeId): string {
  if (!current || loaded !== node) return "";
  const { state } = current;
  return state.selection.ranges.map((r) => state.sliceDoc(r.from, r.to)).filter(Boolean).join("\n");
}

/** Markierung (erster Bereich) im Eintrag `node`; `null`, wenn nichts markiert ist. */
export function selectedRange(node: NodeId): { from: number; to: number } | null {
  if (!current || loaded !== node) return null;
  const { from, to } = current.state.selection.main;
  return from === to ? null : { from, to };
}

export type KiEditMode = "replace" | "below" | "cursor";

/** Ziel einer KI-Änderung: ganzer Eintrag oder eine markierte Stelle darin. */
export interface KiTarget {
  node: NodeId;
  /** Markierte Stelle zum Zeitpunkt der Frage (sonst der ganze Eintrag). */
  range?: { from: number; to: number; text: string };
}

/** Ergebnis von {@link applyKiEdit}: `null` bei Erfolg, sonst eine verständliche Meldung. */
export type KiEditProblem = string | null;

/** Text, den „Ersetzen“ ersetzen würde (für die Vorher-Nachher-Ansicht). */
export function kiTargetText(target: KiTarget): string | null {
  if (!current || loaded !== target.node) return null;
  const located = locate(current, target);
  return located ? current.state.sliceDoc(located.from, located.to) : null;
}

/** Sucht die damals markierte Stelle (sie kann sich durch Tippen verschoben haben). */
function locate(view: EditorView, target: KiTarget): { from: number; to: number } | null {
  const doc = view.state.doc;
  if (!target.range) return { from: 0, to: doc.length };
  const { from, to, text } = target.range;
  if (to <= doc.length && view.state.sliceDoc(from, to) === text) return { from, to };
  const content = doc.toString();
  const at = content.indexOf(text);
  if (at === -1 || content.indexOf(text, at + 1) !== -1) return null;
  return { from: at, to: at + text.length };
}

/**
 * Übernimmt KI-Text in den Editor als genau einen Schritt der Editor-Historie (Strg+Z macht ihn
 * rückgängig, Strg+Y wiederholt ihn) und setzt den Fokus in den Editor.
 */
export function applyKiEdit(mode: KiEditMode, text: string, target: KiTarget | null): KiEditProblem {
  const view = current;
  if (!view || loaded === null || !view.state.facet(EditorView.editable)) return "Wähle zuerst einen Eintrag aus.";
  if (target && target.node !== loaded) return "Wähle den Eintrag, zu dem die Frage gehörte, wieder aus.";
  const doc = view.state.doc;
  let from: number;
  let to: number;
  let insert = text;
  if (mode === "cursor") {
    ({ from, to } = view.state.selection.main);
  } else {
    const located = target ? locate(view, target) : { from: 0, to: doc.length };
    if (!located) return "Die markierte Stelle wurde inzwischen geändert und ist nicht mehr zu finden.";
    if (mode === "replace") {
      ({ from, to } = located);
    } else {
      from = to = located.to;
      const before = view.state.sliceDoc(Math.max(0, from - 2), from);
      insert = from === 0 ? text : `${before.endsWith("\n\n") ? "" : before.endsWith("\n") ? "\n" : "\n\n"}${text}`;
    }
  }
  view.dispatch({
    changes: { from, to, insert },
    selection: { anchor: from + insert.length - text.length, head: from + insert.length },
    userEvent: "input.ki",
    annotations: isolateHistory.of("full"),
    scrollIntoView: true,
  });
  view.focus();
  return null;
}

const selectionListeners = new Set<() => void>();

/** Meldet Änderungen der Markierung im Editor (z. B. für die Kontext-Anzeige des KI-Assistenten). */
export function onEditorSelection(listener: () => void): () => void {
  selectionListeners.add(listener);
  return () => selectionListeners.delete(listener);
}

/** Erweiterung für den Editor: gibt Markierungsänderungen an die Zuhörer weiter. */
export const selectionWatcher = EditorView.updateListener.of((u) => {
  if (u.selectionSet || u.docChanged) selectionListeners.forEach((l) => l());
});

/** Liegt der Fokus gerade im Editor? */
export function editorFocused(): boolean {
  return !!current?.hasFocus;
}

/** Markiert Suchtreffer im Eintrag `node`, sobald er im Editor geladen ist. */
export function showSearchMarks(node: NodeId, marks: SearchMark[], pos: number): void {
  if (current && loaded === node) {
    queued = null;
    apply(current, marks, pos);
  } else {
    queued = { node, marks, pos };
  }
}

export function clearSearchMarks(): void {
  queued = null;
  if (current) apply(current, [], null);
}
