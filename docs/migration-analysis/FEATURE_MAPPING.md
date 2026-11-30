# FEATURE_MAPPING – Jede Java-Funktion und ihr Ziel in Rust / React

> Legende Ziel: **R** = Rust-Backend (`src-tauri/src/<modul>`), **F** = React-Frontend (`src/<bereich>`), **T** = Tauri-Plugin/Konfiguration, **–** = entfällt (Swing-spezifisch).
> Legende Status: **1:1** direkt portierbar · **ALT** alternative Implementierung nötig · **ENT** Entscheidung durch dich nötig.

---

## 1. Angepasste Modulstruktur

Die im Masterprompt vorgeschlagene Struktur passt nur teilweise zur echten Anwendung. Vorschlag, an den Code angepasst (Details in Phase B):

**Backend (Rust)**

| Modul | Verantwortung | Masterprompt-Modul |
|---|---|---|
| `project` | Projektzustand (Gliederung, Spalten, Formalitäten, Quellen), Neu/Öffnen/Speichern, Dirty-Flag, zuletzt geöffnete Datei | project |
| `outline` | Baum, Ebenenregeln (max. 3), Einfügen/Löschen/Promote/Demote/Verschieben, Undo/Redo-Commands | document + document_structure |
| `columns` | Zusatzspalten (Checkbox/Text) und ihre Werte | (neu) |
| `formalities` | `LatexSettings`/`LatexMetadata`, Standardwerte, Normalisierung | templates (teilweise) |
| `sources` | Quellen, Typen, Pflichtfelder, Schlüsselvorschlag | (neu) |
| `images` | Bilderordner, Import/Konvertierung, Metadaten (`figures.properties`), Labels | (neu) |
| `latex` | Dokumentgenerator, beide Vorlagen, `\cite:`/`\fig:`-Expansion, BibTeX-Writer, Escaping | latex + templates |
| `pdf` | TeX-Erkennung, latexmk/pdflatex/bibtex-Läufe, Timeout, Log-Auswertung | pdf |
| `export` | Orchestrierung „Export als LaTeX“, „Build“, „Export als PDF“ | export |
| `formats` | XML-, JSON- und Clipboard-Format (lesen/schreiben, kompatibel zu Java) | (neu, aus project) |
| `search` | Volltextsuche in Notizen | (neu) |
| `settings` | App-Einstellungen (Dark Mode, Vollbild, Verhalten, Akzentfarben) | settings |
| `filesystem` | sichere Pfade, atomares Schreiben, Überschreib-Schutz, Temp-Build-Verzeichnis | filesystem |
| `validation` | Label-/Schlüssel-/Pflichtfeldprüfung, Ebenen-Tiefe | validation |

**Frontend (React)**

| Bereich | Inhalt | Masterprompt-Modul |
|---|---|---|
| `app/AppShell` | Fenster-Layout, Sidebar (4 Bereiche), Toolbar, Statusleiste, Split zur Vorschau, Menü-Integration, globale Shortcuts | – |
| `outline/` | Gliederungsbaum, Spalten, Inline-Umbenennen, Drag & Drop, Kontext | ProjectEditor |
| `editor/` | Notizeditor mit LaTeX-Vervollständigung | DocumentEditor |
| `search/` | Shift+Shift-Suchoverlay | – |
| `images/` | Bilderverwaltung | – |
| `formalities/` | Formalitäten-Formular (inkl. Vorlagenwahl) | TemplateManager (nur die 2 festen Vorlagen) |
| `sources/` | Quellenverwaltung + .bib-Vorschau | – |
| `preview/` | PDF-Vorschau | ExportManager (teilweise) |
| `settings/` | Einstellungsdialog | Settings |
| `components/` | Design-System (Button, Input, Select, Checkbox, Dialog, Toast, SplitPane, Tree, Tooltip …) | Reusable Components |

**Ohne Entsprechung im Java-Projekt (nicht bauen, solange du es nicht ausdrücklich willst):** Dashboard, ProjectOverview (Projektliste), austauschbare Template-Dateien, Kapitel-Ebene. → **ENT**

