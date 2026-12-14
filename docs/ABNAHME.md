# Abnahme-Checkliste für den manuellen Test (Windows und macOS)

Diese Liste ergänzt die automatischen Tests. Sie folgt der Abnahme-Checkliste aus
`docs/migration-analysis/MIGRATION_PLAN.md` §7 und nennt zu jedem Punkt, was bereits automatisch
geprüft wird und was nur ein Mensch am echten System prüfen kann. Bitte jeden Punkt einmal unter
**Windows x64** und einmal unter **macOS (Apple Silicon)** abhaken.

## Vorbereitung

1. Installationspaket aus dem letzten grünen CI-Lauf des Branches laden
   (GitHub → Actions → CI → Artefakte `texlinr-x86_64-pc-windows-msvc` bzw.
   `texlinr-aarch64-apple-darwin`).
2. Die Pakete sind noch nicht signiert (folgt in Phase F):
   - Windows: SmartScreen-Hinweis mit „Weitere Informationen“ → „Trotzdem ausführen“ bestätigen.
   - macOS: Die App aus dem DMG nach „Programme“ ziehen, dann einmal per Rechtsklick → „Öffnen“
     starten (oder in den Systemeinstellungen unter „Datenschutz & Sicherheit“ freigeben).
3. Eine TeX-Distribution installieren, falls noch keine vorhanden ist: unter Windows
   [MiKTeX](https://miktex.org/download), unter macOS [MacTeX](https://tug.org/mactex/) oder BasicTeX.
4. Zum Vergleich die Java-Version (`TeXlinr-1.0.0.jar`) bereithalten. Das Java-Projekt wird dabei
   nicht verändert; für den Vergleich nur Kopien der Projektdateien verwenden.

## Was automatisch geprüft wird

| Bereich | Test | Läuft in CI |
|---|---|---|
| LaTeX- und BibTeX-Ausgabe aller 18 Referenzfälle, XML/JSON-Export, Zwischenablage, `figures.properties`: Byte für Byte wie Java | `crates/texlinr-core/tests/golden.rs` | Windows, macOS, Linux |
| Ablauf Import → Bearbeiten → Rückgängig → Speichern → Öffnen → Speichern unter → LaTeX-Export (Byte für Byte wie Java) → PDF | `crates/texlinr-core/tests/workflow.rs` | alle (PDF-Schritt nur mit TeX) |
| PDF-Build aller 18 Referenzfälle: Erfolg und Fehlermeldungen wie beim Java-Compiler, PDF-Text identisch (`TEXLINR_PDF_TEXT=1`) | `crates/texlinr-core/tests/tex_build.rs` | nur mit TeX (im Entwicklungscontainer) |
| Gliederungsbefehle, Undo/Redo, Quellen, Bilder, Suche, Zoom-Logik, Vervollständigung, Tastenkürzel | Unit-Tests in Rust und `npm test` | alle |
| Echte App: letztes Projekt beim Start, Notiz tippen + Strg+S, Strg+W + Strg+Z, Bereiche Strg+1…4, Suche Shift+Shift, F5 + Vorschau, Strg+J, Knopf „Im PDF zeigen“ und Strg+Klick (SyncTeX) | `e2e/run.mjs` (WebDriver) | Linux |

## Manuelle Prüfung

Für jeden Punkt: Ergebnis unter Windows (W) und macOS (M) eintragen.

### Start und Dateien
- [ ] W [ ] M App startet, Startbildschirm mit „Neues Projekt“, „Öffnen“, „Importieren“ und den zuletzt geöffneten Projekten.
- [ ] W [ ] M Neues Projekt anlegen: Name eingeben, Ordner wählen; ein Projektordner mit `projekt.texlinr` und `img/` entsteht.
- [ ] W [ ] M Alte Java-Datei (`.xml` und `.json`) importieren: Gliederung, Spalten, Notizen, Quellen und Formalitäten sind vollständig; verwendete Bilder werden in den Projektordner kopiert. Ein Import in einen vorhandenen, nicht leeren Ordner wird abgelehnt.
- [ ] W [ ] M LaTeX-Datei (`.tex`) importieren: Abschnitte werden Einträge, Titel/Autor/Datum stehen in den Formalitäten, die Präambel fehlt, Bilder sind in der Bibliothek. Auch ein Dokument mit kaputten Formeln wird ohne Fehler und ohne Textverlust gelesen.
- [ ] W [ ] M Speichern (Strg/Cmd+S), Speichern unter (Strg/Cmd+Umschalt+S), Export als XML/JSON.
- [ ] W [ ] M Ungespeicherte Änderung: Titel zeigt den Stern; Schließen fragt nach dem Speichern.
- [ ] W [ ] M Beim nächsten Start öffnet sich das zuletzt verwendete Projekt.

### Gliederung und Spalten
- [ ] W [ ] M Eintrag (Strg+W), Untereintrag (Strg+Umschalt+Enter, außerhalb des Baums), Root-Eintrag (Strg+Umschalt+R); bei mehr als 3 Ebenen erscheint die Meldung.
- [ ] W [ ] M Umbenennen per Doppelklick und Strg/Cmd+Enter, Löschen mit Entf und Rücktaste (auch Mehrfachauswahl).
- [ ] W [ ] M Promote/Demote mit Strg+← / Strg+→, Ziehen und Ablegen (davor, danach, hinein).
- [ ] W [ ] M Ausschneiden, Kopieren, Einfügen (mit Spaltenwerten, auch zwischen zwei Projekten).
- [ ] W [ ] M Auf-/Zuklappen mit Enter, alle mit Strg+Umschalt+Enter im Baum (Windows) bzw. über das Menü.
- [ ] W [ ] M Rückgängig/Wiederholen für alle obigen Befehle; im Textfeld wirken sie auf den Text.
- [ ] W [ ] M Spalten: Checkbox und Text hinzufügen (Strg/Cmd+Umschalt+N), umbenennen, entfernen; Werte bleiben nach Speichern und Öffnen erhalten.
- [ ] W [ ] M Hover-Hervorhebung und Notiz-Symbol (abschaltbar in den Einstellungen).

### Notizen und Suche
- [ ] W [ ] M Tippen speichert sofort in den Projektstand (nach Wechsel des Eintrags noch vorhanden).
- [ ] W [ ] M Vervollständigung bei `\cite:`, `\fig:` und den Kürzeln, auch mit Strg+Leertaste; Tab übernimmt.
- [ ] W [ ] M Shift+Shift öffnet die Suche; Enter/Shift+Enter und Pfeiltasten springen, Zähler und Markierungen stimmen, Esc schließt.

### Bilder
- [ ] W [ ] M Raster mit Vorschaubildern (auch PDF-Bilder), Import per Dialog und per Ziehen aus dem Explorer/Finder; GIF und BMP werden zu PNG.
- [ ] W [ ] M Platzierung, Breite, Beschriftung, Label (Prüfung, Vorschlag, „Neu“), Code-Vorschau und Kopieren.
- [ ] W [ ] M Umbenennen (F2), Entfernen (Entf, landet im Papierkorb), Ordner öffnen, Aktualisieren; neue Dateien im Ordner erscheinen beim Zurückkehren in die App.

### Formalitäten und Quellen
- [ ] W [ ] M Alle Felder der Formalitäten, Aktiv/Inaktiv je nach Vorlage, Logo mit Hinweis, Seitenbreite und Einheit, Umbrüche, Seitenzahlen, Standardwerte.
- [ ] W [ ] M Quellen: alle 9 Arten, Pflichtfelder und ⚠-Markierung, Schlüsselvorschlag und „Neu erzeugen“, Eindeutigkeit, Abrufdatum, Duplizieren, Löschen, .bib-Vorschau mit Kopieren und Speichern.

### LaTeX, PDF und Vorschau
- [ ] W [ ] M Export als LaTeX (Strg/Cmd+L): `.tex`, `references.bib` und `img/` im Zielordner; vorhandene Dateien werden erst nach Rückfrage ersetzt. Ergebnis mit der Java-Version für dasselbe Projekt vergleichen (Dateivergleich, z. B. `fc /b` bzw. `cmp`).
- [ ] W [ ] M Build mit F5 und Strg/Cmd+B, sowohl bei Fokus in der Gliederung als auch im Notizfeld.
- [ ] W [ ] M Fehlerhafter Build (z. B. `\undefiniert` in einer Notiz): Dialog mit den ersten Fehlerzeilen und Log; die letzte gute Vorschau bleibt stehen.
- [ ] W [ ] M Export als PDF (Strg/Cmd+E) mit Überschreib-Rückfrage.
- [ ] W [ ] M Vorschau: Zoom-Stufen, Strg/Cmd+Mausrad zum Mauszeiger, Seitenbreite, 100 %, Verschieben mit der Maus, Doppelklick, Scrollposition bleibt nach erneutem Build.
- [ ] W [ ] M SyncTeX: Strg/Cmd+Klick in die Vorschau wählt den Eintrag an dieser Stelle (Gliederung klappt auf) und setzt den Cursor in die passende Zeile der Notiz, auch bei Text auf Seite 2 ff., in Unterabschnitten und unter Abbildungen. Strg/Cmd+J (Knopf in der Werkzeugleiste, Menü „Ansicht → Im PDF zeigen“, Kontextmenü des Eintrags) springt umgekehrt zur Überschrift bzw. aus dem Notizfeld zur Zeile des Cursors und hebt sie kurz hervor. Klick auf Titelseite oder Literaturverzeichnis meldet „kein Eintrag“ in der Statusleiste.
- [ ] W **MiKTeX:** Ein Projekt, das ein noch nicht installiertes Paket braucht (z. B. eine frische MiKTeX-Installation mit „Pakete nachinstallieren: Ja“), baut ohne Dialog durch; fehlende Pakete werden still nachinstalliert.
- [ ] W MiKTeX ohne Perl: Der Build läuft über pdflatex (Hinweis „latexmk nicht gefunden“ im Log), kein Konsolenfenster blitzt auf.
- [ ] M Aus dem Finder gestartet (nicht aus dem Terminal) findet die App MacTeX unter `/Library/TeX/texbin`.
- [ ] W [ ] M Einstellungen → LaTeX zeigt die gefundene Distribution; ein eigener TeX-Ordner lässt sich wählen.

### Einstellungen, Hilfe, Tastenkürzel
- [ ] W [ ] M Dunkelmodus, Vollbild beim Start, Auswahl nach dem Löschen, Notiz-Symbol, drei Akzentfarben mit Zurücksetzen; alles bleibt nach Neustart erhalten.
- [ ] W [ ] M Hilfe → Benutzerhandbuch öffnet die Seite im Browser.
- [ ] W [ ] M Alle Kürzel laut `docs/migration-analysis/PROJECT_ANALYSIS.md` 4.12 (unter macOS mit Cmd, Strg+W und Strg+Umschalt+R wie in Java mit Ctrl).

## Bekannte Abweichungen von der Java-Version (gewollt)

Siehe `docs/architecture/DECISIONS.md`: Projektordner statt globalem Bilderordner (ADR-001),
behobene Fehler der Java-Version (ADR-003), Dokumenttitel der Standard-Vorlage (ADR-005) und die
Festlegungen aus Phase D (ADR-006).
