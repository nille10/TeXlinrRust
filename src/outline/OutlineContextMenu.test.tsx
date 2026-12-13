import { fireEvent, render, screen } from "@testing-library/react";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { OutlineView } from "./OutlineView";
import { useProject } from "../state/project";
import * as A from "../app/actions";
import type { Snapshot, TreeNode } from "../lib/ipc";

const node = (id: number, title: string, children: TreeNode[] = []): TreeNode =>
  ({ id, title, content: "", values: [], titleWarning: false, children });

const snapshot: Snapshot = {
  name: "Arbeit", dir: "/tmp/Arbeit", title: "Meine Arbeit", dirty: false, canUndo: false, canRedo: false,
  columns: [],
  root: node(0, "Meine Arbeit", [
    node(1, "Einleitung", [node(3, "Motivation")]),
    node(2, "Hauptteil"),
  ]),
};

const item = (name: string) => screen.getByRole("menuitem", { name: new RegExp(`^${name}`) });

describe("Kontextmenü der Gliederung", () => {
  beforeEach(() => {
    useProject.getState().load(snapshot);
    useProject.getState().setAbilities({ promote: false, demote: true, addChild: true });
    vi.spyOn(A, "refreshAbilities").mockResolvedValue(undefined);
  });
  afterEach(() => vi.restoreAllMocks());

  it("wählt den Eintrag per Rechtsklick und zeigt die Befehle", () => {
    render(<OutlineView />);
    fireEvent.contextMenu(screen.getByText("Hauptteil"), { clientX: 20, clientY: 30 });
    expect(useProject.getState().selection).toEqual([2]);
    expect(screen.getByRole("menu")).toBeInTheDocument();
    for (const name of ["Ausschneiden", "Kopieren", "Einfügen", "Umbenennen", "Neuer Eintrag",
      "Neuer Untereintrag", "Ausrücken", "Einrücken", "Löschen"]) {
      expect(item(name)).toBeInTheDocument();
    }
    expect(item("Ausrücken")).toBeDisabled();
    expect(item("Einrücken")).toBeEnabled();
  });

  it("behält eine Mehrfachauswahl, wenn ein gewählter Eintrag angeklickt wird", () => {
    useProject.getState().select([1, 2], 1);
    render(<OutlineView />);
    fireEvent.contextMenu(screen.getByText("Hauptteil"));
    expect(useProject.getState().selection).toEqual([1, 2]);
    expect(item("Umbenennen")).toBeDisabled();
  });

  it("führt die vorhandenen Befehle aus und schließt das Menü", () => {
    const del = vi.spyOn(A, "deleteEntries").mockResolvedValue(undefined);
    const copy = vi.spyOn(A, "copyEntries").mockResolvedValue(undefined);
    render(<OutlineView />);
    fireEvent.contextMenu(screen.getByText("Einleitung"));
    fireEvent.click(item("Kopieren"));
    expect(copy).toHaveBeenCalledTimes(1);
    expect(screen.queryByRole("menu")).toBeNull();
    fireEvent.contextMenu(screen.getByText("Einleitung"));
    fireEvent.click(item("Löschen"));
    expect(del).toHaveBeenCalledTimes(1);
  });

  it("Umbenennen öffnet das Titelfeld", () => {
    render(<OutlineView />);
    fireEvent.contextMenu(screen.getByText("Einleitung"));
    fireEvent.click(item("Umbenennen"));
    expect(screen.getByLabelText("Titel des Eintrags")).toHaveValue("Einleitung");
  });

  it("Esc und Klick daneben schließen das Menü", () => {
    render(<OutlineView />);
    fireEvent.contextMenu(screen.getByText("Einleitung"));
    fireEvent.keyDown(window, { key: "Escape" });
    expect(screen.queryByRole("menu")).toBeNull();
    fireEvent.contextMenu(screen.getByText("Einleitung"));
    fireEvent.pointerDown(document.body);
    expect(screen.queryByRole("menu")).toBeNull();
  });

  it("Rechtsklick auf die freie Fläche hebt die Auswahl auf und bietet Root-Eintrag an", () => {
    const root = vi.spyOn(A, "addRoot").mockResolvedValue(undefined);
    useProject.getState().select([1], 1);
    const { container } = render(<OutlineView />);
    fireEvent.contextMenu(container.querySelector("[data-outline-tree]")!);
    expect(useProject.getState().selection).toEqual([]);
    expect(screen.queryByRole("menuitem", { name: /^Löschen/ })).toBeNull();
    fireEvent.click(item("Neuer Root-Eintrag"));
    expect(root).toHaveBeenCalledTimes(1);
  });

  it("öffnet sich auch mit Umschalt+F10 für den gewählten Eintrag", () => {
    useProject.getState().select([2], 2);
    render(<OutlineView />);
    fireEvent.keyDown(screen.getByRole("tree"), { key: "F10", shiftKey: true });
    expect(item("Löschen")).toBeInTheDocument();
  });
});
