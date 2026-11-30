import { describe, expect, it } from "vitest";
import type { SearchResult } from "../lib/ipc";
import { DoubleShift, indexAtOrAfter, indexBefore } from "./searchNav";

// Knoten in Vorordnung: 0 (Wurzel), 1, 2, 3
const result: SearchResult = {
  order: [0, 1, 2, 3],
  truncated: false,
  hits: [
    { node: 1, start: 5, length: 3 },
    { node: 1, start: 20, length: 3 },
    { node: 3, start: 0, length: 3 },
  ],
};

describe("Trefferwahl", () => {
  it("springt vorwärts ab der Stelle und beginnt hinten wieder vorne", () => {
    expect(indexAtOrAfter(result, 1, 0)).toBe(0);
    expect(indexAtOrAfter(result, 1, 6)).toBe(1);
    expect(indexAtOrAfter(result, 2, 0)).toBe(2);
    expect(indexAtOrAfter(result, 3, 1)).toBe(0);
    expect(indexAtOrAfter(result, null, 0)).toBe(0);
  });

  it("springt rückwärts vor die Stelle und beginnt vorne wieder hinten", () => {
    expect(indexBefore(result, 1, 20)).toBe(0);
    expect(indexBefore(result, 2, 0)).toBe(1);
    expect(indexBefore(result, 1, 5)).toBe(2);
  });

  it("liefert -1 ohne Treffer", () => {
    const empty = { ...result, hits: [] };
    expect(indexAtOrAfter(empty, 1, 0)).toBe(-1);
    expect(indexBefore(empty, 1, 0)).toBe(-1);
  });
});

describe("DoubleShift", () => {
  it("öffnet bei zweimal Umschalt innerhalb von 400 ms", () => {
    const d = new DoubleShift();
    expect(d.keyDown("Shift", 0)).toBe(false);
    d.keyUp("Shift", 50);
    expect(d.keyDown("Shift", 300)).toBe(true);
  });

  it("nicht nach zu langer Pause oder bei Umschalt+Buchstabe", () => {
    const d = new DoubleShift();
    d.keyDown("Shift", 0);
    d.keyUp("Shift", 50);
    expect(d.keyDown("Shift", 600)).toBe(false);
    d.keyDown("A", 610);
    d.keyUp("Shift", 620);
    expect(d.keyDown("Shift", 700)).toBe(false);
  });
});
