/** Verbindung zum Notizeditor für Befehle von außen (Menü „Rückgängig“, Suche). */
import { redo, undo } from "@codemirror/commands";
import { EditorView } from "@codemirror/view";
import type { NodeId } from "../lib/ipc";
import { setSearchMarks, type SearchMark } from "./searchMarks";

let current: EditorView | null = null;
let loaded: NodeId | null = null;
let queued: { node: NodeId; marks: SearchMark[]; pos: number } | null = null;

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
