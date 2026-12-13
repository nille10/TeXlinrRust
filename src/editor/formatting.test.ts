import { describe, expect, it } from "vitest";
import { undo, history } from "@codemirror/commands";
import { EditorSelection, EditorState } from "@codemirror/state";
import { formatChange, type FormatId } from "./formatting";

function apply(doc: string, from: number, to: number, id: FormatId) {
  const state = EditorState.create({ doc, selection: EditorSelection.single(from, to), extensions: [history()] });
  const next = state.update(formatChange(state, id)).state;
  const sel = next.selection.main;
  return { doc: next.doc.toString(), from: sel.from, to: sel.to, state: next };
}

describe("formatChange", () => {
  it("setzt ohne Auswahl leere Klammern und den Cursor hinein", () => {
    expect(apply("ab", 1, 1, "bold")).toMatchObject({ doc: "a\\textbf{}b", from: 9, to: 9 });
    expect(apply("", 0, 0, "italic")).toMatchObject({ doc: "\\textit{}", from: 8, to: 8 });
    expect(apply("", 0, 0, "underline")).toMatchObject({ doc: "\\underline{}", from: 11, to: 11 });
  });

  it("umschließt die Auswahl und lässt sie ausgewählt", () => {
    const r = apply("ein Wort hier", 4, 8, "bold");
    expect(r.doc).toBe("ein \\textbf{Wort} hier");
    expect(r.doc.slice(r.from, r.to)).toBe("Wort");
    // Gleich danach noch kursiv: verschachtelt um dasselbe Wort.
    const s = r.state.update(formatChange(r.state, "italic")).state;
    expect(s.doc.toString()).toBe("ein \\textbf{\\textit{Wort}} hier");
  });

  it("setzt Anführungszeichen wie im Projektinhalt", () => {
    expect(apply("Container", 0, 9, "quotes").doc).toBe("\\glqq Container\\grqq{}");
    expect(apply("", 0, 0, "quotes")).toMatchObject({ doc: "\\glqq \\grqq{}", from: 6, to: 6 });
  });

  it("fügt Zeilenumbruch und Absatz hinter der Auswahl ein", () => {
    expect(apply("ab", 1, 1, "newline")).toMatchObject({ doc: "a\\\\\nb", from: 4, to: 4 });
    expect(apply("ab", 0, 1, "paragraph")).toMatchObject({ doc: "a\n\nb", from: 3, to: 3 });
  });

  it("lässt sich in einem Schritt rückgängig machen", () => {
    const r = apply("ein Wort", 4, 8, "underline");
    let undone = r.state;
    undo({ state: r.state, dispatch: (tr) => { undone = tr.state; } });
    expect(undone.doc.toString()).toBe("ein Wort");
  });
});
