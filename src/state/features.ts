import { create } from "zustand";
import { inTauri, ipc } from "../lib/ipc";

/**
 * Eingeschaltete Cargo-Features. Standardmäßig ist alles aus; erst die Antwort von Rust
 * schaltet etwas ein. Schlägt die Abfrage fehl, bleibt es aus.
 */
interface FeaturesStore {
  kiChat: boolean;
  load: () => Promise<void>;
}

export const useFeatures = create<FeaturesStore>((set) => ({
  kiChat: false,
  load: async () => {
    if (!inTauri()) {
      // Nur im Vite-Browser zum Ausprobieren: http://localhost:1420/?ki
      if (import.meta.env.DEV && new URLSearchParams(window.location.search).has("ki")) set({ kiChat: true });
      return;
    }
    try {
      const features = await ipc.appFeatures();
      set({ kiChat: features.kiChat === true });
    } catch {
      set({ kiChat: false });
    }
  },
}));
