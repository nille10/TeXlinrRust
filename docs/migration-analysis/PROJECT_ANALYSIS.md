# PROJECT_ANALYSIS – TeXlinr (Java Swing) vor der Migration nach Rust + Tauri 2

> Phase A, Analyse. Grundlage: Quellstand aus `C:\Users\nilsd\Downloads\TeXlinr-main` (pom.xml Version 1.0.0, Beta).
> Es wurden **keine Originaldateien verändert**. Alle Aussagen stammen aus dem Quellcode; Stellen, an denen Handbuch und Code voneinander abweichen, sind markiert.

---

## 1. Was TeXlinr ist

TeXlinr ist ein **Outliner für wissenschaftliche Arbeiten**. Man gliedert die Arbeit als Baum mit höchstens drei Ebenen, schreibt den Inhalt jedes Eintrags direkt als LaTeX, verwaltet Bilder, Formalitäten (Titelseite, Seitenformat) und Literaturquellen in eigenen Bereichen und lässt mit F5 über die lokal installierte TeX-Distribution ein PDF bauen, das rechts dauerhaft als Vorschau angezeigt wird.

Wichtig für die Migration ist, was TeXlinr **nicht** ist, damit keine Funktionen erfunden werden:

- Es gibt **keine Projektverwaltung mit mehreren Projekten** und kein Dashboard. Ein „Projekt“ ist eine einzelne XML- oder JSON-Datei. Es ist immer genau ein Dokument geöffnet.
- Es gibt **keine Kapitel (`\chapter`)**. Die Dokumentklasse ist immer `article`; Ebene 1–3 werden `\section`, `\subsection`, `\subsubsection`.
- Es gibt **keine austauschbaren Template-Dateien**. Es existieren genau zwei fest im Code verdrahtete Vorlagen: „Standard“ und „Experte/Benutzerdefiniert (Studienarbeit)“.
- Es gibt **keinen Rich-Text-Editor**. Der Inhalt eines Eintrags ist reiner LaTeX-Text in einem `JTextArea`.
- Es gibt **keine Abbildungs-, Tabellenverzeichnisse oder Fußnoten-Logik** im Generator. Das kann der Nutzer nur selbst als LaTeX in den Notizen schreiben.
- Es gibt **keinen .bib-Import** (im Beispielprojekt nur als „Ausblick“ erwähnt).

Diese Punkte betreffen direkt die im Masterprompt vorgeschlagenen Module (Dashboard, TemplateManager, `document_structure` mit Kapiteln). Sie werden in `MIGRATION_PLAN.md` an die tatsächliche Funktionalität angepasst.

## 2. Projektstruktur

```
TeXlinr-main/
├── pom.xml                      Maven, Java 21, FlatLaf 3.7.1, PDFBox 3.0.0, Shade-Plugin
├── TeXlinr-1.0.0.jar            fertiges Fat-JAR (6,7 MB, Build-Artefakt)
├── README.md, Handbuch.md       Benutzerdoku (Deutsch)
├── Ideen.md                     ursprüngliche Ideensammlung aus JOutlinr
├── Beispielprojekt.xml          Referenzprojekt, nutzt alle Funktionen (EXPERT-Vorlage, 15 Quellen, 3 Abbildungs-Kürzel)
├── Aufbau Documentation.xml     zweites, einfaches Projekt (nur Gliederung, keine Formalitäten)
├── LICENSE (MIT), THIRD-PARTY-NOTICES.txt, .gitignore
└── src/main/
    ├── java/                    96 Dateien, 16.815 Zeilen
    │   ├── Main.java
    │   ├── action/              Swing-Actions + Undo/Redo-Commands (37 Dateien)
    │   ├── controller/          Controller, Clipboard, Drag&Drop, Spalten (8 Dateien)
    │   ├── model/               Datenmodell, Parser, LaTeX-Generator, Bilder, Quellen (22 Dateien)
    │   ├── service/             LatexCompiler (1 Datei)
    │   └── view/                Swing-Oberfläche (27 Dateien)
    └── resources/
        ├── icons/               16 PNG-Icons (Toolbar, Baum)
        └── images/              texlinr_logo.png, joutliner_logo.png, screenshot_overview.png
```