## 2. Mapping Klasse für Klasse

### 2.1 Einstieg und Theme

| Java | Funktion | Ziel | Status |
|---|---|---|---|
| `Main` | Start, Linux-AA, Theme, Fenster, Dark/Vollbild aus Prefs | R `main.rs`/`lib.rs` (Tauri-Builder), F `main.tsx` | ALT |
| `view.AppTheme` | FlatLaf hell/dunkel, Akzentfarben (Standard `#204AEA`, dunkel `#1634B8`, hell `#DCE4FD`), Hover-Farben | F `components/theme` (CSS-Variablen, Tailwind-Tokens), R `settings` | ALT |
| `view.SettingsWindow` | Einstellungsdialog (Allgemein/Farben) | F `settings/SettingsDialog` + R `settings` | 1:1 (UI neu) |
| `model.preferences.AppPreferences` | darkMode, fullscreen, selectAfterDelete, showIcon, lastFile | R `settings` (JSON im App-Config-Verzeichnis) | ALT |

### 2.2 Fenster, Navigation, Layout

| Java | Funktion | Ziel | Status |
|---|---|---|---|
| `view.MainWindow` | Aufbau, Wiring, Build-Verzeichnis, Close-Handling, Tree-Shortcuts | F `app/AppShell`, R `lib.rs` (State, Close-Event `on_window_event`), R `filesystem` (Temp-Dir) | ALT |
| `view.Menubar` | Menü Datei/Bearbeiten/Gliederung/Ansicht/Einstellungen/Hilfe | T native Menü (`tauri::menu`), Events → F | ALT |
| `view.Toolbar` | Toolbar-Buttons + Build | F `app/Toolbar` (Lucide-Icons statt PNG) | 1:1 |
| `view.NavigationSidebar` | 4 Bereiche, Strg+1…4 | F `app/Sidebar` | 1:1 |
| `view.WorkspacePanel` | CardLayout der Bereiche | F Router/State im AppShell | 1:1 |
| `view.TreeView` | Split Gliederung/Notizen | F `outline/OutlineWorkspace` | 1:1 |
| `view.CFileChooser` | Datei-Dialoge | T `tauri-plugin-dialog` | ALT |
| Statusleiste (`JLabel`) | Meldungen | F `app/StatusBar` | 1:1 |

### 2.3 Gliederung

| Java | Funktion | Ziel | Status |
|---|---|---|---|
| `model.OutlineNode` | Titel, Inhalt, Kinder | R `outline::Node` (id, title, content, children) | ALT (Swing-TreeNode → eigene Struktur mit stabilen IDs) |
| `controller.OutlineController` | Auswahl, Ebenenregeln, Insert/Delete, Dirty, Spalten-/Formalitäten-/Quellen-Zugriff, Expand/Collapse | R `outline` + `project` (Logik), F `outline/useOutline` (Auswahl, Expand-State) | ALT |
| `view.OutlinePanel` | JTree, Inline-Editor, Renderer, Synchronisation | F `outline/OutlineTree` | ALT |
| `view.HoverTreeCellRenderer` | Hover, Notiz-Symbol | F `outline/OutlineRow` | 1:1 |
| `view.BodyPanel`, `view.HeaderPanel` | Layout Baum + Spalten, Header-Titel | F `outline/OutlineHeader`, CSS-Grid | ALT |
| `controller.OutlineTransferHandler` | Drag & Drop mit Tiefenprüfung | F Drag & Drop (z. B. `@dnd-kit`), R `outline::move_nodes` | ALT |
| `action.manager.UndoManager`, `UndoableAction` | Undo/Redo-Stacks | R `outline::history` | 1:1 |
| `commands.NewEntryCommand` | Geschwister nach Auswahl | R `outline` | 1:1 |
| `commands.NewChildEntryCommand` | Kind am Ende, max. Ebene 3 | R `outline` | 1:1 |
| `commands.NewRootEntryCommand` | Eintrag am Ende der obersten Ebene | R `outline` | 1:1 |
| `commands.DeleteEntryCommand` | Mehrfachlöschen, Auswahl danach | R `outline` | 1:1 |
| `commands.PromoteEntryCommand` | Ausrücken | R `outline` | 1:1 |
| `commands.DemoteEntryCommand` | Einrücken | R `outline` | 1:1 |
| `commands.MoveEntryCommand` | Verschieben mehrerer Knoten | R `outline` | 1:1 |
| `commands.PasteCommand` | Einfügen aus Zwischenablage | R `outline` + `formats::clipboard` | 1:1 |
| `controller.EditController` | Undo/Redo/Cut/Copy/Paste, Top-Level-Auswahl | R `outline` + T `tauri-plugin-clipboard-manager` | ALT |
| `controller.ClipboardXML` | `<clip>`-XML | R `formats::clipboard` | 1:1 |
| `action.actions.*Action` (25 Klassen) | Swing-Actions, Beschriftungen, Kürzel | F Command-Registry + Shortcut-Hook, T Menü-Accelerators | ALT |
| `OutlineActions`, `FileActions`, `EditActions` | Bündelung | F Command-Registry | – |

