# MIGRATION_PLAN – TeXlinr von Java Swing nach Rust + Tauri 2

> Grundlage: `PROJECT_ANALYSIS.md`, `FEATURE_MAPPING.md`, `JAVA_DEPENDENCIES.md`, `LATEX_ANALYSIS.md`.
> Prinzip: **Erst die Logik mit Golden-Master-Tests gegen Java, dann die Oberfläche.** Keine Funktion gilt als migriert, bevor ihr Test gegen die Java-Referenz grün ist.

---

## 1. Ziele und Leitplanken

1. Alle Funktionen aus `PROJECT_ANALYSIS.md` Kap. 4 bleiben erhalten (Checkliste in Kap. 7 dieses Plans).
2. `.tex` und `.bib` sind **byte-identisch** zur Java-Version (gleiches Projekt, gleiche Bilder, gleiche Einstellungen).
3. Bestehende `.xml`- und `.json`-Projekte und `img/figures.properties` lassen sich ohne Konvertierung öffnen. Gespeicherte Dateien bleiben für die Java-Version lesbar.
4. PDF-Erzeugung zunächst **exakt wie bisher** über latexmk/pdflatex/bibtex der lokalen Distribution. Tectonic nur als später evaluierte Option.
5. Keine JVM, Installer für Windows x64 (MSI/NSIS) und macOS (Apple Silicon, optional Intel, .app/.dmg, Signierung/Notarisierung).
6. Neues Projektverzeichnis (Ziel-Repo `nille10/TeXlinrRust`), das Java-Projekt bleibt unangetastet.

## 2. Offene Entscheidungen (vor oder in Phase B zu klären)

| # | Frage | Empfehlung |
|---|---|---|
| E1 | Wo liegt der Bilderordner `img/`? Bisher global neben der JAR. | `img/` **neben der Projektdatei**; für ungespeicherte Projekte ein Arbeitsordner im App-Datenverzeichnis. Einmaliger Import des alten Ordners anbieten. |
| E2 | Dashboard / Projektübersicht / Template-Manager aus dem Masterprompt? Existieren in Java nicht. | Nicht bauen. „Zuletzt geöffnete Datei“ beibehalten. Erweiterungen erst nach abgeschlossener Migration. |
| E3 | Kürzel-Konflikte (Öffnen = Strg+Q, Strg+Umschalt+Enter, Strg+1, Ctrl statt Cmd auf macOS) | Öffnen = CmdOrCtrl+O; alle Kürzel auf CmdOrCtrl; Baum-Toggle-All auf CmdOrCtrl+Umschalt+Enter, „Neuer Untereintrag“ behält das Menükürzel nur im Menü. |
| E4 | Bekannte Fehler beheben oder 1:1 übernehmen? (Undo nach Öffnen, kein Überschreibschutz, Akzentfarben nicht persistent, Header-Titel nicht „dirty“) | beheben, jeweils in der Doku vermerken. Die LaTeX-Ausgabe bleibt davon unberührt. |
| E5 | Abschnittstitel werden nicht escaped; Wurzeltitel nicht editierbar | Ausgabe unverändert lassen (Kompatibilität), im UI einen Hinweis bei Sonderzeichen zeigen; Wurzeltitel: **deine Wahl** |
| E6 | Java-Preferences übernehmen? | nein, neue Einstellungen mit denselben Standardwerten; letzter Pfad wird nicht migriert |
| E7 | Speicherformat-Standard für neue Projekte | XML (wie Java-Dialog-Reihenfolge), JSON weiterhin wählbar |
| E8 | Notizeditor | CodeMirror 6 (LaTeX-Hervorhebung, Autocomplete, Suche-Markierungen) statt einfachem Textfeld; Verhalten der Vervollständigung bleibt gleich |
| E9 | PDF-Vorschau | pdf.js im Frontend |

## 3. Zielarchitektur (Skizze, Ausarbeitung in Phase B)