Es gibt **keine Tests** (`src/test` fehlt) und **keine CI-Konfiguration**. 38 der 96 Dateien sind im Kopf als „KI generiert“ markiert.

## 3. Architektur der Java-Anwendung

Die Anwendung folgt nominell MVC, tatsächlich liegt aber ein großer Teil des Zustands **in den Swing-Komponenten**:

| Zustand | Wo er tatsächlich liegt |
|---|---|
| Gliederung (Baum, Titel, Inhalte) | `OutlineNode extends DefaultMutableTreeNode` im `DefaultTreeModel` von `OutlinePanel` |
| Titel der Gliederung („Header“) | Textfeld in `ColumnHeader` (Tree-Header in `HeaderPanel`) |
| Zusatzspalten und ihre Werte | `ColumnModel`/`Column` (Map `OutlineNode → Wert`) im `ColumnController` |
| Formalitäten | Felder im `FormalitiesPanel`, per `getSettings()` als `LatexSettings`-Record gelesen |
| Quellen | Liste im `SourcePanel`, per `getEntries()` gelesen |
| Bilder | `ImageLibrary` (Ordner `img/` **neben der JAR-Datei**) + `img/figures.properties` |
| Dirty-Flag, Auswahl | `OutlineController` |
| Speicherort | `FileController.saveLocation` |
| App-Einstellungen | `java.util.prefs.Preferences` (Registry bzw. plist) |

Ablauf beim Start (`Main` → `MainWindow`):
1. `AppTheme.apply()` setzt FlatLaf und Akzentfarben.
2. `MainWindow` baut alle Panels, Controller, Actions, Tastenkürzel.
3. Ein temporäres Build-Verzeichnis `texlinr-build*` wird angelegt (beim Beenden rekursiv gelöscht).
4. `FileController.tryImportLastEditedFile()` lädt die zuletzt verwendete Datei.
5. Dark Mode und Vollbild werden aus den Preferences angewendet.

Datenfluss beim Bauen (F5):
`BuildAction` → `FileController.exportLatexTo(buildDir/main.tex)` → `LATEXParser.exportTo()` (kopiert Bilder nach `buildDir/img/`, schreibt `references.bib`, schreibt `main.tex`) → `SwingWorker` → `LatexCompiler.compile()` → `PDFPreviewPanel.showPdf()`.

Ausführliche Klassenabhängigkeiten stehen in `JAVA_DEPENDENCIES.md`.

## 4. Vollständige Funktionsübersicht

### 4.1 Hauptfenster und Navigation
- Fenster 1400 × 720, Mindestgröße 600 × 400, Titel `TeXlinr` bzw. `* TeXlinr` bei ungespeicherten Änderungen, App-Icon `texlinr_logo.png`.
- Toolbar (nicht abtrennbar, Icons 30 × 30): Root Eintrag, Eintrag, Untereintrag, Löschen, Promote, Demote, Aufklappen, Zuklappen, Neue Spalte, rechts „Build“.
- Linke Navigationsleiste (96 px) mit vier Bereichen: **Tree** (Strg/Cmd+1), **Bilder** (+2), **Formalitäten** (+3), **Quellen** (+4). Wechsel per `CardLayout`.
- Horizontaler Split: Arbeitsbereich links (min. 420 px), PDF-Vorschau rechts, Trenner verschiebbar.
- Im Bereich Tree: vertikaler Split Gliederung oben (≈60 %) / Notiz-Textfeld unten.
- Statusleiste unten („Bereit“, „Last Saved: dd.MM.yyyy HH:mm:ss“, „n Einträge gelöscht“, Fehlermeldungen zur Ebenentiefe usw.).

