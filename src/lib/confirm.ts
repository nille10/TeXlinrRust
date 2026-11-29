import { confirm } from "@tauri-apps/plugin-dialog";
import { inTauri } from "./ipc";

/** Rückfrage mit OK/Abbrechen (Java: `JOptionPane.showConfirmDialog` mit Warnsymbol). */
export async function confirmWarning(message: string, title: string): Promise<boolean> {
  if (!inTauri()) return window.confirm(message);
  return confirm(message, { title, kind: "warning", okLabel: "OK", cancelLabel: "Abbrechen" });
}

/** Heutiges Datum als `TT.MM.JJJJ` (Java: `DateTimeFormatter.ofPattern("dd.MM.yyyy")`). */
export function today(d = new Date()): string {
  const p = (n: number) => String(n).padStart(2, "0");
  return `${p(d.getDate())}.${p(d.getMonth() + 1)}.${d.getFullYear()}`;
}
