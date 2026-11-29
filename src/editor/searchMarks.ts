/** Hervorhebung der Suchtreffer im Notizfeld (Java: `Highlighter` im `SearchOverlay`). */
import { StateEffect, StateField } from "@codemirror/state";
import { Decoration, EditorView, type DecorationSet } from "@codemirror/view";

export interface SearchMark {
  from: number;
  to: number;
  current: boolean;
}

export const setSearchMarks = StateEffect.define<SearchMark[]>();

export const searchMarks = StateField.define<DecorationSet>({
  create: () => Decoration.none,
  update(marks, tr) {
    let next = marks.map(tr.changes);
    for (const e of tr.effects) {
      if (e.is(setSearchMarks)) {
        const len = tr.state.doc.length;
        next = Decoration.set(
          e.value
            .filter((m) => m.to <= len && m.from < m.to)
            .map((m) => Decoration.mark({ class: m.current ? "cm-hit-current" : "cm-hit" }).range(m.from, m.to)),
          true,
        );
      }
    }
    return next;
  },
  provide: (f) => EditorView.decorations.from(f),
});