### 4.2 Gliederung (Outline)
- Baum mit unsichtbarer Wurzel; **maximal 3 Ebenen** (`OutlineController.MAX_LEVEL = 3`).
- Neuer Root-Eintrag (am Ende der obersten Ebene), neuer Eintrag (Geschwister nach der Auswahl), neuer Untereintrag (letztes Kind; gesperrt auf Ebene 3). Neue Einträge heißen „Neuer Eintrag“ bzw. „Neuer Unterknoten“ und gehen sofort in den Umbenennen-Modus.
- Umbenennen per Doppelklick oder Strg/Cmd+Enter (Inline-Editor im Baum). Laufende Bearbeitung wird beim Öffnen von Menüs übernommen.
- Löschen (Entf, Rücktaste, Toolbar, Menü) – auch Mehrfachauswahl; danach wird optional der vorherige Eintrag ausgewählt (Einstellung).
- Promote (ausrücken, Strg+←) und Demote (einrücken unter den vorherigen Geschwisterknoten, Strg+→) mit Prüfung der Maximaltiefe des Teilbaums.
- Drag & Drop (auch mehrere Knoten, Strg-Klick-Mehrfachauswahl), mit Tiefenprüfung, über `MoveEntryCommand` rückgängig machbar.
- Ausschneiden/Kopieren/Einfügen ganzer Teilbäume über die **System-Zwischenablage als XML** (`<clip>`), inklusive Spaltenwerte. Einfügen als Kind der Auswahl, sonst auf oberster Ebene; bei zu großer Tiefe Meldung in der Statusleiste. Fehlende Spalten werden beim Einfügen angelegt.
- Auf-/Zuklappen: einzelner Eintrag (Enter = Umschalten), alles (Strg+Umschalt+Enter = alles zu, falls etwas offen, sonst alles auf), Toolbar-Buttons Aufklappen/Zuklappen.
- Undo/Redo (Strg+Z / Strg+Y) für: neuer Eintrag (alle drei Arten), Löschen, Promote, Demote, Verschieben, Einfügen, Ausschneiden. **Nicht** für Textänderungen, Umbenennen, Spalten, Formalitäten, Quellen, Bilder.
- Hover-Hervorhebung einer Zeile über Baum und Spalten hinweg.
- Optionales Notiz-Symbol rechts neben Einträgen, die Text enthalten (Einstellung).

### 4.3 Zusatzspalten
- Spaltentypen: **Checkbox** (Standard `false`) und **Textfeld** (Standard `""`).
- Spalte hinzufügen (Dialog mit Titel und Typ; leerer Titel → „Spalte“), Titel max. 20 Zeichen.
- Spaltenkopf: Umbenennen (Doppelklick/Kontextmenü), Entfernen (×-Schaltfläche/Kontextmenü).
- Zellen synchronisieren sich mit den sichtbaren Baumzeilen (Auf-/Zuklappen, Einfügen, Löschen, Verschieben). Beim Löschen eines Knotens werden seine Werte entfernt, beim Verschieben nicht.
- Spalten und Werte werden mit dem Projekt gespeichert. Sie haben **keinen Einfluss auf den LaTeX-Export**.

