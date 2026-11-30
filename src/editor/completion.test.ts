import { describe, expect, it } from "vitest";
import { candidates, filterItems, findContext, shortcutItems } from "./completion";

const figures = [
  { insert: "fig:aufbau", detail: "aufbau.png" },
  { insert: "fig:ablauf", detail: "ablauf.png" },
  { insert: "tab:werte", detail: "werte.png" },
];
const citations = [
  { insert: "Knuth1984", detail: "The TeXbook (1984)" },
  { insert: "Lamport1994", detail: "LaTeX (1994)" },
];

describe("findContext", () => {
  it("erkennt Zitate, auch nach einem Komma", () => {
    expect(findContext("siehe \\cite:Kn", 10)).toEqual({ kind: "cite", start: 22, typed: "Kn" });
    expect(findContext("\\cite:Knuth1984,La", 0)).toEqual({ kind: "cite", start: 16, typed: "La" });
    expect(findContext("\\cite:", 0)).toEqual({ kind: "cite", start: 6, typed: "" });
  });

  it("erkennt Labels und Kürzel", () => {
    expect(findContext("Bild \\fig:au", 0)).toEqual({ kind: "figure", start: 6, typed: "fig:au" });
    expect(findContext("x \\ci", 0)).toEqual({ kind: "shortcut", start: 3, typed: "ci" });
  });

  it("ignoriert maskierte Backslashes und Text ohne Kürzel", () => {
    expect(findContext("\\\\cite:Kn", 0)).toBeNull();
    expect(findContext("\\\\ci", 0)).toBeNull();
    expect(findContext("normaler Text", 0)).toBeNull();
    expect(findContext("\\cite:Kn ", 0)).toBeNull();
  });
});

describe("Vorschläge", () => {
  it("sortiert Präfix-Treffer vor enthaltenen", () => {
    expect(filterItems(figures, "AB").map((i) => i.insert)).toEqual(["fig:ablauf", "tab:werte"]);
    expect(filterItems(citations, "port").map((i) => i.insert)).toEqual(["Lamport1994"]);
    expect(filterItems(citations, "").length).toBe(2);
  });

  it("bietet cite: und Label-Präfixe als Kürzel an", () => {
    expect(shortcutItems(figures, citations, "")).toEqual([
      { insert: "cite:", detail: "Quelle zitieren" },
      { insert: "fig:", detail: "Abbildung einfügen" },
      { insert: "tab:", detail: "Abbildung einfügen" },
    ]);
    expect(shortcutItems(figures, [], "c")).toEqual([]);
    expect(shortcutItems(figures, citations, "f").map((i) => i.insert)).toEqual(["fig:"]);
  });

  it("schließt, wenn der einzige Vorschlag schon getippt ist", () => {
    expect(candidates({ kind: "cite", start: 0, typed: "knuth1984" }, figures, citations)).toBeNull();
    expect(candidates({ kind: "shortcut", start: 0, typed: "cite" }, figures, citations)).toHaveLength(1);
    expect(candidates({ kind: "figure", start: 0, typed: "xyz:" }, figures, citations)).toBeNull();
  });
});
