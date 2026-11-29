import type { AppSettings } from "./ipc";

/** Überträgt Hell/Dunkel und Akzentfarben aus den Einstellungen auf das Dokument. */
export function applyTheme(settings: Pick<AppSettings, "darkMode" | "accent" | "accentDark" | "accentLight">,
                           root: HTMLElement = document.documentElement): void {
  root.classList.toggle("dark", settings.darkMode);
  root.style.colorScheme = settings.darkMode ? "dark" : "light";
  root.style.setProperty("--accent", settings.accent);
  root.style.setProperty("--accent-dark", settings.accentDark);
  root.style.setProperty("--accent-light", settings.accentLight);
}
