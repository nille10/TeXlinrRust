# JAVA_DEPENDENCIES – Externe Bibliotheken, JDK-APIs, Werkzeuge und Klassenabhängigkeiten

---

## 1. Externe Bibliotheken (Maven, `pom.xml`)

| Bibliothek | Version | Lizenz | Verwendet in | Zweck | Rust/Tauri-Ersatz |
|---|---|---|---|---|---|
| `com.formdev:flatlaf` | 3.7.1 | Apache-2.0 | `view.AppTheme` (`FlatLightLaf`, `FlatDarkLaf`), indirekt alle Views über `UIManager`-Keys | modernes Look & Feel, Hell/Dunkel | entfällt; React + Tailwind CSS + eigenes Design-System, Lucide Icons |
| `org.apache.pdfbox:pdfbox` | 3.0.0 | Apache-2.0 | `view.PDFPreviewPanel`, `view.image.ThumbnailCache` (`Loader`, `PDDocument`, `PDPage`, `PDRectangle`, `PDFRenderer`, `ImageType`) | PDF laden und als Bitmap rendern | **pdf.js** (`pdfjs-dist`, Apache-2.0) im Frontend |
| ↳ transitiv: `pdfbox-io`, `fontbox`, `commons-logging` | – | Apache-2.0 | (über PDFBox) | | entfällt |

Build-Werkzeuge:

| Werkzeug | Version | Zweck | Ersatz |
|---|---|---|---|
| Apache Maven | – | Build | Cargo + npm/pnpm + Tauri CLI |
| `maven-shade-plugin` | 3.6.0 | Fat-JAR mit `Main` als Main-Class | entfällt (Tauri-Bundler: MSI/NSIS, .app/.dmg) |
| JDK | 21 (`maven.compiler.release`) | Compiler, Laufzeit | entfällt (keine JVM mehr) |

Distribution (laut `THIRD-PARTY-NOTICES.txt`, nicht im Repo):

| Komponente | Zweck | Ersatz |
|---|---|---|
| Eclipse Temurin JRE 23 | gebündelte Java-Laufzeit für Windows | entfällt |
| Launch4j 3.50 | Windows-EXE-Wrapper | entfällt (Tauri-Bundler) |

## 2. Externe Programme zur Laufzeit (nicht gebündelt)

| Programm | Aufruf | Pflicht? | Bemerkung |
|---|---|---|---|
| `latexmk` | `latexmk -pdf -interaction=nonstopmode -halt-on-error -file-line-error -synctex=1 main.tex` | bevorzugt | steuert Läufe und BibTeX selbst |
| `pdflatex` | gleiche Flags | Fallback | Engine fest auf PDFLATEX |
| `bibtex` | `bibtex main` | wenn `.aux` `\bibdata` enthält | |
| `biber` | `biber main` | wenn `.bcf` existiert | TeXlinr erzeugt keine biblatex-Dokumente, praktisch ungenutzt |
| `xelatex`, `lualatex` | – | nein | im Enum vorhanden, nicht auswählbar |
| TeX-Distribution | MiKTeX (Win), TeX Live (Linux), MacTeX (macOS) | für PDF | muss im `PATH` liegen; macOS-Pfade werden ergänzt |
| System-Browser | Handbuch-URL | nein | |
| Dateimanager | „Ordner öffnen“ im Bilderbereich | nein | |

Benötigte LaTeX-Pakete (müssen in der Distribution vorhanden sein):
`graphicx, float, url, listings, amsmath, amssymb, geometry` (Standard) sowie zusätzlich `inputenc, fontenc, babel (ngerman), xcolor, calc, eso-pic, etoolbox, mdframed (+ TikZ/pgf, needspace, zref), sectsty, fancyhdr, caption, csquotes, hyperref` (Experte). BibTeX-Stil `plain`. Für T1 mit Computer Modern: `cm-super` oder EC-Fonts.

## 3. Genutzte JDK-APIs und ihre Entsprechung