### 2.4 Spalten

| Java | Funktion | Ziel | Status |
|---|---|---|---|
| `model.columns.Column` | Titel (max. 20), Typ, Werte je Knoten | R `columns::Column` (Werte per Knoten-ID) | ALT |
| `model.columns.ColumnModel` | Liste, Listener | R `columns` | 1:1 |
| `model.columns.ColumnType` | CHECKBOX/TEXTFIELD | R `columns::ColumnType` | 1:1 |
| `controller.columns.ColumnController` | Add/Remove/Rename, Sync, Löschbereinigung | R `columns` + F `outline/columns` | ALT |
| `view.columns.ColumnCellView`, `ColumnPanel`, `ColumnHeader`, `RowHoverManager` | Zellen, Kopf mit × und Kontextmenü, Hover | F `outline/columns/*` | ALT |
| `view.columns.ColumnType` | toter Code | – | – |

### 2.5 Notizen, Vervollständigung, Suche

| Java | Funktion | Ziel | Status |
|---|---|---|---|
| `view.TextWindow` | Notiz-Editor, Live-Speichern | F `editor/NoteEditor` (Empfehlung: CodeMirror 6 mit LaTeX-Highlighting) | ALT |
| `view.TextCompletion` | `\cite:`/`\fig:`/Kürzel-Vorschläge | F `editor/completion` (CodeMirror-Autocomplete), Daten via R-Command | ALT |
| `model.ContentSearch` | Suche, Trefferreihenfolge, max. 20.000 | R `search` (oder F, da reine Textsuche) | 1:1 |
| `view.SearchOverlay` | Shift+Shift-Overlay, Navigation, Markierung | F `search/SearchOverlay` | ALT |

### 2.6 Bilder

| Java | Funktion | Ziel | Status |
|---|---|---|---|
| `model.image.ImageLibrary` | Ordner, Import, Konvertierung GIF/BMP→PNG, Umbenennen, Löschen (Papierkorb), Labels, Properties, Kopie beim Export | R `images` (`image`-Crate, `trash`-Crate, Properties-Parser) | 1:1 / **ENT** Ordnerort |
| `model.image.ImageEntry` | Metadaten, `toLatex()` | R `images::ImageEntry` + R `latex::figure` | 1:1 |
| `model.image.ImagePlacement` | 6 Platzierungen | R `images` | 1:1 |
| `view.ImageManagementPanel` | Raster, Detailformular, Code-Vorschau, DnD, Ordner öffnen | F `images/*`, T Drag-Drop-Event, T `tauri-plugin-opener` | ALT |
| `view.image.ThumbnailCache` | Thumbnails inkl. PDF-Seite 1 | R `images::thumbnail` (Raster: `image`; PDF: pdf.js im Frontend) | ALT |

### 2.7 Formalitäten

