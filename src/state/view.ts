import { create } from "zustand";

/** Die vier Arbeitsbereiche der linken Navigationsleiste (wie `NavigationSidebar`). */
export type Area = "tree" | "images" | "formalities" | "sources";

interface ViewStore {
  area: Area;
  previewVisible: boolean;
  settingsOpen: boolean;
  status: string;
  setArea: (area: Area) => void;
  togglePreview: () => void;
  setSettingsOpen: (open: boolean) => void;
  setStatus: (status: string) => void;
}

export const useView = create<ViewStore>((set) => ({
  area: "tree",
  previewVisible: true,
  settingsOpen: false,
  status: "Bereit",
  setArea: (area) => set({ area }),
  togglePreview: () => set((s) => ({ previewVisible: !s.previewVisible })),
  setSettingsOpen: (settingsOpen) => set({ settingsOpen }),
  setStatus: (status) => set({ status }),
}));
