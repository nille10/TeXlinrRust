import { describe, expect, it } from "vitest";
import { cleanSnippet, closeEnvironments, formulasForPreview, isMath, parseAnswer, splitDisplayMath, stripThinking } from "./parse";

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
  const doc = "\\documentclass{article}\n\\usepackage{amsmath}\n\\begin{document}\n\n\\[\n\\frac{dN}{dt} = rN\n\\]\n\n\\end{document}";

  it("kürzt ein ganzes Dokument auf den Inhalt", () => {
    expect(cleanSnippet(doc)).toBe("\\[\n\\frac{dN}{dt} = rN\n\\]");
  });

  it("findet Formeln in Umgebungen und nackte Formeln", () => {
    expect(formulasForPreview(doc)).toEqual(["\\frac{dN}{dt} = rN"]);
    expect(formulasForPreview("$$ a+b $$")).toEqual(["a+b"]);
    expect(formulasForPreview("Es gilt $x$ und\n\\[y\\]")).toEqual(["x", "y"]);
    expect(formulasForPreview("\\begin{equation}\\label{e} z \\end{equation}")).toEqual(["z"]);
    expect(formulasForPreview("\\begin{align}a&=b\\end{align}")).toEqual(["\\begin{align*}a&=b\\end{align*}"]);
    expect(formulasForPreview("\\sum x")).toEqual(["\\sum x"]);
  });

  it("ergänzt fehlendes \\end und zeigt bei Code-Listings keine Vorschau", () => {
    const listing = "\\begin{lstlisting}[language=Python]\ndef f(n):\n    return n";
    expect(closeEnvironments(listing)).toBe(`${listing}\n\\end{lstlisting}`);
    expect(cleanSnippet(listing)).toBe(`${listing}\n\\end{lstlisting}`);
    expect(closeEnvironments("\\begin{a}\\begin{b}x\\end{b}")).toBe("\\begin{a}\\begin{b}x\\end{b}\n\\end{a}");
    expect(formulasForPreview(listing)).toEqual([]);
  });

  it("erkennt abgesetzte Formeln im Fließtext", () => {
    expect(splitDisplayMath("Form: $$\\frac{a}{b}$$ fertig")).toEqual([
      { kind: "text", text: "Form: " },
      { kind: "math", formula: "\\frac{a}{b}" },
      { kind: "text", text: " fertig" },
    ]);
  });

  it("nur für LaTeX", () => {
    expect(isMath("latex")).toBe(true);
    expect(isMath("")).toBe(true);
    expect(isMath("python")).toBe(false);
  });
});