| Java | Funktion | Ziel | Status |
|---|---|---|---|
| `model.LatexSettings` | Einstellungen + Defaults + Normalisierung | R `formalities` (serde) | 1:1 |
| `model.LatexMetadata` | Titelseiten-Angaben | R `formalities` | 1:1 |
| `model.LatexExportMode` | STANDARD/EXPERT/(CANCELLED) | R `formalities` (CANCELLED entfällt im Modell, wird nur beim Lesen toleriert) | 1:1 |
| `model.PageBreakMode` | 3 Modi | R `formalities` | 1:1 |
| `view.FormalitiesPanel` | Formular, Aktiv/Inaktiv-Logik, Logo-Auswahl | F `formalities/FormalitiesForm` | ALT |
| `view.LatexExportDialog` | toter Code | – | – |

### 2.8 Quellen

| Java | Funktion | Ziel | Status |
|---|---|---|---|
| `model.source.SourceEntry` | Schlüssel, Typ, Felder, Pflichtprüfung, Schlüsselvorschlag | R `sources` (+ `unicode-normalization`) | 1:1 |
| `model.source.SourceField` | 20 Felder, Labels, BibTeX-Namen | R `sources` | 1:1 |
| `model.source.SourceType` | 9 Arten | R `sources` | 1:1 |
| `model.source.BibtexWriter` | `.bib`-Erzeugung | R `latex::bibtex` | 1:1 (Regex ohne Lookaround umschreiben) |
| `model.source.CitationExpander` | `\cite:` | R `latex::cite` | 1:1 |
| `view.SourcePanel` | Liste, Maske, Duplizieren, Löschen, .bib-Vorschau/Kopieren/Speichern | F `sources/*`, T dialog/clipboard | ALT |

### 2.9 LaTeX, Export, PDF

| Java | Funktion | Ziel | Status |
|---|---|---|---|
| `model.LATEXParser` | Dokumentgenerator, 2 Vorlagen, Titelseite, Bibliografie, Escaping, Papierformat | R `latex::generator`, `latex::templates::{standard, expert}`, `latex::escape` | 1:1 (Golden-Master-Tests) |
| `model.FigureReferenceExpander` | `\fig:` | R `latex::figures` | 1:1 |
| `service.LatexCompiler` | latexmk/pdflatex/bibtex/biber, Timeout, Prozessbaum, PATH, Fehler | R `pdf::compiler` (tokio::process, Prozessgruppe/Job Object, `which`) | ALT |
| `action.actions.BuildAction` | Build F5/Strg+B, Busy-State, Fehlerdialog | R Command `build_preview` (async) + Events, F `preview/useBuild`, F `BuildErrorDialog` | ALT |
| `view.PDFPreviewPanel` | Rendering, Zoom, Pan, Cache | F `preview/PdfPreview` mit **pdf.js** (`pdfjs-dist`) | ALT |
| `FileController.exportAsLatex` | Export-Dialog + `exportTo` | R `export::export_tex` | 1:1 + Überschreib-Rückfrage |
| `FileController.exportAsPdf` | Dialog, Rückfrage, Build, Kopie | R `export::export_pdf` | 1:1 |

### 2.10 Dateien und Formate

| Java | Funktion | Ziel | Status |
|---|---|---|---|
| `controller.FileController` | Neu, Öffnen, Speichern, Speichern unter, Close-Check, letzter Pfad | R `project` + `filesystem`, F Dialog-Flows | ALT |
| `controller.SaveStatus`, `controller.DataType` | Enums | R `project` | 1:1 |
| `model.XMLParser` | XML lesen/schreiben | R `formats::xml` (`quick-xml`) | 1:1 (Ausgabeformat nachbilden) |
| `model.JSONParser` | JSON lesen/schreiben (handgeschrieben) | R `formats::json` (`serde_json` zum Lesen, eigener Writer für identisches Layout) | ALT |

### 2.11 Hilfe

| Java | Funktion | Ziel | Status |
|---|---|---|---|
| `Menubar.showAbout` | Handbuch-URL im Browser öffnen | T `tauri-plugin-opener` (nur diese eine URL erlaubt) | 1:1 |

