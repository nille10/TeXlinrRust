import { create } from "zustand";
import { DEFAULT_SETTINGS, inTauri, ipc, type AppSettings } from "../lib/ipc";
import { applyTheme } from "../lib/theme";
import { reportError } from "../lib/errors";

interface SettingsStore {
  settings: AppSettings;
  loaded: boolean;
  load: () => Promise<void>;
  update: (patch: Partial<AppSettings>) => Promise<void>;
}

export const useSettings = create<SettingsStore>((set, get) => ({
  settings: DEFAULT_SETTINGS,
  loaded: false,

  load: async () => {
    try {
      const settings = inTauri() ? await ipc.settingsGet() : DEFAULT_SETTINGS;
      applyTheme(settings);
      set({ settings, loaded: true });
    } catch (error) {
      reportError(error, "Einstellungen konnten nicht geladen werden");
      applyTheme(DEFAULT_SETTINGS);
      set({ loaded: true });
    }
  },

  // Änderungen wirken sofort (wie in der Java-Version) und werden danach gespeichert.
  update: async (patch) => {
    const previous = get().settings;
    const next = { ...previous, ...patch };
    applyTheme(next);
    set({ settings: next });
    if (!inTauri()) return;
    try {
      set({ settings: await ipc.settingsSet(next) });
    } catch (error) {
      applyTheme(previous);
      set({ settings: previous });
      reportError(error, "Einstellung konnte nicht gespeichert werden");
    }
  },
}));
