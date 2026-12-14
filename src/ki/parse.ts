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

const PREAMBLE_LINE = /^\s*\\(documentclass|usepackage|title|author|date|maketitle)\b.*$/gm;

/**
 * Macht aus einem Codeblock einen Ausschnitt, der in einen TeXlinr-Eintrag passt: Ein komplettes
 * Dokument (\documentclass … \begin{document} … \end{document}) wird auf seinen Inhalt gekürzt.
 */
export function cleanSnippet(code: string): string {
  let c = code;
  const body = /\\begin\{document\}([\s\S]*?)(\\end\{document\}|$)/.exec(c);
  if (body) c = body[1];
  c = c.replace(PREAMBLE_LINE, "");
  return closeEnvironments(c.replace(/\n{3,}/g, "\n\n").trim());
}

/** Ergänzt fehlende \end{…} für Umgebungen, die die KI geöffnet, aber nicht geschlossen hat. */
export function closeEnvironments(code: string): string {
  const open: string[] = [];
  for (const m of code.matchAll(/\\(begin|end)\{([^}]+)\}/g)) {
    if (m[1] === "begin") open.push(m[2]);
    else {
      const i = open.lastIndexOf(m[2]);
      if (i !== -1) open.splice(i, 1);
    }
  }
  return open.reverse().reduce((c, env) => `${c}\n\\end{${env}}`, code);
}

const MATH = /\\\[([\s\S]+?)\\\]|\$\$([\s\S]+?)\$\$|\\begin\{(equation|align|gather|multline)(\*?)\}([\s\S]+?)\\end\{\3\4\}|\\\(([\s\S]+?)\\\)|\$([^$\n]+?)\$/g;

/** Alle Formeln eines Ausschnitts, bereit für KaTeX. Ohne Mathe-Umgebung gilt der ganze Text als Formel. */
export function formulasForPreview(code: string): string[] {
  const clean = cleanSnippet(code);
  const found: string[] = [];
  for (const m of clean.matchAll(MATH)) {
    if (m[1] ?? m[2]) found.push((m[1] ?? m[2]).trim());
    else if (m[3]) {
      // equation hat in KaTeX keine eigene Umgebung; align/gather/multline mit * schon.
      found.push(m[3] === "equation" ? m[5].trim() : `\\begin{${m[3]}*}${m[5]}\\end{${m[3]}*}`);
    } else if (m[6] ?? m[7]) found.push((m[6] ?? m[7]).trim());
  }
  // Ohne Mathe-Umgebung nur dann als Formel zeigen, wenn es nach einer Formel aussieht
  // (kein Code-Listing oder andere Umgebung, höchstens wenige Zeilen).
  const bare = !/\\begin\{/.test(clean) && clean.split("\n").length <= 4 ? [clean] : [];
  return (found.length ? found : bare).map((f) => f.replace(/\\(label|nonumber|notag)(\{[^}]*\})?/g, "").trim());
}

/** Teilt Fließtext in Text und abgesetzte Formeln ($$ … $$, \[ … \]) für die Vorschau. */
export type TextPart = { kind: "text"; text: string } | { kind: "math"; formula: string };

export function splitDisplayMath(text: string): TextPart[] {
  const parts: TextPart[] = [];
  let pos = 0;
  for (const m of text.matchAll(/\$\$([\s\S]+?)\$\$|\\\[([\s\S]+?)\\\]/g)) {
    if (m.index > pos) parts.push({ kind: "text", text: text.slice(pos, m.index) });
    parts.push({ kind: "math", formula: (m[1] ?? m[2]).trim() });
    pos = m.index + m[0].length;
  }
  if (pos < text.length) parts.push({ kind: "text", text: text.slice(pos) });
  return parts;
}
