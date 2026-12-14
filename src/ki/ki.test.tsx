import { act, fireEvent, render, screen, waitFor } from "@testing-library/react";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { AppShell } from "../app/AppShell";
import { commandForKey } from "../app/commands";
import { useFeatures } from "../state/features";
import { useProject } from "../state/project";
import { useView } from "../state/view";
import { useKi } from "./store";

function ctrl(key: string): KeyboardEvent {
  return new KeyboardEvent("keydown", { key, ctrlKey: true });
}

describe("KI-Assistent", () => {
  beforeEach(() => {
    useView.setState({ area: "tree", previewVisible: true, settingsOpen: false, settingsTab: "general", prompt: null });
    useProject.getState().load(null);
    useKi.getState().setOpen(false);
  });
  afterEach(() => {
    vi.useRealTimers();
    useFeatures.setState({ kiChat: false });
  });

  describe("ohne Feature", () => {
    it("zeigt weder Knopf noch Panel noch Einstellungen", () => {
      render(<AppShell />);
      expect(screen.queryByRole("button", { name: "KI-Assistent" })).not.toBeInTheDocument();
      act(() => useView.getState().setSettingsOpen(true));
      expect(screen.queryByRole("tab", { name: "KI-Verbindung", hidden: true })).not.toBeInTheDocument();
    });

    it("belegt Strg+K nicht", () => {
      expect(commandForKey(ctrl("k"), false)).toBeNull();
    });
  });

  describe("mit Feature", () => {
    beforeEach(() => useFeatures.setState({ kiChat: true }));

    it("Knopf und Strg+K öffnen und schließen das Panel", () => {
      render(<AppShell />);
      const button = screen.getByRole("button", { name: "KI-Assistent" });
      expect(button).toHaveAttribute("title", expect.stringContaining("K"));
      fireEvent.click(button);
      expect(screen.getByRole("complementary", { name: "KI-Assistent" })).toBeInTheDocument();
      act(() => window.dispatchEvent(ctrl("k")));
      expect(screen.queryByRole("complementary", { name: "KI-Assistent" })).not.toBeInTheDocument();
      act(() => window.dispatchEvent(ctrl("k")));
      expect(screen.getByRole("complementary", { name: "KI-Assistent" })).toBeInTheDocument();
    });

    it("Enter sendet, Umschalt+Enter nicht; Platzhalter-Antwort erscheint", async () => {
      vi.useFakeTimers();
      render(<AppShell />);
      fireEvent.click(screen.getByRole("button", { name: "KI-Assistent" }));
      const input = screen.getByRole("textbox", { name: "Nachricht an den KI-Assistenten" });
      fireEvent.change(input, { target: { value: "Summenformel" } });
      fireEvent.keyDown(input, { key: "Enter", shiftKey: true });
      expect(useKi.getState().messages).toHaveLength(0);
      fireEvent.keyDown(input, { key: "Enter" });
      await act(async () => undefined);
      expect(screen.getByText("Summenformel")).toBeInTheDocument();
      expect(input).toHaveValue("");
      act(() => vi.advanceTimersByTime(500));
      expect(screen.getByText(/Platzhalter-Antwort/)).toBeInTheDocument();
    });

    it("Neuer Chat und Schließen leeren den Verlauf", () => {
      render(<AppShell />);
      fireEvent.click(screen.getByRole("button", { name: "KI-Assistent" }));
      act(() => useKi.getState().send("Hallo"));
      fireEvent.click(screen.getByRole("button", { name: "Neuer Chat" }));
      expect(useKi.getState().messages).toHaveLength(0);
      act(() => useKi.getState().send("Hallo"));
      fireEvent.click(screen.getByRole("button", { name: "Schließen" }));
      expect(useKi.getState().messages).toHaveLength(0);
    });

    it("Einstellungen haben den Reiter KI-Verbindung mit maskiertem Token-Feld", () => {
      render(<AppShell />);
      act(() => useView.getState().setSettingsOpen(true, "ki"));
      expect(screen.getByRole("tab", { name: "KI-Verbindung", hidden: true })).toHaveAttribute("aria-selected", "true");
      expect(screen.getByLabelText("API-Token")).toHaveAttribute("type", "password");
      expect(screen.getByLabelText("Modell")).toBeInTheDocument();
      const url = screen.getByLabelText("API-Adresse");
      expect(url).toHaveValue("https://chat-ai.academiccloud.de/v1");
      fireEvent.change(url, { target: { value: "https://api.openai.com/v1" } });
      fireEvent.click(screen.getByRole("button", { name: "Standard", hidden: true }));
      expect(url).toHaveValue("https://chat-ai.academiccloud.de/v1");
    });

    it("zeigt geladene Modelle als Auswahlliste", () => {
      useKi.setState({ models: ["a-modell", "b-modell", "meta-llama-3.1-8b-instruct"] });
      render(<AppShell />);
      act(() => useView.getState().setSettingsOpen(true, "ki"));
      const select = screen.getByRole("combobox", { name: "Modell", hidden: true });
      expect(select.querySelectorAll("option")).toHaveLength(3);
      fireEvent.change(select, { target: { value: "b-modell" } });
      expect(useKi.getState().config.model).toBe("b-modell");
      useKi.setState({ models: [] });
    });
  });
});