```
TeXlinrRust/
├── src-tauri/
│   ├── src/
│   │   ├── main.rs, lib.rs          Tauri-Builder, State, Menü, Plugins, Logging
│   │   ├── commands/                dünne #[tauri::command]-Schicht (nur Validierung + Aufruf)
│   │   ├── project/  outline/  columns/  formalities/  sources/  images/
│   │   ├── latex/   (generator, templates/{standard,expert}, figures, cite, bibtex, escape, paper)
│   │   ├── pdf/     (detect, compiler, log_parser)
│   │   ├── export/  formats/{xml,json,clipboard}  search/  settings/  filesystem/  validation/
│   │   └── error.rs                 thiserror-Typen, serialisierbar fürs Frontend
│   ├── tests/                       Integrationstests + Golden Files
│   ├── capabilities/                minimale Tauri-Berechtigungen
│   └── tauri.conf.json
├── src/                             React + TS + Vite + Tailwind
│   ├── app/ outline/ editor/ search/ images/ formalities/ sources/ preview/ settings/
│   ├── components/                  Design-System
│   └── lib/ipc.ts                   typisierte Tauri-Aufrufe
├── reference/                       Java-Referenzdaten (Projekte, erzeugte .tex/.bib/.pdf)
├── docs/                            diese Analyse + Architekturentscheidungen (ADR)
└── .github/workflows/               CI (Lint, Tests, Builds Win/macOS)
```

Grundsätze:
- **Rust hält den Projektzustand** (eine Quelle der Wahrheit, Undo/Redo im Backend). Das Frontend bekommt Snapshots/Patches über Commands und Events.
- Geschäftslogik ohne Tauri-Abhängigkeit (reine Crates/Module, testbar mit `cargo test`).
- Dateisystem nur über `filesystem` (Pfadprüfung, atomares Schreiben über Temp-Datei + Rename, Überschreib-Rückfrage im UI).
- Externe Prozesse nur über `pdf::compiler` mit fester Whitelist (`latexmk`, `pdflatex`, `bibtex`, `biber`), festen Argumenten, Arbeitsverzeichnis = Build-Ordner, Timeout.
- Tauri-Capabilities: kein generischer `fs`- oder `shell`-Zugriff für das Frontend; Dialog, Clipboard (Text), Opener (nur Handbuch-URL und Bilderordner).

## 4. Konkrete Migrationsreihenfolge

Jeder Schritt: implementieren → Tests schreiben → Tests ausführen → mit Java-Referenz vergleichen → Doku aktualisieren → `cargo build` und `npm run build` grün.

### Schritt 0 – Referenzdaten erzeugen (vor jeder Rust-Zeile)
- Mit der vorhandenen `TeXlinr-1.0.0.jar` für einen Satz Referenzprojekte jeweils `.tex`, `.bib`, `.xml`, `.json` und `.pdf` erzeugen.
- Referenzprojekte: `Beispielprojekt.xml` (EXPERT, Titelseite, Quellen, Bilder), dieselbe Datei auf STANDARD umgestellt, ohne Titelseite, ohne Seitenzahlen, „Vor jedem Haupteintrag“, Nicht-A4 (148 mm, 21 cm, 8 inch), ohne Quellen, unbekannte `\fig:`/`\cite:`-Kürzel, Sonderzeichen in Metadaten, `Aufbau Documentation.xml`, ein JSON-Projekt, ein Projekt mit Spalten.
- Die vier Bilder des Beispielprojekts (`logo.png`, `architektur.png`, `messaufbau.png`, `ergebnis.png`) müssen dafür vorliegen. **Sie sind im übergebenen Ordner nicht enthalten.**
- Das geht nur auf deinem Rechner (Java + TeX nötig) oder in CI mit Java + TeX Live.

### Schritt 1 – Domänenmodell (`outline`, `columns`, `formalities`, `sources`, `project`)
Reine Datentypen mit serde, Standardwerte, Normalisierung (`LatexSettings`-Konstruktorregeln, Logo-Label), Ebenenregeln. Unit-Tests.