## 3. Funktionen, die nicht direkt migriert werden können

| Funktion | Grund | Alternative |
|---|---|---|
| Swing-Oberfläche komplett | anderes UI-Framework | React + Tailwind, eigenes Design-System |
| PDF-Rendering mit PDFBox | Java-Bibliothek | pdf.js im WebView (keine native Abhängigkeit); alternativ `pdfium-render` (benötigt pdfium-Binary je Plattform) |
| PDF-Thumbnails im Bilderbereich | PDFBox | pdf.js rendert Seite 1 in ein Canvas |
| `java.util.prefs.Preferences` | JVM-spezifisch (Registry/plist) | JSON-Datei im App-Config-Verzeichnis; optional einmaliger Import der alten Werte (**ENT**) |
| Bilderordner „neben der JAR“ | installierte App hat keinen sinnvollen Programmordner (macOS-Bundle ist schreibgeschützt/signiert) | **ENT:** (a) `img/` neben der Projektdatei (empfohlen), (b) globaler Ordner im App-Datenverzeichnis wie bisher |
| `Desktop.moveToTrash` | AWT | `trash`-Crate |
| `Desktop.open/browse` | AWT | `tauri-plugin-opener` |
| `ImageIO` GIF/BMP→PNG | Java | `image`-Crate |
| System-Zwischenablage | AWT | `tauri-plugin-clipboard-manager` |
| `SwingWorker` | Swing-Threading | `tokio`-Task + Tauri-Events |
| Prozessbaum beenden (`descendants()`) | JDK-API | Unix: Prozessgruppe + `killpg`; Windows: Job Object (z. B. `process-wrap`/`command-group`) |
| Shift+Shift-Erkennung über `KeyboardFocusManager` | Swing | globaler `keydown`-Listener mit Zeitfenster im Frontend |
| Native Menü-Accelerators mit `getMenuShortcutKeyMaskEx` | Swing | Tauri-Menü `CmdOrCtrl+…` |
| Regex mit Lookbehind (BibTeX `pages`) | Rust-`regex` kennt kein Lookaround | manueller Scanner (bevorzugt) oder `fancy-regex` |
| `Files.writeString` mit Default-Charset | JVM-Default UTF-8 | explizit UTF-8 ohne BOM |
| Java-Properties-Format (`figures.properties`) | Java-spezifisches Escaping (`\:`, `\=`, `\uXXXX` beim Lesen) | kleiner eigener Parser/Writer oder `java-properties`-Crate; Kompatibilität mit bestehenden Dateien testen |

## 4. Bestehende Unstimmigkeiten – Vorschlag zur Behandlung

| Befund | Vorschlag | Status |
|---|---|---|
| Öffnen und Beenden beide auf Strg/Cmd+Q | Öffnen = Strg/Cmd+O, Beenden = Strg/Cmd+Q | **ENT** |
| Strg+Umschalt+Enter doppelt | Menü-Kürzel bei „Neuer Untereintrag“ behalten, Baum-Toggle auf anderes Kürzel? | **ENT** |
| Strg+W / Strg+←/→ auf macOS mit Ctrl statt Cmd | auf `CmdOrCtrl` vereinheitlichen | **ENT** |
| Undo-Stack bleibt nach Neu/Öffnen bestehen | beim Laden leeren (Fehlerbehebung) | **ENT** (empfohlen: leeren) |
| Kein Überschreib-Schutz bei Speichern unter/LaTeX-Export | Rückfrage einbauen (Masterprompt Kap. 7) | empfohlen |
| Abschnittstitel nicht escaped | für identische `.tex` unverändert lassen, im UI warnen | **ENT** |
| Wurzeltitel in der UI nicht editierbar | Verhalten beibehalten oder Header-Titel als Dokumenttitel verwenden | **ENT** |
| Akzentfarben nicht persistent | in Rust-Settings speichern (Handbuch beschreibt das so) | empfohlen |
| Header-Titel-Änderung markiert nicht „geändert“ | als geändert markieren | empfohlen |
