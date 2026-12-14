/** Schnellaktionen über dem Eingabefeld. Sie arbeiten immer mit dem sichtbaren Kontext. */
export interface QuickAction {
  id: string;
  label: string;
  prompt: string;
}

const REWRITE = " Gib den vollständigen neuen Text in genau einem Codeblock mit der Sprache text aus. "
  + "LaTeX-Befehle (\\cite{}, \\ref{}, \\label{}, Formeln, Umgebungen) bleiben unverändert.";

export const QUICK_ACTIONS: QuickAction[] = [
  {
    id: "paragraph",
    label: "Stichpunkte → Absatz",
    prompt: "Formuliere aus den Stichpunkten einen zusammenhängenden wissenschaftlichen Absatz auf Deutsch. "
      + "Verwende nur Inhalte aus dem Text, füge nichts hinzu." + REWRITE,
  },
  {
    id: "smooth",
    label: "Sprachlich glätten",
    prompt: "Glätte den Text sprachlich (Grammatik, Rechtschreibung, Stil, Lesefluss), ohne den Inhalt zu ändern."
      + REWRITE,
  },
  {
    id: "shorten",
    label: "Kürzen",
    prompt: "Kürze den Text deutlich, ohne wesentliche Aussagen zu verlieren." + REWRITE,
  },
  {
    id: "english",
    label: "Ins Englische",
    prompt: "Übersetze den Text ins Englische, im Stil einer wissenschaftlichen Arbeit." + REWRITE,
  },
  {
    id: "check",
    label: "Formeln prüfen",
    prompt: "Prüfe alle Formeln im Text auf Fehler in der LaTeX-Syntax und in der Mathematik. Nenne jeden "
      + "Fehler kurz mit Erklärung. Gibt es Fehler, gib danach den korrigierten Text vollständig in genau einem "
      + "Codeblock mit der Sprache text aus; sonst sag in einem Satz, dass alles stimmt.",
  },
];
