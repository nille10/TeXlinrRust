import { describe, expect, it } from "vitest";
import { anchoredScroll, fitZoom, layout, nextPreset, renderScale, wheelZoom, zoomLabel } from "./zoom";

describe("Zoom", () => {
  it("springt zur nächsten Stufe", () => {
    expect(nextPreset(0.48, true)).toBe(0.5);
    expect(nextPreset(0.48, false)).toBe(0.33);
    expect(nextPreset(1, true)).toBe(1.25);
    expect(nextPreset(4, true)).toBe(4);
    expect(nextPreset(0.25, false)).toBe(0.25);
  });

  it("zoomt mit dem Mausrad stufenlos und begrenzt", () => {
    expect(wheelZoom(1, -1)).toBeCloseTo(1.12);
    expect(wheelZoom(1, 1)).toBeCloseTo(1 / 1.12);
    expect(wheelZoom(3.9, -5)).toBe(4);
    expect(wheelZoom(0.3, 5)).toBe(0.25);
  });

  it("passt an die Breite an und beschriftet", () => {
    expect(fitZoom(848, [400, 800])).toBe(1);
    expect(zoomLabel(0.48)).toBe("48 %");
  });

  it("rundet die Render-Auflösung", () => {
    expect(renderScale(1, 2)).toBeCloseTo(2);
    expect(renderScale(4, 2)).toBeCloseTo(216 / 96);
    expect(renderScale(0.5, 1)).toBeCloseTo(48 / 96);
  });
});

describe("Seitenanordnung", () => {
  it("stapelt und zentriert die Seiten", () => {
    const l = layout([100, 50], [200, 100], 1, 400, 300);
    expect(l.contentW).toBe(100);
    expect(l.contentH).toBe(200 + 16 + 100);
    expect(l.originX).toBe(150);
    expect(l.pages[1]).toEqual({ x: 175, y: 24 + 216, w: 50, h: 100 });
    expect(l.height).toBe(316 + 48);
  });

  it("hält den Punkt unter dem Mauszeiger fest", () => {
    const before = layout([100], [1000], 1, 200, 200);
    const after = layout([100], [1000], 2, 200, 200);
    const s = anchoredScroll(before, after, { x: 0, y: 100 }, { x: 100, y: 100 }, { w: 200, h: 200 });
    // Dokumentpunkt y = 200 - 24 = 176 → bei Zoom 2: 24 + 352 - 100
    expect(s.y).toBe(276);
  });
});
