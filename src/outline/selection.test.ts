import { describe, expect, it } from "vitest";
import { dropAllowed, dropPosition, dropTarget } from "./selection";

const row = (id: number, parent: number, index: number, depth: number, children = 0) =>
  ({ node: { id, children: Array.from({ length: children }) }, parent, index, depth });

describe("dropPosition", () => {
  it("teilt die Zeile in oben, Mitte und unten", () => {
    expect(dropPosition(2, 24)).toBe("before");
    expect(dropPosition(12, 24)).toBe("on");
    expect(dropPosition(22, 24)).toBe("after");
  });
});

describe("dropTarget", () => {
  it("auf einen Eintrag: als letztes Kind", () => {
    expect(dropTarget(row(5, 0, 1, 0), "on", false)).toEqual({ parent: 5, index: null, depth: 1 });
  });

  it("zwischen Einträgen: im selben Elternknoten davor bzw. danach", () => {
    expect(dropTarget(row(5, 1, 2, 1), "before", false)).toEqual({ parent: 1, index: 2, depth: 1 });
    expect(dropTarget(row(5, 1, 2, 1), "after", false)).toEqual({ parent: 1, index: 3, depth: 1 });
  });

  it("unter einem aufgeklappten Eintrag mit Kindern: als erstes Kind", () => {
    expect(dropTarget(row(5, 0, 0, 0, 2), "after", true)).toEqual({ parent: 5, index: 0, depth: 1 });
    // zugeklappt: hinter den ganzen Teilbaum
    expect(dropTarget(row(5, 0, 0, 0, 2), "after", false)).toEqual({ parent: 0, index: 1, depth: 0 });
  });
});

describe("dropAllowed", () => {
  // 1 ─ 3 ─ 4, 2
  const parents = new Map([[1, 0], [3, 1], [4, 3], [2, 0]]);

  it("verbietet den gezogenen Eintrag und seinen Teilbaum", () => {
    expect(dropAllowed(parents, [1], 1)).toBe(false);
    expect(dropAllowed(parents, [1], 4)).toBe(false);
    expect(dropAllowed(parents, [3, 2], 4)).toBe(false);
  });

  it("erlaubt andere Einträge, aber nicht „nirgends“", () => {
    expect(dropAllowed(parents, [4], 2)).toBe(true);
    expect(dropAllowed(parents, [4], 1)).toBe(true);
    expect(dropAllowed(parents, [4], null)).toBe(false);
  });
});
