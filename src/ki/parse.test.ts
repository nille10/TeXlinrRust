import { describe, expect, it } from "vitest";
import { formulaForPreview, isMath, parseAnswer, stripThinking } from "./parse";

describe("parseAnswer", () => {
  it("trennt Text und Codeblöcke", () => {
    const segs = parseAnswer("Hier:\n```latex\n\\sum_{n=1}^{N} x\n```\nAnnahme: N beliebig.");
    expect(segs).toEqual([
      { kind: "text", text: "Hier:" },
      { kind: "code", lang: "latex", code: "\\sum_{n=1}^{N} x", closed: true },
      { kind: "text", text: "Annahme: N beliebig." },
    ]);
  });

  it("zeigt einen noch offenen Codeblock beim Streamen", () => {
    expect(parseAnswer("```latex\n\\frac{a}")).toEqual([
      { kind: "code", lang: "latex", code: "\\frac{a}", closed: false },
    ]);
  });

  it("entfernt Denkphasen", () => {
    expect(stripThinking("<think>hm</think>\nAntwort")).toBe("Antwort");
    expect(stripThinking("<think>noch am Denken")).toBe("");
  });
});

describe("Formel-Vorschau", () => {
  it("entfernt Begrenzer", () => {
    expect(formulaForPreview("$$ a+b $$")).toBe("a+b");
    expect(formulaForPreview("\\[x\\]")).toBe("x");
    expect(formulaForPreview("\\sum x")).toBe("\\sum x");
  });

  it("nur für LaTeX", () => {
    expect(isMath("latex")).toBe(true);
    expect(isMath("")).toBe(true);
    expect(isMath("python")).toBe(false);
  });
});