### 4.4 Notizen (Textbereich)
- `JTextArea` mit Zeilenumbruch, zeigt den Titel des gewählten Eintrags, ist ohne Auswahl deaktiviert.
- Jede Änderung wird sofort in den Knoten geschrieben und markiert das Projekt als geändert.
- **Vervollständigung** (`TextCompletion`): nach `\cite:` Zitierschlüssel (auch nach Komma), nach `\präfix:` Bild-Labels, nach `\` + Buchstaben die Kürzel selbst (`cite:`, `fig:` …). Pfeile wählen, Tab/Enter übernehmen, Esc schließt, Strg+Leertaste öffnet erneut. Die Liste wird bei jedem Öffnen frisch aus Bildern und Quellen gelesen.
- **Suche** (`SearchOverlay`, Shift+Shift): schwebendes Feld am Cursor, sucht case-insensitiv in allen Notizen (nicht in Titeln), erst bei Enter. Enter/↓/▼ nächster, Shift+Enter/↑/▲ vorheriger Treffer, zyklisch, Anzeige „n / m“ (max. 20.000 Treffer, dann „+“). Treffer wählt den Knoten, markiert ihn im Textfeld, weitere Treffer im selben Knoten schwächer. Esc schließt. Wechselt bei Bedarf in den Bereich Tree.

### 4.5 Bilder
- Bilderordner `img/` **neben der JAR-Datei** (Fallback: Arbeitsverzeichnis) – global, nicht pro Projekt.
- Rasteransicht mit Vorschaubildern (auch erste Seite von PDFs, über PDFBox), Hintergrund-Thumbnail-Cache.
- Hinzufügen per Dialog oder Drag & Drop. Erlaubt: PNG, JPG/JPEG, PDF (kopiert); GIF und BMP werden zu PNG konvertiert. Dateinamen werden bereinigt (Umlaute → ae/oe/ue, Sonderzeichen → `_`), Kollisionen erhalten `_2`, `_3` …
- Pro Bild: Platzierung (`htbp`, `h!`, `t`, `b`, `p`, `H`), Breite 5–100 % der Textbreite in 5er-Schritten, Beschriftung, Label (Validierung `[A-Za-z0-9][A-Za-z0-9:_.\-]*`, eindeutig). Label-Vorschlag `fig:<dateiname>`.
- Live-Anzeige des fertigen `figure`-Codes, „LaTeX-Code kopieren“.
- Umbenennen (F2), Entfernen (Entf, in den Papierkorb, sonst endgültig, mit Rückfrage), „Ordner öffnen“, „Aktualisieren“. Automatisches Neueinlesen bei Fensteraktivierung.
- Angaben in `img/figures.properties` (Java-Properties, UTF-8), Speichern 500 ms verzögert, `flush()` beim Beenden.
- Dateiinfo: Typ, Pixelmaße, Größe in KB/MB.

### 4.6 Formalitäten
- Vorlage: **Standard – einfacher Artikel** oder **Benutzerdefiniert – Studienarbeit mit Titelseite** (`EXPERT`).
- Autoren (eine Zeile je Autor, gelten in beiden Vorlagen).
- Titelseite (an/aus, nur bei EXPERT), Titel, Art der Arbeit, Fachbereich, Abteilung, Logo (Label eines Bildes, auswählbar oder frei eintippbar, Hinweis „Datei: …“ oder „Kein Bild mit diesem Label gefunden“), Ort, Betreuer (eine Zeile je Betreuer). Diese Felder sind nur bei EXPERT + Titelseite aktiv.
- Seite: Seitenbreite 50–500 in mm/cm/inch (Höhe wird im Verhältnis 1:√2 berechnet), Seitenumbrüche (Automatisch / Vor jedem Haupteintrag / Manuell), Seitenzahlen an/aus.
- Standardwerte: Fachbereich „Technik“, Abteilung „Elektrotechnik und Informatik“, Art „Bericht“, Ort „Deine Stadt“, 210 mm, Titelseite an, Seitenzahlen an.
- Jede Änderung markiert das Projekt als geändert. Wird mit dem Projekt gespeichert.

### 4.7 Quellen (Literaturverwaltung)
- 9 Quellenarten mit eigenen Feldern und Pflichtfeldern: Buch, Buchkapitel, Zeitschriftenartikel, Konferenzbeitrag, Internetseite, Software/Dokumentation, Abschlussarbeit, Bericht/Whitepaper, Sonstiges (Details in `LATEX_ANALYSIS.md`).
- Liste links (mit ⚠ bei fehlenden Pflichtfeldern), Maske rechts, Buttons „+ Neue Quelle“, „Duplizieren“, „Löschen“ (mit Rückfrage).
- Zitierschlüssel: automatischer Vorschlag (Autor-Nachname + Jahr bzw. Titel in CamelCase), wird mitgeführt, solange der Nutzer ihn nicht ändert; „Neu erzeugen“; Prüfung Format, Eindeutigkeit (ohne Groß-/Kleinschreibung).
- Option „Autor ist eine Organisation“ (doppelte Klammern in BibTeX).
- „Abgerufen am“ wird mit dem heutigen Datum (dd.MM.yyyy) vorbelegt.
- Hinweis „Im Text zitieren mit \cite:key“, Problemanzeige (Pflichtfelder, Schlüssel).
- Live-Vorschau der `.bib`-Datei, „Kopieren“, „Als .bib speichern …“ (Vorschlag `literatur.bib`).

### 4.8 Dateien und Speichern
- Neu (Strg+N): fragt ggf. nach dem Speichern, setzt alles zurück (Spalten, Formalitäten, Quellen, Wurzel „Outliner“).
- Öffnen (Menübeschriftung „Öffnen“; siehe Kürzel-Konflikt in 4.11): XML oder JSON.
- Speichern (Strg+S), Speichern unter… (Dateityp über den Filter: XML oder JSON).
- Beim Schließen: Rückfrage „Änderungen speichern?“ (Ja/Nein/Schließen-Kreuz = Abbruch), letzter Pfad wird in den Preferences gespeichert, Bilderangaben geschrieben, Build-Verzeichnis gelöscht.
- Beim Start wird die zuletzt verwendete Datei automatisch geladen.
- Formate im Detail: `LATEX_ANALYSIS.md` (Kap. 9) und `FEATURE_MAPPING.md`.

### 4.9 Export und PDF
- **Export als LaTeX** (Strg+L): Dateidialog `.tex`, schreibt `.tex`, kopiert `img/` und `references.bib` in den Zielordner.
- **Build** (F5, Strg/Cmd+B, Toolbar): Export nach `<temp>/texlinr-build*/main.tex`, Kompilierung im Hintergrund, Vorschau aktualisieren. Während des Builds ist die Aktion deaktiviert und die Vorschau zeigt einen Fortschrittsbalken.
- **Export als PDF** (Strg+E): Dateidialog, Überschreiben-Rückfrage, baut und kopiert `main.pdf` an das Ziel; Dateiname wird aus Projektdatei bzw. Header-Titel vorgeschlagen.
- Fehlerdialog bei Build-Fehlern: bis zu 5 Fehlerzeilen + die letzten 400 Zeilen des Logs. Die letzte gute Vorschau bleibt erhalten.

### 4.10 PDF-Vorschau
- Alle Seiten untereinander, Rendering mit PDFBox im Hintergrund, nur sichtbare Seiten, DPI passend zum Zoom (max. 220 dpi, in 12-dpi-Stufen), Bild-Cache bis 48 Mio. Pixel, kein Flackern beim Neubau, Scrollposition bleibt erhalten.
- Leeres A4-Blatt, solange kein PDF da ist.
- Zoom 25–400 %, Stufen 25/33/50/67/75/90/100/125/150/175/200/300/400 %, Strg+Mausrad zum Mauszeiger hin, Strg +/−, Strg+0 Breite einpassen, Strg+1 100 %, Doppelklick Breite einpassen, Ziehen verschiebt, Shift+Mausrad horizontal. Folgt automatisch der Panelbreite, solange nicht manuell gezoomt wurde.
- Schwebende Zoom-Leiste unten rechts (−, Prozentwert, +, ↔).

### 4.11 Einstellungen, Theme, Hilfe
- Einstellungen (Strg/Cmd+Komma), modal, Tab „Allgemein“: Dark Mode, Vollbild (maximiert), „Letzten Eintrag nach Löschvorgang auswählen“, „Icon anzeigen, wenn Eintrag Text enthält“. Tab „Farben“: Akzentfarbe, Akzent dunkel, Akzent hell (Farbwähler, Hex-Anzeige, „Auf Standard zurücksetzen“). Sofortige Anwendung.
- Gespeichert in `Preferences`: `darkMode`, `fullscreen`, `selectAfterDelete`, `showIcon`, letzter Pfad (Schlüssel ist versehentlich der leere String `""`).
- **Abweichung Handbuch/Code:** Laut Handbuch bleiben die Akzentfarben über Programmstarts erhalten, im Code (`AppTheme`) werden sie **nicht** persistiert.
- Hilfe → „Benutzerhandbuch“ öffnet `https://github.com/nille10/TeXlinr/blob/main/Handbuch.md` im Browser (Fallback: Meldung mit Link).
- Linux-Sonderfall in `Main`: Font-Antialiasing und Metal-LAF als Default-Property.