| JDK-Bereich | Wofür | Rust/Tauri |
|---|---|---|
| `javax.swing.*`, `java.awt.*`, `java.awt.event.*` (≈190 Importe) | gesamte UI | React |
| `javax.swing.tree.DefaultMutableTreeNode/DefaultTreeModel/TreePath` | **auch im Modell** (`OutlineNode`, Parser) | eigener Baum in `outline` |
| `java.awt.datatransfer.*` | Zwischenablage, Drag & Drop | `tauri-plugin-clipboard-manager`, HTML5/dnd-kit, Tauri Drag-Drop-Event |
| `java.awt.Desktop` | Papierkorb, Ordner öffnen, Browser | `trash`, `tauri-plugin-opener` |
| `javax.imageio.*`, `java.awt.image.*` | Bild lesen/konvertieren, Thumbnails, Maße | `image`-Crate (png, jpeg, gif, bmp) |
| `javax.xml.parsers`, `javax.xml.transform`, `org.w3c.dom`, `org.xml.sax` | XML-Projekt und Zwischenablage | `quick-xml` (oder `roxmltree` zum Lesen) |
| `java.nio.file.*`, `java.io.*` | Dateien, Temp-Dir, Kopieren mit Attributen | `std::fs`, `tempfile`, `filetime` (mtime mitkopieren) |
| `java.util.prefs.Preferences` | App-Einstellungen | JSON-Datei via `serde_json` im `app_config_dir` (oder `tauri-plugin-store`) |
| `java.util.Properties` | `img/figures.properties` | eigener Parser/Writer bzw. `java-properties` |
| `java.lang.ProcessBuilder`, `ProcessHandle` | TeX-Aufrufe, Timeout, Prozessbaum | `tokio::process`, `which`, Prozessgruppe/Job Object |
| `java.util.concurrent`, `SwingWorker`, `javax.swing.Timer` | Hintergrund-Build, Rendering-Threads, verzögertes Speichern | `tokio`, Tauri-Events; Debounce im Frontend |
| `java.util.regex` | Validierung, Fehlerauswertung, Vervollständigung | `regex` (ohne Lookaround!) bzw. JS-RegExp im Frontend |
| `java.text.Normalizer` | ASCII-Faltung für Schlüssel | `unicode-normalization` |
| `java.time` | Datum „Abgerufen am“, „Last Saved“ | `chrono` oder `time` (alternativ im Frontend) |
| `java.math.BigDecimal` | Breitenfaktor | eigene Formatierung (ganzzahlig, leicht) |
| `java.net.URI` | Handbuch-URL | `url` / opener |

## 4. Vorgeschlagene Rust-/Frontend-Abhängigkeiten (minimal, Versionen in Phase B festlegen)

Rust: `tauri 2`, `serde`, `serde_json`, `thiserror`, `anyhow`, `tokio` (process, time, fs), `quick-xml`, `image`, `trash`, `tempfile`, `filetime`, `which`, `unicode-normalization`, `tracing` + `tracing-subscriber` (Logging), Tauri-Plugins `dialog`, `opener`, `clipboard-manager`; ggf. `process-wrap` für Prozessbäume. Test: `insta` oder eigene Golden-Files, `pretty_assertions`.

Frontend: `react`, `react-dom`, `typescript`, `vite`, `tailwindcss`, `lucide-react`, `@tauri-apps/api`, `pdfjs-dist`, `@codemirror/*` (Editor + Autocomplete), `@dnd-kit/core` (Drag & Drop). Optional ein State-Container (z. B. `zustand`).

## 5. Interne Abhängigkeiten zwischen den Klassen

### 5.1 Paketebene

```
Main ──► view.AppTheme, view.MainWindow, model.preferences.AppPreferences

view.MainWindow  ──► (erzeugt und verdrahtet ALLES)
   ├─► view.OutlinePanel, TextWindow, PDFPreviewPanel, Toolbar, Menubar, NavigationSidebar,
   │   WorkspacePanel, TreeView, ImageManagementPanel, FormalitiesPanel, SourcePanel, SearchOverlay
   ├─► controller.OutlineController, FileController, EditController
   ├─► action.manager.UndoManager, action.actions.{File,Edit,Outline}Actions, BuildAction
   ├─► model.image.ImageLibrary, model.source.BibtexWriter/SourceField
   └─► service.LatexCompiler

controller ◄──► view      (zyklisch: OutlineController hält OutlinePanel, TextWindow, FormalitiesPanel,
                           SourcePanel, MainWindow; Views rufen Controller)
model      ──► controller (!)  LATEXParser, XMLParser, JSONParser hängen am OutlineController
model      ──► view (!)        LATEXParser nutzt view.CFileChooser und JFrame
model      ──► Swing (!)       OutlineNode erbt DefaultMutableTreeNode
service    ──► nur JDK         LatexCompiler ist sauber isoliert
```

Folgerung: Das Modell ist **nicht UI-frei**. In Rust wird zuerst ein reines Domänenmodell (Projekt = Baum + Spalten + Formalitäten + Quellen) gebaut; Parser und Generator arbeiten nur auf diesem Modell, nie auf UI-Zustand.

### 5.2 Wer hängt von wem ab (wichtigste Kanten)

