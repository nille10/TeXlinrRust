import { useEffect, useReducer } from "react";
import { onEditorSelection, selectedText } from "../editor/editorBridge";
import { findNode, useProject } from "../state/project";
import { useView } from "../state/view";

/** Mehr Text schickt der Assistent nicht mit (Zeichen); längere Einträge → nur die Markierung. */
export const MAX_CONTEXT_CHARS = 12_000;

/** Kontext für die nächste Frage: Text des gewählten Eintrags oder die Markierung darin. */
export type KiContext =
  | { kind: "none" }
  | { kind: "empty"; title: string }
  | { kind: "tooLong"; title: string; length: number }
  | { kind: "entry" | "selection"; title: string; text: string };

/** Liest den Kontext aus Gliederung und Editor (nichts wird gespeichert). */
export function readContext(): KiContext {
  const { snapshot, selection } = useProject.getState();
  if (!snapshot || useView.getState().area !== "tree" || selection.length === 0) return { kind: "none" };
  const node = findNode(snapshot.root, selection[0]);
  if (!node) return { kind: "none" };
  const title = node.title.trim() || "Ohne Titel";
  const marked = selectedText(node.id).trim();
  if (marked) {
    return marked.length > MAX_CONTEXT_CHARS
      ? { kind: "tooLong", title, length: marked.length }
      : { kind: "selection", title, text: marked };
  }
  const text = node.content.trim();
  if (!text) return { kind: "empty", title };
  if (text.length > MAX_CONTEXT_CHARS) return { kind: "tooLong", title, length: text.length };
  return { kind: "entry", title, text };
}

/** Kontext, der sich mit Auswahl, Inhalt und Markierung mitändert. */
export function useKiContext(): KiContext {
  const [, refresh] = useReducer((n: number) => n + 1, 0);
  useProject((s) => s.selection);
  useProject((s) => s.snapshot);
  useView((s) => s.area);
  useEffect(() => onEditorSelection(refresh), []);
  return readContext();
}