### 4.12 Tastenkürzel (vollständig, laut Code)

| Kürzel | Funktion | Ort |
|---|---|---|
| Strg/Cmd+N | Neu | Menü |
| Strg+O **und** Strg/Cmd+Q | Öffnen (das zweite `putValue` überschreibt Strg+O mit Strg/Cmd+Q) | Menü |
| Strg/Cmd+S | Speichern | Menü |
| Strg/Cmd+L | Export als LaTeX | Menü |
| Strg/Cmd+E | Export als PDF | Menü |
| Strg/Cmd+Q | Beenden | Menü |
| Strg/Cmd+Z / Y | Rückgängig / Wiederholen | Menü |
| Strg/Cmd+X / C / V | Ausschneiden / Kopieren / Einfügen | Menü + Baum |
| Strg/Cmd+Umschalt+N | Spalte hinzufügen | Menü |
| Strg+W | Neuer Eintrag | Menü (immer Strg, auch auf macOS) |
| Strg+Umschalt+Enter | Neuer Untereintrag (Menü) **und** Alles auf/zuklappen (Baum) | Konflikt |
| Strg+Umschalt+R | Neuer Root-Eintrag | Action |
| Entf / Rücktaste | Eintrag löschen | Menü / Baum |
| Strg+← / Strg+→ | Promote / Demote | Menü + Baum |
| Enter | Eintrag auf-/zuklappen | Baum |
| Strg/Cmd+Enter | Eintrag umbenennen | Baum |
| F5, Strg/Cmd+B | Build | Fenster |
| Strg/Cmd+1…4 | Bereich wechseln | Fenster |
| Strg/Cmd+Komma | Einstellungen | Menü |
| Shift+Shift | Suche | global |
| Strg+Leertaste | Vervollständigung | Textfeld |
| Strg +/−/0/1 | Zoom (Strg+1 kollidiert mit Bereich „Tree“, gilt nur bei Fokus auf der Vorschau) | Vorschau |
| Entf / F2 | Bild entfernen / umbenennen | Bilderliste |

