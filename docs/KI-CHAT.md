# KI-Assistent

Der KI-Assistent hilft beim Schreiben: LaTeX-Formeln erzeugen, Text des gewählten Eintrags
ausformulieren, glätten, kürzen, übersetzen und Formeln prüfen. Er braucht einen eigenen API-Token
eines OpenAI-kompatiblen Dienstes, standardmäßig der SAIA Academic Cloud der GWDG. Ohne Token
erscheint der Knopf trotzdem, das Panel verweist dann auf Einstellungen → KI-Verbindung.

Der Assistent hängt am Cargo-Feature `ki-chat`, das standardmäßig an ist. Eine Version ganz ohne
Assistent (kein Knopf, kein Panel, keine Einstellungen):

```bash
npm run tauri build -- --no-default-features
```

## Grundregeln

- API-Token nur im Schlüsselspeicher des Betriebssystems, API-Aufrufe nur in Rust.
- Chat nur im Arbeitsspeicher; Schließen des Panels leert ihn.
- Jede Änderung der KI am Dokument ist ein einzelner Schritt für Strg+Z / Strg+Y.

## Stand

- Phase 1 (UI): KI-Knopf unten links (Strg+K), Chat-Panel neben der Vorschau mit
  Platzhalter-Antworten, Einstellungen → KI-Verbindung (Token-Feld maskiert, Modell).
- Einstellungen: API-Adresse einstellbar (Standard `https://chat-ai.academiccloud.de/v1`,
  OpenAI-kompatibel laut docs.ai.gwdg.de), Modell frei wählbar mit Vorschlägen.
- Phase 2 (Formel-Chat):
  - Token im Schlüsselspeicher (Crate `keyring`, Windows: Anmeldeinformationsverwaltung, Eintrag
    `ki-api-token` / Dienst `TeXlinr`). Die Oberfläche sieht nur `••••abcd`.
  - Adresse und Modell in `ki.json` im App-Konfigurationsordner (ohne Token).
  - `src-tauri/src/ki/`: Anfragen an `{Adresse}/chat/completions` mit Streaming, Modellliste von
    `{Adresse}/models`, System-Prompt, verständliche Fehler (kein Token, Token abgelehnt, keine
    Verbindung, Rate-Limit, Modell nicht gefunden). Chat-Inhalte werden nicht geloggt.
  - Antworten mit Codeblöcken, Kopieren-Knopf und Formel-Vorschau (KaTeX, wird erst bei Bedarf geladen).
  - Abbrechen-Knopf während der Antwort; „Neuer Chat“ und Schließen brechen ebenfalls ab.
- Phase 3 (Kontext-Chat):
  - Ist in der Gliederung ein Eintrag gewählt, zeigt das Panel über dem Eingabefeld
    „📎 Kontext: Titel“; mit ✕ geht die nächste Frage ohne Kontext, „anfügen“ holt ihn zurück.
  - Ist im Editor Text markiert, geht nur die Markierung mit („Markierung: Titel · N Zeichen“).
  - Leere Einträge gehen nicht mit; ab 12 000 Zeichen erscheint ein Hinweis, nur einen Teil zu markieren.
  - Der Kontext hängt in Rust sichtbar abgegrenzt an der letzten Frage; die Frage im Chat zeigt,
    was mitging. Nichts davon wird gespeichert.
- Phase 4 (Übernehmen und Schnellaktionen):
  - An jedem Codeblock (bzw. an Antworten ohne Codeblock): „Ersetzen“ (mit Vorher-Nachher-Ansicht),
    „Darunter einfügen“, „An Cursor einfügen“, „Kopieren“.
  - Ersetzen trifft den Eintrag bzw. die Markierung der Frage; hat sich die Stelle verschoben, wird
    sie wiedergefunden, sonst gibt es eine Meldung statt einer falschen Änderung.
  - Jede Übernahme ist genau ein Schritt der Editor-Historie (`isolateHistory`), danach liegt der
    Fokus im Editor: Strg+Z macht sie rückgängig, Strg+Y stellt sie wieder her.
  - Schnellaktionen über dem Eingabefeld (nur mit Kontext): Stichpunkte → Absatz, Sprachlich
    glätten, Kürzen, Ins Englische, Formeln prüfen.
  - Mit Kontext gehen die Quellen-Schlüssel des Projekts mit; die KI darf nur diese zitieren und
    lässt \cite{}, \ref{}, \label{}, Formeln und Umgebungen unverändert.
