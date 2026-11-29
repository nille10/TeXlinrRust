/**
 * Typisierte Aufrufe der Rust-Kommandos. Nur diese Datei kennt die Kommandonamen.
 */
import { invoke } from "@tauri-apps/api/core";
import { listen, type UnlistenFn } from "@tauri-apps/api/event";

/** Fehler, wie ihn Rust serialisiert (`AppError`). */
export interface AppError {
  code: string;
  message: string;
}

export function isAppError(value: unknown): value is AppError {
  return (
    typeof value === "object" &&
    value !== null &&
    typeof (value as AppError).code === "string" &&
    typeof (value as AppError).message === "string"
  );
}

/** Wandelt beliebige Fehler (Rust, JS) in ein `AppError` um. */
export function toAppError(error: unknown): AppError {
  if (isAppError(error)) return error;
  if (error instanceof Error) return { code: "frontend", message: error.message };
  return { code: "unknown", message: String(error) };
}

export interface AppSettings {
  darkMode: boolean;
  fullscreen: boolean;
  selectAfterDelete: boolean;
  showIcon: boolean;
  accent: string;
  accentDark: string;
  accentLight: string;
  recentProjects: string[];
  texDirectory: string | null;
}

export const DEFAULT_SETTINGS: AppSettings = {
  darkMode: false,
  fullscreen: false,
  selectAfterDelete: true,
  showIcon: true,
  accent: "#204AEA",
  accentDark: "#1634B8",
  accentLight: "#DCE4FD",
  recentProjects: [],
  texDirectory: null,
};

export interface AppInfo {
  name: string;
  version: string;
  platform: string;
  logDir: string;
}

/** `true`, wenn die Oberfläche in Tauri läuft (und nicht z. B. im Vite-Browser oder in Tests). */
export function inTauri(): boolean {
  return typeof window !== "undefined" && "__TAURI_INTERNALS__" in window;
}

async function call<T>(command: string, args?: Record<string, unknown>): Promise<T> {
  try {
    return await invoke<T>(command, args);
  } catch (error) {
    throw toAppError(error);
  }
}

export const ipc = {
  appInfo: () => call<AppInfo>("app_info"),
  openManual: () => call<void>("open_manual"),
  log: (level: "error" | "warn" | "info", message: string) =>
    call<void>("log_message", { level, message }),
  settingsGet: () => call<AppSettings>("settings_get"),
  settingsSet: (settings: AppSettings) => call<AppSettings>("settings_set", { settings }),
};

/** Menü-IDs aus `src-tauri/src/menu.rs`. */
export type MenuId =
  | "view.tree"
  | "view.images"
  | "view.formalities"
  | "view.sources"
  | "view.togglePreview"
  | "settings.open"
  | (string & {});

export function onMenu(handler: (id: MenuId) => void): Promise<UnlistenFn> {
  if (!inTauri()) return Promise.resolve(() => {});
  return listen<string>("menu", (event) => handler(event.payload));
}