| Klasse | hängt ab von |
|---|---|
| `LATEXParser` | `OutlineController` (Settings, Quellen, Wurzel), `TreeModel`, `ImageLibrary`, `FigureReferenceExpander`, `CitationExpander`, `BibtexWriter`, `LatexSettings`, `PageBreakMode`, `LatexExportMode`, `CFileChooser`, `JFrame` |
| `FigureReferenceExpander` | `ImageLibrary`, `ImageEntry` |
| `CitationExpander` | `SourceEntry` |
| `BibtexWriter` | `SourceEntry`, `SourceField`, `SourceType` |
| `XMLParser` / `JSONParser` | `OutlineController` (Header, Spalten, Settings, Quellen, `replaceRootContents`, `addColumn`), `OutlineNode`, `Column`, `ColumnType`, `LatexSettings`, `LatexMetadata`, `PageBreakMode`, `SourceEntry/Field/Type` |
| `ClipboardXML` | `OutlineController`, `OutlineNode`, `Column`, `ColumnType` |
| `FileController` | `OutlineController`, `MainWindow` (Statusleiste, ImageLibrary), `XMLParser`, `JSONParser`, `LATEXParser`, `BuildAction`, `AppPreferences`, `CFileChooser` |
| `EditController` | `UndoManager`, `OutlineController`, `ClipboardXML`, `DeleteEntryCommand`, `PasteCommand` |
| `OutlineController` | `OutlinePanel`, `TextWindow`, `MainWindow`, `FormalitiesPanel`, `SourcePanel`, `ColumnController` (über OutlinePanel), `ColumnHeader`, `BibtexWriter`, `LatexSettings` |
| `OutlineTransferHandler` | `MainWindow`, `MoveEntryCommand` |
| alle `*Command` | `OutlineController`, `DefaultTreeModel`, `OutlineNode` |
| alle Outline-`*Action` | `OutlineController`, `UndoManager`, jeweiliger Command |
| `BuildAction` | `LatexCompiler`, `PDFPreviewPanel`, `TexExporter` (= `FileController::exportLatexTo`) |
| `LatexCompiler` | nur JDK |
| `ImageLibrary` | `ImageEntry`, `ImagePlacement`, `java.awt.Desktop`, `ImageIO` |
| `ImageManagementPanel` | `ImageLibrary`, `ImageEntry`, `ImagePlacement`, `ThumbnailCache` |
| `ThumbnailCache` | `ImageEntry`, PDFBox, `ImageIO` |
| `FormalitiesPanel` | `ImageLibrary`, `LatexSettings`, `LatexMetadata`, `LatexExportMode`, `PageBreakMode` |
| `SourcePanel` | `SourceEntry`, `SourceField`, `SourceType`, `BibtexWriter` |
| `TextWindow` | `OutlineNode`, `TextCompletion` |
| `SearchOverlay` | `OutlineController`, `TextWindow`, `ContentSearch` |
| `OutlinePanel` | `MainWindow`, `HeaderPanel`, `BodyPanel`, `ColumnPanel`, `ColumnController`, `HoverTreeCellRenderer`, `RowHoverManager`, `OutlineTransferHandler`, `OutlineNode` |
| `ColumnController` | `ColumnModel`, `Column`, `ColumnType`, `ColumnCellView`, `RowHoverManager` |
| `SettingsWindow` | `AppPreferences`, `AppTheme`, `OutlineController` |
| `Menubar` | alle Action-Bündel, `SettingsWindow`, `OutlineController`, `OutlinePanel` |
| `Toolbar` | `OutlineActions`, `BuildAction` |
| `NavigationSidebar` | `AppTheme` |
| `HoverTreeCellRenderer` | `RowHoverManager`, `AppPreferences`, `AppTheme`, `OutlineNode` |

### 5.3 Toter Code
- `view.LatexExportDialog` (früherer Export-Dialog, durch `FormalitiesPanel` ersetzt).
- `view.columns.ColumnType` (Duplikat von `model.columns.ColumnType`).
- `LatexCompiler.Engine.XELATEX/LUALATEX` (nicht auswählbar).
- `LatexExportMode.CANCELLED` (nur noch Altlast, wird beim Lesen auf STANDARD gesetzt).

## 6. Konfigurations- und Datendateien

| Datei | Ort | Format | Inhalt |
|---|---|---|---|
| Projektdatei `*.xml` / `*.json` | vom Nutzer gewählt | XML (DOM) / JSON (eigen) | Header, Spalten, Formalitäten, Quellen, Baum |
| `img/figures.properties` | Bilderordner neben JAR | Java-Properties, UTF-8 | Platzierung, Breite, Beschriftung, Label je Bilddatei |
| `img/*.png|jpg|jpeg|pdf` | Bilderordner | Binär | Abbildungen |
| Java Preferences | Windows: `HKCU\Software\JavaSoft\Prefs\model\preferences`, macOS: `~/Library/Preferences/com.apple.java.util.prefs.plist` | System | darkMode, fullscreen, selectAfterDelete, showIcon, lastFile (Schlüssel `""`) |
| `texlinr-build*/` | System-Temp | Ordner | `main.tex`, `references.bib`, `img/`, TeX-Hilfsdateien, `main.pdf`, `main.texlinr-preamble` |
| `src/main/resources/icons/*.png` | im JAR | PNG | 16 Icons (Toolbar, Baum-Pfeile, Punkt, Dokument-Symbol) |
| `src/main/resources/images/texlinr_logo.png` | im JAR | PNG | Fenster-Icon (wird App-Icon) |

Es gibt **keine** weiteren Konfigurationsdateien (keine `.properties`/`.yaml` für die App, keine Template-Dateien, keine Logging-Konfiguration).
