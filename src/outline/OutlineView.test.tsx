import { act, fireEvent, render, screen } from "@testing-library/react";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { OutlineView } from "./OutlineView";
import { useProject } from "../state/project";
import * as A from "../app/actions";
import type { OutlineUpdate, Snapshot, TreeNode } from "../lib/ipc";

const node = (id: number, title: string, children: TreeNode[] = []): TreeNode =>
  ({ id, title, content: "", values: [], titleWarning: false, children });

const snapshot: Snapshot = {
  name: "Arbeit", dir: "/tmp/Arbeit", title: "Meine Arbeit", dirty: false, canUndo: false, canRedo: false,
  columns: [],
  root: node(0, "Meine Arbeit", [
    node(1, "Einleitung", [node(3, "Motivation", [node(5, "Ziel")])]),
    node(2, "Hauptteil", [node(4, "Methode")]),
    node(6, "Fazit"),
  ]),
};

const ROW_H = 24;

/** jsdom rechnet kein Layout: Zeilen liegen untereinander, `elementFromPoint` sucht danach. */
function fakeLayout() {
  const rows = () => [...document.querySelectorAll<HTMLElement>("[data-row]")];
  vi.spyOn(HTMLElement.prototype, "getBoundingClientRect").mockImplementation(function (this: HTMLElement) {
    if (this.hasAttribute("data-outline-area")) {
      return { top: 0, bottom: 400, height: 400, left: 0, right: 300, width: 300, x: 0, y: 0, toJSON() {} } as DOMRect;
    }
    const i = rows().indexOf(this);
    return { top: i * ROW_H, bottom: (i + 1) * ROW_H, height: ROW_H, left: 0, right: 300, width: 300, x: 0,
      y: i * ROW_H, toJSON() {} } as DOMRect;
  });
  document.elementFromPoint = (_x: number, y: number) => rows()[Math.floor(y / ROW_H)] ?? null;
}

function drag(from: string, toY: number) {
  fireEvent.pointerDown(screen.getByText(from), { button: 0, clientX: 10, clientY: 0 });
  fireEvent.pointerMove(window, { clientX: 10, clientY: toY });
}

describe("Drag & Drop in der Gliederung", () => {
  beforeEach(() => {
    useProject.getState().load(snapshot);
    vi.spyOn(A, "refreshAbilities").mockResolvedValue(undefined);
    fakeLayout();
  });
  afterEach(() => {
    vi.restoreAllMocks();
    document.documentElement.className = "";
    document.documentElement.removeAttribute("style");
  });

  it("zeigt beim Ziehen den Drag-Zeiger und nimmt ihn danach wieder weg", () => {
    const move = vi.spyOn(A, "moveEntries").mockResolvedValue(undefined);
    render(<OutlineView />);
    const html = document.documentElement;
    expect(html).not.toHaveClass("tx-dragging");
    // Zeile 2 (Fazit), Mitte → hinein
    act(() => drag("Einleitung", 2 * ROW_H + 12));
    expect(html).toHaveClass("tx-dragging");
    expect(html.style.getPropertyValue("--tx-drag-cursor")).toContain("grabbing");
    // über dem gezogenen Eintrag selbst: Verbotszeichen
    act(() => void fireEvent.pointerMove(window, { clientX: 10, clientY: 12 }));
    expect(html.style.getPropertyValue("--tx-drag-cursor")).toBe("no-drop");
    act(() => void fireEvent.pointerUp(window));
    expect(html).not.toHaveClass("tx-dragging");
    expect(move).not.toHaveBeenCalled();
  });

  it("zeigt eine Einfügelinie zwischen zwei Einträgen und verschiebt dorthin", () => {
    const move = vi.spyOn(A, "moveEntries").mockResolvedValue(undefined);
    render(<OutlineView />);
    // oberes Viertel von Zeile 2 (Fazit) → davor
    act(() => drag("Einleitung", 2 * ROW_H + 2));
    const line = document.querySelector("[data-insert-line]");
    expect(line).toHaveAttribute("data-insert-line", "top");
    expect(screen.getByText("Fazit").closest("[data-row]")).toContainElement(line as HTMLElement);
    act(() => void fireEvent.pointerUp(window));
    expect(document.querySelector("[data-insert-line]")).toBeNull();
    expect(move).toHaveBeenCalledWith([1], 0, 2);
  });

  it("freie Fläche unter dem letzten Eintrag hängt oben am Ende an", () => {
    const move = vi.spyOn(A, "moveEntries").mockResolvedValue(undefined);
    render(<OutlineView />);
    // drei Zeilen (zugeklappt), Zeiger deutlich darunter
    act(() => drag("Einleitung", 3 * ROW_H + 40));
    expect(document.documentElement.style.getPropertyValue("--tx-drag-cursor")).toContain("grabbing");
    const line = document.querySelector("[data-insert-line]");
    expect(line).toHaveAttribute("data-insert-line", "bottom");
    expect(screen.getByText("Fazit").closest("[data-row]")).toContainElement(line as HTMLElement);
    act(() => void fireEvent.pointerUp(window));
    expect(move).toHaveBeenCalledWith([1], 0, 3);
  });

  it("Esc bricht das Ziehen ab", () => {
    const move = vi.spyOn(A, "moveEntries").mockResolvedValue(undefined);
    render(<OutlineView />);
    act(() => drag("Einleitung", 2 * ROW_H + 2));
    act(() => void fireEvent.keyDown(window, { key: "Escape" }));
    expect(document.documentElement).not.toHaveClass("tx-dragging");
    act(() => void fireEvent.pointerUp(window));
    expect(move).not.toHaveBeenCalled();
  });
});

describe("Aufklappen nach dem Verschieben", () => {
  it("klappt beim Drop zwischen oberste Einträge nicht alles auf", () => {
    useProject.getState().load(snapshot);
    const moved: Snapshot = { ...snapshot, root: node(0, "Meine Arbeit", [
      snapshot.root.children[1], snapshot.root.children[0], snapshot.root.children[2],
    ]) };
    // Ältere Kernversion meldete die (unsichtbare) Wurzel als aufzuklappen.
    const update: OutlineUpdate = { snapshot: moved, outcome: { changed: true, selection: [2], expand: [0] } } as
      unknown as OutlineUpdate;
    useProject.getState().applyUpdate(update);
    expect([...useProject.getState().expanded]).toEqual([0]);
  });
});
