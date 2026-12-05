import { fireEvent, render, screen } from "@testing-library/react";
import { beforeEach, describe, expect, it } from "vitest";
import { AppShell } from "./AppShell";
import { useView } from "../state/view";
import { useProject } from "../state/project";
import type { Snapshot } from "../lib/ipc";

const snapshot: Snapshot = {
  name: "Arbeit", dir: "/tmp/Arbeit", title: "Meine Arbeit", dirty: false, canUndo: false, canRedo: false,
  columns: [{ id: 1, title: "Fertig", type: "CHECKBOX" }],
  root: {
    id: 0, title: "Meine Arbeit", content: "", values: [false], titleWarning: false,
    children: [
      { id: 1, title: "Einleitung", content: "Text", values: [true], titleWarning: false, children: [
        { id: 3, title: "Motivation", content: "", values: [false], titleWarning: false, children: [] },
      ] },
      { id: 2, title: "Fazit", content: "", values: [false], titleWarning: false, children: [] },
    ],
  },
};

describe("AppShell", () => {
  beforeEach(() => {
    useView.setState({ area: "tree", previewVisible: true, settingsOpen: false, prompt: null });
    useProject.getState().load(null);
  });

  it("zeigt Startseite, Sidebar und leere Vorschau", () => {
    render(<AppShell />);
    expect(screen.getByRole("heading", { name: "TeXlinr" })).toBeInTheDocument();
    expect(screen.getByRole("navigation", { name: "Bereiche" })).toBeInTheDocument();
    expect(screen.getByLabelText("Leere Seite")).toBeInTheDocument();
  });

  it("wechselt den Bereich über die Sidebar", () => {
    render(<AppShell />);
    fireEvent.click(screen.getByRole("button", { name: /Quellen/ }));
    expect(useView.getState().area).toBe("sources");
    expect(screen.getByRole("heading", { name: "Quellen" })).toBeInTheDocument();
  });

  it("blendet die Vorschau aus", () => {
    render(<AppShell />);
    fireEvent.click(screen.getByRole("button", { name: "PDF-Vorschau" }));
    expect(screen.queryByLabelText("Leere Seite")).not.toBeInTheDocument();
  });

  it("zeigt die Gliederung eines geöffneten Projekts", () => {
    useProject.getState().load(snapshot);
    render(<AppShell />);
    expect(screen.getByText("Einleitung")).toBeInTheDocument();
    expect(screen.getByText("Fazit")).toBeInTheDocument();
    // zugeklappt: Untereintrag noch nicht sichtbar, Wurzel unsichtbar
    expect(screen.queryByText("Motivation")).not.toBeInTheDocument();
    expect(screen.getByText("Kein Element ausgewählt")).toBeInTheDocument();
    expect(screen.getByRole("button", { name: "Eintrag" })).toBeEnabled();
  });

  it("öffnet den Dialog für eine neue Spalte", () => {
    useProject.getState().load(snapshot);
    render(<AppShell />);
    fireEvent.click(screen.getByRole("button", { name: "Neue Spalte" }));
    expect(useView.getState().prompt).toEqual({ kind: "addColumn" });
    expect(screen.getByLabelText("Titel:")).toHaveValue("Neue Spalte");
  });

  it("hebt die Auswahl beim Klick auf die leere Fläche der Gliederung auf", () => {
    useProject.getState().load(snapshot);
    render(<AppShell />);
    useProject.getState().select([2]);
    const tree = screen.getByRole("tree", { name: "Gliederung" });
    // Klick auf eine Zeile wählt sie, Klick daneben (Baum ohne Zeile) hebt die Auswahl auf.
    fireEvent.pointerDown(screen.getByText("Einleitung"), { button: 0 });
    expect(useProject.getState().selection).toEqual([1]);
    fireEvent.pointerDown(tree, { button: 0 });
    expect(useProject.getState().selection).toEqual([]);
    expect(screen.getByText("Kein Element ausgewählt")).toBeInTheDocument();
  });
});
