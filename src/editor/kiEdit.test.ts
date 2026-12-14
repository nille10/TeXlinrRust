import { afterEach, beforeEach, describe, expect, it } from "vitest";
import { history, redo, undo } from "@codemirror/commands";
import { EditorState } from "@codemirror/state";
import { EditorView } from "@codemirror/view";
import { applyKiEdit, editorLoaded, kiTargetText, registerEditor } from "./editorBridge";

let view: EditorView;

function setup(doc: string) {
  view = new EditorView({ state: EditorState.create({ doc, extensions: [history()] }), parent: document.body });
  registerEditor(view);
  editorLoaded(1);
}

const text = () => view.state.doc.toString();

describe("KI-Änderungen im Editor", () => {
  beforeEach(() => setup("Satz eins.\n\nsatz zwei ist falsh."));
  afterEach(() => {
    registerEditor(null);
    view.destroy();
  });

  it("Ersetzen der Markierung ist genau ein Rückgängig-Schritt", () => {
    // vorher getippt: darf nicht mit der KI-Änderung verschmelzen
    view.dispatch({ changes: { from: 0, insert: "A " }, userEvent: "input.type" });
    const from = text().indexOf("satz zwei");
    const range = { from, to: text().length, text: "satz zwei ist falsh." };
    expect(kiTargetText({ node: 1, range })).toBe("satz zwei ist falsh.");
    expect(applyKiEdit("replace", "Satz zwei ist falsch.", { node: 1, range })).toBeNull();
    expect(text()).toBe("A Satz eins.\n\nSatz zwei ist falsch.");
    undo(view);
    expect(text()).toBe("A Satz eins.\n\nsatz zwei ist falsh.");
    redo(view);
    expect(text()).toBe("A Satz eins.\n\nSatz zwei ist falsch.");
    undo(view);
    undo(view);
    expect(text()).toBe("Satz eins.\n\nsatz zwei ist falsh.");
  });

  it("findet eine verschobene Markierung wieder", () => {
    const range = { from: 0, to: 10, text: "Satz eins." };
    view.dispatch({ changes: { from: 0, insert: "Neu: " } });
    expect(applyKiEdit("replace", "Erster Satz.", { node: 1, range })).toBeNull();
    expect(text()).toBe("Neu: Erster Satz.\n\nsatz zwei ist falsh.");
  });

  it("meldet, wenn die Stelle nicht mehr da ist", () => {
    const range = { from: 0, to: 5, text: "Gibts nicht" };
    expect(applyKiEdit("replace", "x", { node: 1, range })).toMatch(/nicht mehr zu finden/);
    expect(applyKiEdit("replace", "x", { node: 2 })).toMatch(/wieder aus/);
  });

  it("Ersetzen ohne Markierung ersetzt den ganzen Eintrag", () => {
    expect(applyKiEdit("replace", "Alles neu.", { node: 1 })).toBeNull();
    expect(text()).toBe("Alles neu.");
    undo(view);
    expect(text()).toBe("Satz eins.\n\nsatz zwei ist falsh.");
  });

  it("Darunter einfügen behält den Text und setzt eine Leerzeile", () => {
    const range = { from: 0, to: 10, text: "Satz eins." };
    expect(applyKiEdit("below", "Sentence one.", { node: 1, range })).toBeNull();
    expect(text()).toBe("Satz eins.\n\nSentence one.\n\nsatz zwei ist falsh.");
    undo(view);
    expect(text()).toBe("Satz eins.\n\nsatz zwei ist falsh.");
    expect(applyKiEdit("below", "Ende.", null)).toBeNull();
    expect(text()).toBe("Satz eins.\n\nsatz zwei ist falsh.\n\nEnde.");
  });

  it("An Cursor einfügen", () => {
    view.dispatch({ selection: { anchor: 4 } });
    expect(applyKiEdit("cursor", " $x$", null)).toBeNull();
    expect(text().startsWith("Satz $x$ eins.")).toBe(true);
    undo(view);
    expect(text()).toBe("Satz eins.\n\nsatz zwei ist falsh.");
  });
});
