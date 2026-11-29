import { fireEvent, render, screen } from "@testing-library/react";
import { beforeEach, describe, expect, it } from "vitest";
import { AppShell } from "./AppShell";
import { useView } from "../state/view";

describe("AppShell", () => {
  beforeEach(() => useView.setState({ area: "tree", previewVisible: true, settingsOpen: false }));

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
});
