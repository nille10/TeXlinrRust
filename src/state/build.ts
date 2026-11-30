import { create } from "zustand";
import type { BuildReport } from "../lib/ipc";

interface BuildStore {
  running: boolean;
  /** Zählt erfolgreiche Builds hoch; die Vorschau lädt das PDF bei jeder Änderung neu. */
  pdfVersion: number;
  /** Fehlerbericht für den Dialog „Build-Fehler“. */
  failed: BuildReport | null;
  setRunning: (running: boolean) => void;
  succeeded: () => void;
  setFailed: (report: BuildReport | null) => void;
  reset: () => void;
}

export const useBuild = create<BuildStore>((set) => ({
  running: false,
  pdfVersion: 0,
  failed: null,
  setRunning: (running) => set({ running }),
  succeeded: () => set((s) => ({ pdfVersion: s.pdfVersion + 1 })),
  setFailed: (failed) => set({ failed }),
  reset: () => set({ running: false, pdfVersion: 0, failed: null }),
}));
