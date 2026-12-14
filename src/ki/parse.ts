/** Zerlegt eine KI-Antwort in Text und Codeblöcke (```lang … ```). */
export type Segment =
  | { kind: "text"; text: string }
  | { kind: "code"; lang: string; code: string; closed: boolean };

/** Denkphasen mancher Modelle (`<think>…</think>`) gehören nicht in die Antwort. */
export function stripThinking(text: string): string {
  return text.replace(/<think>[\s\S]*?(<\/think>\s*|$)/g, "");
}

export function parseAnswer(raw: string): Segment[] {
  const text = stripThinking(raw);
  const segments: Segment[] = [];
  const fence = /```([^\n`]*)\n?/g;
  let pos = 0;
  for (;;) {
    fence.lastIndex = pos;
    const open = fence.exec(text);
    if (!open) break;
    if (open.index > pos) segments.push({ kind: "text", text: text.slice(pos, open.index) });
    const start = open.index + open[0].length;
    const end = text.indexOf("```", start);
    const lang = open[1].trim().toLowerCase();
    if (end === -1) {
      segments.push({ kind: "code", lang, code: text.slice(start).replace(/\n$/, ""), closed: false });
      return tidy(segments);
    }
    segments.push({ kind: "code", lang, code: text.slice(start, end).replace(/\n$/, ""), closed: true });
    pos = end + 3;
  }
  if (pos < text.length) segments.push({ kind: "text", text: text.slice(pos) });
  return tidy(segments);
}

function tidy(segments: Segment[]): Segment[] {
  return segments
    .map((s) => (s.kind === "text" ? { ...s, text: s.text.replace(/^\n+|\n+$/g, "") } : s))
    .filter((s) => s.kind === "code" || s.text.trim() !== "");
}

/** Sprachen, für die eine Formel-Vorschau sinnvoll ist. */
export function isMath(lang: string): boolean {
  return ["", "latex", "tex", "math", "katex"].includes(lang);
}

/** Entfernt Mathe-Begrenzer, die KaTeX nicht braucht ($$ … $$, \[ … \], $ … $). */
export function formulaForPreview(code: string): string {
  let f = code.trim();
  const pairs: [string, string][] = [["$$", "$$"], ["\\[", "\\]"], ["\\(", "\\)"], ["$", "$"]];
  for (const [a, b] of pairs) {
    if (f.startsWith(a) && f.endsWith(b) && f.length > a.length + b.length) {
      f = f.slice(a.length, f.length - b.length).trim();
      break;
    }
  }
  return f;
}
