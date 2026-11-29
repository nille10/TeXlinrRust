/** Plattform-Erkennung für Tastenkürzel-Anzeige (⌘ unter macOS, Strg sonst). */
export function isMac(platform: string = navigator.platform || navigator.userAgent): boolean {
  return /mac|iphone|ipad/i.test(platform);
}

const MAC_SYMBOLS: Record<string, string> = {
  CmdOrCtrl: "⌘",
  Ctrl: "⌃",
  Shift: "⇧",
  Alt: "⌥",
  Enter: "↩",
  Left: "←",
  Right: "→",
};

const PC_NAMES: Record<string, string> = {
  CmdOrCtrl: "Strg",
  Ctrl: "Strg",
  Shift: "Umschalt",
  Alt: "Alt",
  Enter: "Enter",
  Left: "←",
  Right: "→",
};

/**
 * Formatiert ein Tauri-Accelerator-Kürzel für die Anzeige, z. B.
 * `CmdOrCtrl+Shift+N` → `⇧⌘N` (macOS) bzw. `Strg+Umschalt+N`.
 */
export function formatShortcut(accelerator: string, mac: boolean = isMac()): string {
  const parts = accelerator.split("+");
  if (mac) {
    const order = ["Ctrl", "Alt", "Shift", "CmdOrCtrl"];
    const mods = order.filter((m) => parts.includes(m)).map((m) => MAC_SYMBOLS[m]);
    const keys = parts.filter((p) => !order.includes(p)).map((p) => MAC_SYMBOLS[p] ?? p);
    return [...mods, ...keys].join("");
  }
  return parts.map((p) => PC_NAMES[p] ?? p).join("+");
}
