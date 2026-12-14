import { describe, expect, it } from "vitest";
import { fromForm, normalizeLogoLabel, toForm } from "./FormalitiesView";
import { rowText } from "./SourcesView";
import { bibSummary } from "./BibImportDialog";
import type { LatexSettings } from "../lib/ipc";

const settings: LatexSettings = {
  mode: "EXPERT", coverPage: true, pageWidth: 210, pageUnit: "mm", pageBreakMode: "AUTOMATIC",
  showPageNumbers: true, logoLabel: "fig:logo", preamble: "", listOfFigures: false,
  metadata: { fachbereich: "FB", abteilung: "", titel: "Titel", artDerArbeit: "", autoren: ["A", "B"], ort: "", betreuer: [], datum: "" },
};

describe("Formalitäten", () => {
  it("liest Autoren zeilenweise und trimmt Texte", () => {
    const form = { ...toForm(settings), autoren: " A \n\n B\r\n", titel: "  Titel  " };
    const s = fromForm(form);
    expect(s.metadata.autoren).toEqual(["A", "B"]);
    expect(s.metadata.titel).toBe("Titel");
    expect(fromForm(toForm(settings))).toEqual(settings);
  });

  it("entfernt führende Backslashes im Logo-Label", () => {
    expect(normalizeLogoLabel("  \\ \\fig:logo ")).toBe("fig:logo");
  });
});

describe("Quellenliste", () => {
  it("zeigt Schlüssel, Titel und Warnung", () => {
    const entry = { key: "", type: "BOOK", corporateAuthor: false, values: { TITLE: " Buch " } };
    expect(rowText(entry, 1)).toBe("⚠ (ohne Schlüssel)  ·  Buch");
    expect(rowText({ ...entry, key: "K", values: {} }, 0)).toBe("K");
  });
});

describe(".bib-Import", () => {
  it("fasst den Prüfbericht zusammen", () => {
    const issue = { key: "k", line: 1, message: "m" };
    const preview = { fileName: "a.bib", added: [], skipped: [], invalid: [], notes: [], fileNotes: [] };
    expect(bibSummary(preview)).toBe("Keine neue Quelle");
    expect(bibSummary({ ...preview, added: [{ key: "a", title: "", typeLabel: "Buch" }] })).toBe("1 neue Quelle");
    expect(bibSummary({
      ...preview,
      added: [{ key: "a", title: "", typeLabel: "Buch" }, { key: "b", title: "", typeLabel: "Buch" }],
      skipped: [issue],
      invalid: [issue, issue],
    })).toBe("2 neue Quellen · 1 übersprungen · 2 fehlerhaft");
  });
});