### Schritt 2 – Dateiformate (`formats::xml`, `formats::json`)
Lesen aller Referenzprojekte, Schreiben byte-gleich zur Java-Ausgabe (Attributreihenfolge, Einrückung, leere Elemente), Rundlauf-Tests (Java-Datei → Rust → Datei identisch). Fehlerfälle (unbekannter Spaltentyp, fehlende Wurzel).

### Schritt 3 – LaTeX-Kern (`latex::*`, `sources::bibtex`)
`escapeLatex`, Papierformat, `\cite:`-Expansion, `\fig:`-Expansion, `figure`-Block, BibTeX-Writer, Schlüsselvorschlag, beide Vorlagen, Titelseite, Bibliografie. **Golden-Master-Tests gegen Schritt 0** (exakter Byte-Vergleich).

### Schritt 4 – Bilder (`images`)
Ordner einlesen, Properties lesen/schreiben (kompatibel), Import mit Namensbereinigung und Konvertierung, Labels, Umbenennen, Papierkorb, Kopieren beim Export inkl. mtime. Tests mit Temp-Verzeichnissen.

### Schritt 5 – PDF (`pdf`, `export`)
TeX-Erkennung, latexmk-Weg, Fallback-Weg, Präambel-Marker, Bereinigung, Retry, Timeout + Prozessbaum, macOS-PATH, Log-Auswertung (max. 15 Zeilen). Integrationstest mit installiertem TeX Live (CI) und Vergleich: Seitenzahl + extrahierter Text pro Seite gegen Referenz-PDF, zusätzlich visueller Diff (Rendering + Pixeltoleranz).

### Schritt 6 – Outline-Operationen und Undo/Redo (`outline`, `formats::clipboard`, `search`)
Alle Commands inkl. Mehrfachauswahl, Verschieben, Einfügen mit Tiefenprüfung, Zwischenablage-XML, Suche. Property-Tests für Baumregeln (max. 3 Ebenen nie überschritten).

### Schritt 7 – Tauri-Grundgerüst und Design-System (Phase C)
App-Shell, Sidebar, Toolbar, Statusleiste, Menü, Hell/Dunkel, Akzentfarben, Fehler-Toasts, Logging, typisierte IPC.

### Schritt 8 – UI-Bereiche (Phase D, je Bereich gegen die Funktionsliste abhaken)
1. Gliederung + Spalten + Notizeditor (Kernarbeitsfläche)
2. PDF-Vorschau + Build + Fehlerdialog
3. Formalitäten
4. Quellen
5. Bilder
6. Suche (Shift+Shift) und Vervollständigung
7. Dateien: Neu/Öffnen/Speichern/Speichern unter/Schließen-Rückfrage, letzte Datei, Exporte
8. Einstellungen, Hilfe, alle Tastenkürzel

### Schritt 9 – Qualitätssicherung (Phase E)
End-to-End-Tests (z. B. WebDriver für Tauri) für die Kernabläufe, kompletter Vergleich aller Referenzprojekte, manuelle Abnahme auf Windows und macOS.

### Schritt 10 – Veröffentlichung (Phase F)
GitHub Actions: Matrix `windows-latest` (x64, MSI + NSIS), `macos-latest` (aarch64, optional x86_64 oder Universal), Signierung (Windows Code Signing optional, Apple Developer ID + Notarisierung über Secrets), Release-Entwürfe.

### Schritt 11 – Tectonic-Evaluation (optional, nach Schritt 9)
Beide Vorlagen mit Beispielprojekt über Tectonic bauen, mit pdfLaTeX-Referenz vergleichen (Paketverfügbarkeit, BibTeX, Schrift, Umbrüche, Offline-Verhalten, Bundle-Größe, Build-Aufwand für Windows/macOS). Entscheidung dokumentieren. Kein Wechsel ohne grünen Vergleich.

## 5. Teststrategie

