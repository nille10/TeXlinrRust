/**
 * Springen zwischen Suchtreffern (Java: `ContentSearch.indexAtOrAfter/indexBefore`) und die
 * Erkennung von zweimal Umschalt (Java: `SearchOverlay.dispatch`).
 */
import type { NodeId, SearchResult } from "../lib/ipc";

function position(result: SearchResult): (node: NodeId) => number {
  const map = new Map<NodeId, number>();
  result.order.forEach((id, i) => map.set(id, i));
  return (node) => map.get(node) ?? 0;
}

/** Erster Treffer an oder nach der Stelle; dahinter geht es vorne weiter. -1 ohne Treffer. */
export function indexAtOrAfter(result: SearchResult, node: NodeId | null, offset: number): number {
  const { hits } = result;
  if (hits.length === 0) return -1;
  const pos = position(result);
  const p = node === null ? 0 : pos(node);
  for (let i = 0; i < hits.length; i++) {
    const o = pos(hits[i].node);
    if (o > p || (o === p && hits[i].start >= offset)) return i;
  }
  return 0;
}

/** Letzter Treffer vor der Stelle (ausgeschlossen); davor geht es hinten weiter. -1 ohne Treffer. */
export function indexBefore(result: SearchResult, node: NodeId | null, offset: number): number {
  const { hits } = result;
  if (hits.length === 0) return -1;
  const pos = position(result);
  const p = node === null ? 0 : pos(node);
  for (let i = hits.length - 1; i >= 0; i--) {
    const o = pos(hits[i].node);
    if (o < p || (o === p && hits[i].start < offset)) return i;
  }
  return hits.length - 1;
}

export const DOUBLE_SHIFT_MS = 400;

/** Erkennt Umschalt, Umschalt innerhalb von 400 ms ohne andere Taste dazwischen. */
export class DoubleShift {
  private shiftDown = false;
  private otherKey = false;
  private lastRelease = 0;

  /** Liefert `true`, wenn die Suche geöffnet werden soll. */
  keyDown(key: string, time: number, repeat = false): boolean {
    if (key === "Shift") {
      if (this.shiftDown || repeat) return false;
      this.shiftDown = true;
      this.otherKey = false;
      if (this.lastRelease !== 0 && time - this.lastRelease <= DOUBLE_SHIFT_MS) {
        this.lastRelease = 0;
        return true;
      }
      return false;
    }
    this.otherKey = true;
    this.lastRelease = 0;
    return false;
  }

  keyUp(key: string, time: number): void {
    if (key !== "Shift") return;
    this.shiftDown = false;
    this.lastRelease = this.otherKey ? 0 : time;
  }
}
