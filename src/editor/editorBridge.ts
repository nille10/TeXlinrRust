/** Verbindung zum Notizeditor für Befehle von außen (Menü „Rückgängig“, Suche). */
import { redo, undo } from "@codemirror/commands";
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
