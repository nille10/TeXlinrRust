/**
 * Auswahl in der Gliederung wie bei `JTree` mit `DISCONTIGUOUS_TREE_SELECTION`:
 * Klick wählt einen Eintrag, Strg/⌘-Klick schaltet einen um, Umschalt-Klick wählt den Bereich
 * vom Anker bis zum Eintrag (in Zeilenreihenfolge).
 */
import type { NodeId } from "../lib/ipc";

export interface ClickModifiers {
  toggle: boolean;
  range: boolean;
}

export function clickSelection(
  rows: NodeId[],
  current: NodeId[],
  anchor: NodeId | null,
  clicked: NodeId,
  mods: ClickModifiers,
): { selection: NodeId[]; anchor: NodeId } {
  if (mods.range && anchor !== null && rows.includes(anchor)) {
    const a = rows.indexOf(anchor);
    const b = rows.indexOf(clicked);
    const [from, to] = a <= b ? [a, b] : [b, a];
    return { selection: rows.slice(from, to + 1), anchor };
  }
  if (mods.toggle) {
    if (current.includes(clicked)) {
      return { selection: current.filter((id) => id !== clicked), anchor: clicked };
    }
    return { selection: [...current, clicked], anchor: clicked };
  }
  return { selection: [clicked], anchor: clicked };
}

/** Pfeil hoch/runter; mit Umschalt wird der Bereich vom Anker erweitert. */
export function stepSelection(
  rows: NodeId[],
  current: NodeId[],
  anchor: NodeId | null,
  direction: 1 | -1,
  extend: boolean,
): { selection: NodeId[]; anchor: NodeId; focus: NodeId } | null {
  if (rows.length === 0) return null;
  // Fokus = zuletzt hinzugefügter Eintrag bei Bereichen, sonst der aktuelle.
  const focus = extend && current.length > 0
    ? (anchor !== null && current[0] === anchor ? current.at(-1)! : current[0])
    : current[0];
  const index = focus === undefined ? -1 : rows.indexOf(focus);
  const nextIndex = index < 0
    ? (direction > 0 ? 0 : rows.length - 1)
    : Math.max(0, Math.min(rows.length - 1, index + direction));
  const next = rows[nextIndex];
  if (extend && anchor !== null && rows.includes(anchor)) {
    const a = rows.indexOf(anchor);
    const [from, to] = a <= nextIndex ? [a, nextIndex] : [nextIndex, a];
    return { selection: rows.slice(from, to + 1), anchor, focus: next };
  }
  return { selection: [next], anchor: next, focus: next };
}

export type DropPosition = "before" | "after" | "on";

/** Position beim Ziehen über einer Zeile (oberes/unteres Viertel = einfügen, Mitte = hinein). */
export function dropPosition(offsetY: number, height: number): DropPosition {
  if (offsetY < height * 0.25) return "before";
  if (offsetY > height * 0.75) return "after";
  return "on";
}