## 5. Auffälligkeiten im bestehenden Code (Ist-Zustand, nicht verändert)

Diese Punkte sind für die Migration relevant, weil „identisches Verhalten“ hier eine bewusste Entscheidung erfordert:

1. **Bilderordner ist global** (neben der JAR). Zwei Projekte teilen sich `img/` und `figures.properties`. In einer installierten Tauri-App gibt es kein sinnvolles „neben der JAR“. → Entscheidung nötig (siehe Risiken).
2. **Titel der Standard-Vorlage** ist der Titel des unsichtbaren Wurzelknotens. Dieser lässt sich in der UI nicht ändern (nur über die Datei; bei „Neu“ ist er „Outliner“). Der sichtbare, editierbare Gliederungstitel ist der Header-Titel, der aber nicht in `\title{}` landet.
3. **Abschnittstitel werden nicht escaped** (`\section{` + Titel roh), Titelseitenangaben und Autoren dagegen schon. Ein `&` oder `%` in einem Eintragstitel bricht den Build. Für identische Ausgabe muss das so bleiben; das gehört dokumentiert.
4. **Kürzel-Konflikte:** Öffnen und Beenden auf Strg/Cmd+Q; Strg+Umschalt+Enter doppelt belegt; Strg+1 doppelt belegt.
5. **Undo-Stack wird bei Neu/Öffnen nicht geleert** – ein Undo nach dem Öffnen kann Befehle auf den alten Knoten ausführen.
6. Speichern unter und LaTeX-Export **überschreiben ohne Rückfrage**; der Export überschreibt im Zielordner zusätzlich `references.bib` und Dateien in `img/`. Nur der PDF-Export fragt.
7. `LatexExportDialog` und `view.columns.ColumnType` sind **toter Code** (nicht referenziert).
8. Akzentfarben werden entgegen Handbuch nicht gespeichert.
9. Das Handbuch nennt im Hilfe-Fallback eine andere URL (`TeXlinr.md`) als der Hauptlink (`Handbuch.md`).
10. Der Header-Titel-Rename markiert das Projekt nicht als geändert (kein Listener).
11. `\BackgroundWave` in der Experten-Präambel verweist auf `logo/hsel-welle-grey`, wird aber nie aufgerufen (harmlos, gehört zur Ausgabe).
12. JSON-Import legt Spalten aus `headerColumns`, die in keinem Knoten vorkommen, als **Checkbox** an (Typ geht verloren).

## 6. Kennzahlen

| Paket | Dateien | Zeilen |
|---|---|---|
| `action` | 37 | 1.930 |
| `controller` | 8 | 2.475 |
| `model` | 22 | 4.294 |
| `service` | 1 | 290 |
| `view` | 27 | 7.766 |
| `Main` | 1 | 60 |
| **Summe** | **96** | **16.815** |

Grobe Verteilung nach Zielschicht: ca. 35 % Geschäftslogik (direkt nach Rust portierbar), ca. 55 % Swing-UI (wird in React neu gebaut), ca. 10 % Glue (Actions/Wiring, entfällt bzw. wird zu Tauri-Commands und Shortcuts).
