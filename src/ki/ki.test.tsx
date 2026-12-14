import { act, fireEvent, render, screen } from "@testing-library/react";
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

    it("Enter sendet, Umschalt+Enter nicht; Platzhalter-Antwort erscheint", () => {
      vi.useFakeTimers();
      render(<AppShell />);
      fireEvent.click(screen.getByRole("button", { name: "KI-Assistent" }));
      const input = screen.getByRole("textbox", { name: "Nachricht an den KI-Assistenten" });
      fireEvent.change(input, { target: { value: "Summenformel" } });
      fireEvent.keyDown(input, { key: "Enter", shiftKey: true });
      expect(useKi.getState().messages).toHaveLength(0);
      fireEvent.keyDown(input, { key: "Enter" });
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
