import { create } from "zustand";

/** Die vier Arbeitsbereiche der linken Navigationsleiste (wie `NavigationSidebar`). */
export type Area = "tree" | "images" | "formalities" | "sources";

/** Eingabedialoge der Oberfläche (Rückfragen mit Pfaden zeigt Rust nativ). */
export type Prompt =
  | { kind: "newProject" }
  | { kind: "saveAs"; suggestion: string }
  | { kind: "addColumn" }
  | { kind: "importReport"; warnings: string[]; copiedImages: string[] };

interface ViewStore {
  area: Area;
  previewVisible: boolean;
  settingsOpen: boolean;
  settingsTab: "general" | "colors" | "latex" | "ki";
  searchOpen: boolean;
  status: string;
  prompt: Prompt | null;
  setArea: (area: Area) => void;
  togglePreview: () => void;
  setSettingsOpen: (open: boolean, tab?: ViewStore["settingsTab"]) => void;
  setSearchOpen: (open: boolean) => void;
  setStatus: (status: string) => void;
  setPrompt: (prompt: Prompt | null) => void;
}

export const useView = create<ViewStore>((set) => ({
  area: "tree",
  previewVisible: true,
  settingsOpen: false,
  settingsTab: "general",
  searchOpen: false,
  status: "Bereit",
  prompt: null,
  setArea: (area) => set({ area }),
  togglePreview: () => set((s) => ({ previewVisible: !s.previewVisible })),
  setSettingsOpen: (settingsOpen, tab) => set((s) => ({ settingsOpen, settingsTab: tab ?? s.settingsTab })),
  setSearchOpen: (searchOpen) => set({ searchOpen }),
  setStatus: (status) => set({ status }),
  setPrompt: (prompt) => set({ prompt }),
}));
