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

/** Wohin ein Drop führt: `index === null` = als letztes Kind von `parent` („hinein“). */
export interface DropTarget {
  parent: NodeId;
  index: number | null;
  /** Einrückungsebene, in der die Einfügelinie gezeichnet wird. */
  depth: number;
}

/**
 * Ziel eines Drops über `row`. Unter einem aufgeklappten Eintrag mit Kindern landet „danach“
 * als erstes Kind: Die Linie liegt dort direkt über dem ersten Kind, nicht hinter dem Teilbaum.
 */
export function dropTarget(
  row: { node: { id: NodeId; children: readonly unknown[] }; parent: NodeId; index: number; depth: number },
  pos: DropPosition,
  expanded: boolean,
): DropTarget {
  if (pos === "on") return { parent: row.node.id, index: null, depth: row.depth + 1 };
  if (pos === "after" && expanded && row.node.children.length > 0) {
    return { parent: row.node.id, index: 0, depth: row.depth + 1 };
  }
  return { parent: row.parent, index: row.index + (pos === "after" ? 1 : 0), depth: row.depth };
}

/**
 * Ob über `over` abgelegt werden darf: nicht auf einen gezogenen Eintrag und nicht in dessen
 * Teilbaum. `parents` ordnet jeder sichtbaren Zeile ihren Elternknoten zu; die Vorfahren einer
 * sichtbaren Zeile sind selbst sichtbar.
 */
export function dropAllowed(parents: ReadonlyMap<NodeId, NodeId>, dragged: readonly NodeId[],
                            over: NodeId | null): boolean {
  for (let id: NodeId | undefined = over ?? undefined; id !== undefined; id = parents.get(id)) {
    if (dragged.includes(id)) return false;
  }
  return over !== null;
}