| Ebene | Inhalt | Werkzeug |
|---|---|---|
| Unit | Escaping, Papierformat, Faktorformat, Kürzel-Parser, BibTeX-Felder, Schlüsselvorschlag, Ebenenregeln, Commands, Properties | `cargo test` |
| Golden Master | `.tex`/`.bib`/`.xml`/`.json` byte-gleich zur Java-Ausgabe | Referenzdateien in `reference/`, Diff bei Fehlern |
| Integration | Projekt erstellen, speichern, laden, Dokument generieren, LaTeX-Export, PDF-Kompilierung, Bilderimport | `src-tauri/tests/`, Temp-Dirs, TeX Live in CI |
| PDF-Vergleich | Seitenzahl, Text je Seite, visueller Diff | `pdftotext`/`pdftoppm` (poppler) in CI |
| Frontend | Komponenten, Shortcuts, Vervollständigung | Vitest + Testing Library |
| E2E | Kernabläufe in der echten App | tauri-driver / WebDriver |
| Abnahme | Funktionsliste Kap. 7 vollständig abgehakt | Checkliste im Repo |

## 6. Technische Risiken

| Risiko | Wahrscheinlichkeit | Auswirkung | Gegenmaßnahme |
|---|---|---|---|
| **Byte-Gleichheit der `.tex`** verfehlt (Whitespace, Tabs, Rundung `%.1f`, Faktorformat, Reihenfolge der Expansion) | mittel | hoch | Golden-Master-Tests ab Schritt 3, Wortlaut der Präambeln als Konstanten aus dem Java-Code übernehmen |
| **PDF nicht identisch**, obwohl `.tex` gleich (andere TeX-Version/Pakete auf dem Rechner) | mittel | mittel | Gleiche Distribution für Vergleich verwenden; Vergleich über Text + visuellen Diff mit Toleranz statt Bitgleichheit |
| **Bilderordner-Umzug** (global → pro Projekt) bricht bestehende Projekte | hoch, wenn E1 so entschieden | mittel | Import-Assistent, alter Ordner bleibt lesbar; alternativ globaler Ordner wie bisher |
| Fehlende Referenzbilder des Beispielprojekts | sicher | mittel | Bilder von dir oder Platzhalterbilder gleicher Namen für die Tests |
| **Prozessverwaltung unter Windows** (latexmk startet Perl/pdflatex, MiKTeX-Paket-Installer-Dialoge, Konsolenfenster blitzen auf) | mittel | mittel | `CREATE_NO_WINDOW`, Job Objects zum Beenden, MiKTeX-Auto-Install-Verhalten testen |
| **macOS PATH / Gatekeeper**: GUI-App findet TeX nicht, Notarisierung | mittel | mittel | PATH-Ergänzung wie Java + konfigurierbarer TeX-Pfad nur falls nötig; Notarisierung in CI früh testen |
| WebView-Unterschiede (WebView2 vs. WKWebView) bei Drag & Drop von Dateien, Shortcuts (Cmd vs. Ctrl), Shift+Shift | mittel | mittel | Tauri-eigene Drag-Drop-Events statt HTML-File-Drop; E2E auf beiden Plattformen |
| PDF-Vorschau-Performance bei großen Dokumenten (pdf.js) | niedrig–mittel | mittel | nur sichtbare Seiten rendern, Worker, Cache, alte Ansicht bis zum Neurender halten (wie Java) |
| Datei-Zugriff aus dem WebView auf `main.pdf` | niedrig | mittel | PDF als Bytes über Command oder per `asset:`-Protokoll mit eng begrenztem Scope |
| Undo/Redo-Semantik mit stabilen IDs statt Objekt-Referenzen | niedrig | mittel | Commands auf Knoten-IDs, Property-Tests |
| Rust-`regex` ohne Lookaround (BibTeX-Seiten, Vervollständigung) | sicher | niedrig | manuelle Scanner; Vervollständigung läuft ohnehin in JS |
| Java-Properties- und JSON-Sonderformat | mittel | niedrig | eigene kleine Writer, Rundlauf-Tests mit echten Dateien |
| Tectonic: XeTeX statt pdfLaTeX, Online-Nachladen, schwere C-Abhängigkeiten | hoch | hoch (falls Pflicht) | nur optional, nach Vergleichstest (Schritt 11) |
| Scope-Ausweitung (Dashboard, Templates, Kapitel), die es in Java nicht gibt | mittel | mittel | Entscheidung E2, Funktionsliste als Abnahmegrenze |
| Signier-Zertifikate (Apple Developer ID, ggf. Windows) fehlen | mittel | niedrig für Tests, hoch für Release | früh klären; unsignierte Builds für interne Tests |