describe("KI-Kontext", () => {
  const snap = {
    name: "A", dir: "/tmp/A", title: "Arbeit", dirty: false, canUndo: false, canRedo: false, columns: [],
    root: {
      id: 0, title: "Arbeit", content: "", values: [], titleWarning: false, children: [
        { id: 1, title: "Theoreme und Beweise", content: "Satz 1: Jede Zahl \\cite{x}.", values: [], titleWarning: false, children: [] },
        { id: 2, title: "Leer", content: "", values: [], titleWarning: false, children: [] },
        { id: 3, title: "Lang", content: "x".repeat(13_000), values: [], titleWarning: false, children: [] },
      ],
    },
  };

  beforeEach(() => {
    useFeatures.setState({ kiChat: true });
    useView.setState({ area: "tree", settingsOpen: false, prompt: null });
    useProject.getState().load(snap);
    useKi.getState().setOpen(false);
  });
  afterEach(() => useFeatures.setState({ kiChat: false }));

  it("zeigt den gewählten Eintrag als Kontext und lässt ihn abschalten", () => {
    render(<AppShell />);
    fireEvent.click(screen.getByRole("button", { name: "KI-Assistent" }));
    expect(screen.queryByTestId("ki-context")).not.toBeInTheDocument();
    act(() => useProject.setState({ selection: [1] }));
    expect(screen.getByTestId("ki-context")).toHaveTextContent("Kontext: Theoreme und Beweise");
    fireEvent.click(screen.getByRole("button", { name: "Kontext nicht mitschicken" }));
    expect(screen.queryByTestId("ki-context")).not.toBeInTheDocument();
    fireEvent.click(screen.getByRole("button", { name: /Kontext „Theoreme und Beweise“ anfügen/ }));
    expect(screen.getByTestId("ki-context")).toBeInTheDocument();
  });

  it("schickt den Kontext mit der Frage und zeigt ihn an der Nachricht", async () => {
    render(<AppShell />);
    fireEvent.click(screen.getByRole("button", { name: "KI-Assistent" }));
    act(() => useProject.setState({ selection: [1] }));
    const input = screen.getByRole("textbox", { name: "Nachricht an den KI-Assistenten" });
    fireEvent.change(input, { target: { value: "Bitte glätten" } });
    fireEvent.keyDown(input, { key: "Enter" });
    await waitFor(() => expect(useKi.getState().messages).toHaveLength(2));
    expect(useKi.getState().messages[0].context).toEqual({ title: "Theoreme und Beweise", selection: false, target: { node: 1 } });
  });

  it("leere und zu lange Einträge gehen nicht mit", async () => {
    render(<AppShell />);
    fireEvent.click(screen.getByRole("button", { name: "KI-Assistent" }));
    act(() => useProject.setState({ selection: [2] }));
    expect(screen.getByText(/ist leer, kein Kontext/)).toBeInTheDocument();
    act(() => useProject.setState({ selection: [3] }));
    expect(screen.getByText(/ist zu lang/)).toBeInTheDocument();
    const input = screen.getByRole("textbox", { name: "Nachricht an den KI-Assistenten" });
    fireEvent.change(input, { target: { value: "x" } });
    fireEvent.keyDown(input, { key: "Enter" });
    await waitFor(() => expect(useKi.getState().messages).toHaveLength(2));
    expect(useKi.getState().messages[0].context).toBeUndefined();
  });
});
