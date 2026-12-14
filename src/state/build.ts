import { create } from "zustand";
import type { BuildReport, PdfLocation } from "../lib/ipc";

/** Stelle, die die Vorschau zeigen soll; `seq` zählt hoch, damit auch dieselbe Stelle erneut springt. */
export interface PdfTarget extends PdfLocation {
  seq: number;
}

interface BuildStore {
  running: boolean;
  /** Zählt erfolgreiche Builds hoch; die Vorschau lädt das PDF bei jeder Änderung neu. */
  pdfVersion: number;
  /** Fehlerbericht für den Dialog „Build-Fehler“. */
  failed: BuildReport | null;
  /** „Im PDF zeigen“: dorthin scrollen und kurz hervorheben. */
  target: PdfTarget | null;
  setRunning: (running: boolean) => void;
  succeeded: () => void;
  setFailed: (report: BuildReport | null) => void;
  reset: () => void;
  showInPdf: (location: PdfLocation) => void;
}

export const useBuild = create<BuildStore>((set) => ({
  running: false,
  pdfVersion: 0,
  failed: null,
  target: null,
  setRunning: (running) => set({ running }),
  succeeded: () => set((s) => ({ pdfVersion: s.pdfVersion + 1 })),
  setFailed: (failed) => set({ failed }),
  reset: () => set({ running: false, pdfVersion: 0, failed: null, target: null }),
  showInPdf: (location) => set((s) => ({ target: { ...location, seq: (s.target?.seq ?? 0) + 1 } })),
}));