## 7. Abnahme-Checkliste (Migration ist erst fertig, wenn alles abgehakt ist)

Die Punkte werden mit `docs/ABNAHME.md` unter Windows und macOS manuell abgehakt; dort steht auch, was die automatischen Tests (Phase E) bereits abdecken.

- [ ] Gliederung: Root-/Geschwister-/Untereintrag, Umbenennen (Doppelklick, CmdOrCtrl+Enter), Löschen (Entf/Rücktaste, Mehrfach), Promote/Demote, Drag & Drop, Cut/Copy/Paste mit Spalten, Auf/Zu (einzeln, alle, Toggle), max. 3 Ebenen mit Meldungen, Undo/Redo für alle bisherigen Commands, Hover, Notiz-Symbol
- [ ] Spalten: Checkbox/Text, hinzufügen, umbenennen, entfernen, Werte speichern/laden, Löschbereinigung
- [ ] Notizen: Live-Speichern, Vervollständigung `\cite:`, `\fig:`, Kürzel, Strg+Leertaste
- [ ] Suche: Shift+Shift, Enter/Shift+Enter/Pfeile, Trefferzähler, Markierungen, Esc
- [ ] Bilder: Raster mit Thumbnails (auch PDF), Import (Dialog + DnD, GIF/BMP→PNG), Platzierung, Breite, Beschriftung, Label (Validierung, Vorschlag, „Neu“), Code-Vorschau + Kopieren, Umbenennen, Entfernen (Papierkorb), Ordner öffnen, Aktualisieren, Auto-Refresh, `figures.properties` kompatibel
- [ ] Formalitäten: alle Felder, Aktiv/Inaktiv-Logik, Logo-Auswahl mit Hinweis, Seitenbreite/Einheit, Umbrüche, Seitenzahlen, Standardwerte
- [ ] Quellen: 9 Arten, Pflichtfelder, ⚠-Markierung, Schlüsselvorschlag + „Neu erzeugen“, Eindeutigkeit, Organisation, Abrufdatum, Duplizieren, Löschen, .bib-Vorschau/Kopieren/Speichern
- [ ] Dateien: Neu, Öffnen, Speichern, Speichern unter (XML/JSON), Dirty-Titel, Schließen-Rückfrage, letzte Datei beim Start
- [ ] Export: LaTeX (+ img/ + references.bib), PDF (mit Überschreib-Rückfrage), Build F5/CmdOrCtrl+B
- [ ] PDF: latexmk + Fallback, Präambel-Marker, Retry, Timeout, Fehlerdialog (5 Zeilen + Log), letzte gute Vorschau bleibt
- [ ] Vorschau: Zoom-Stufen, Mausrad-Zoom zum Cursor, Fit-Width, 100 %, Pan, Doppelklick, Scrollposition halten
- [ ] Einstellungen: Dark Mode, Vollbild, Auswahl nach Löschen, Notiz-Icon, 3 Akzentfarben + Reset
- [ ] Hilfe: Handbuch-Link
- [ ] Alle Tastenkürzel laut `PROJECT_ANALYSIS.md` 4.12 (nach Entscheidung E3)
- [x] Golden-Master: alle Referenzprojekte `.tex`/`.bib` byte-gleich (`tests/golden.rs`; PDF-Build und -Text zusätzlich in `tests/tex_build.rs`)
- [ ] Builds: Windows x64 MSI/EXE, macOS arm64 .app/.dmg (signiert/notarisiert für Release)
