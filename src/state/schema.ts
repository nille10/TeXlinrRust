import { create } from "zustand";
import { inTauri, ipc, type UiSchema } from "../lib/ipc";
import { reportError } from "../lib/errors";

/** Feste Listen aus Rust (Quellentypen, Felder, Ausrichtungen, Seitenumbrüche). */
export const useSchema = create<{ schema: UiSchema | null; load: () => Promise<void> }>((set, get) => ({
  schema: null,
  load: async () => {
    if (get().schema || !inTauri()) return;
    try {
      set({ schema: await ipc.uiSchema() });
    } catch (error) {
      reportError(error);
    }
  },
}));
