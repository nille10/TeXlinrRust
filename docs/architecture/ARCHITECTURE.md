# ARCHITECTURE – TeXlinr in Rust + Tauri 2

> Phase B. Baut auf `migration-analysis/*` und `DECISIONS.md` auf. Versionen werden in Phase C beim Anlegen auf den dann aktuellen stabilen Stand festgelegt (Tauri 2.x, React 19, Vite, Tailwind 4, TypeScript 5).

---

## 1. Überblick

```
┌──────────────────────────── WebView (React + TS) ────────────────────────────┐
│ AppShell · Sidebar · Toolbar · StatusBar                                     │
│ Outline · NoteEditor (CodeMirror) · Search · Images · Formalities · Sources  │
│ PdfPreview (pdf.js) · Settings · Dialoge                                     │
│           │ invoke(command, args)              ▲ listen(event)              │
└───────────┼────────────────────────────────────┼──────────────────────────────┘
            ▼   typisierte IPC (serde ⇄ TS-Typen)  │
┌──────────────────────────── Rust (src-tauri) ────────────────────────────────┐
│ commands/*   dünne Schicht: Argumente prüfen → Service aufrufen → DTO        │
│ AppState     Mutex<Session> (offenes Projekt, History, Pfade) + Settings     │
│──────────────────────────── Domäne (ohne Tauri) ─────────────────────────────│
│ project · outline · columns · formalities · sources · images · search        │
│ latex (generator, templates, figures, cite, bibtex, escape, paper)           │
│ formats (texlinr, legacy_xml, legacy_json, clipboard)  · validation          │
│──────────────────────────── Infrastruktur ───────────────────────────────────│
│ filesystem (sichere Pfade, atomar, Backups) · pdf (detect, compiler, log)    │
│ settings (JSON im App-Config-Dir) · logging (tracing)                        │
└──────────────────────────────────────────────────────────────────────────────┘
            │ std::process (Whitelist)               │ Dateisystem (Projektordner)
            ▼                                        ▼
     latexmk / pdflatex / bibtex / biber       <Projekt>/projekt.texlinr, img/, .texlinr/
```

Regeln:
1. **Domänenmodule kennen weder Tauri noch das Dateisystem** (außer über Traits aus `filesystem`). Alles ist mit `cargo test` ohne Fenster testbar.
2. **Eine Quelle der Wahrheit:** das offene Projekt lebt in Rust. Das Frontend hält nur Ansichtszustand (Auswahl, auf-/zugeklappt, Scroll, Zoom) und einen Snapshot zur Anzeige.
3. **Jede Änderung** läuft über einen Command, der eine `Revision` zurückgibt; das Frontend aktualisiert seinen Snapshot daraus (siehe §5).
4. **Fehler** sind typisiert (`thiserror`), werden als `{ code, message, details? }` serialisiert und im Frontend als Toast oder Dialog gezeigt. `anyhow` nur in Infrastruktur und `main`.
5. **Logging** mit `tracing` in eine rotierende Datei im App-Log-Verzeichnis plus Konsole im Debug-Build. Keine Notizinhalte im Log.

## 2. Repository-Struktur

```
TeXlinrRust/
├── Cargo.toml                         Workspace
├── crates/
│   └── texlinr-core/                  Domäne + latex + formats (keine Tauri-Abhängigkeit)
│       ├── src/{project,outline,columns,formalities,sources,images,search,latex,formats,validation,filesystem}/
│       └── tests/                     Golden-Master + Integration
├── src-tauri/                         App-Crate
│   ├── src/{main.rs,lib.rs,state.rs,error.rs,menu.rs,commands/,pdf/,settings/,logging.rs}
│   ├── capabilities/default.json      minimale Rechte
│   ├── icons/                         aus texlinr_logo.png erzeugt
│   └── tauri.conf.json                Bundles, Dateizuordnung .texlinr, CSP
├── src/                               Frontend (siehe §7)
├── reference/                         Java-Referenzprojekte + erzeugte .tex/.bib/.pdf
├── docs/                              Analyse, ADRs, diese Architektur
└── .github/workflows/{ci.yml,release.yml}
```

Begründung für den eigenen `texlinr-core`-Crate: Die LaTeX- und Formatlogik ist das Kritischste und soll unabhängig von Tauri gebaut und getestet werden (schnelle CI, keine WebView-Abhängigkeiten im Test).

## 3. Module im Detail

| Modul | Inhalt | Wichtige Typen/Funktionen | Java-Ursprung |
|---|---|---|---|
| `project` | Projekt = Dokument + Ordner; Neu, Öffnen, Speichern, Import, Export-Legacy, Dirty, Revision | `Project`, `ProjectPaths`, `Session`, `open_project`, `save_project`, `import_legacy` | FileController, OutlineController (Teile) |
| `outline` | Baum mit stabilen IDs, Regeln, Commands, History | `Outline`, `Node`, `NodeId`, `Command` (enum), `History`, `MAX_LEVEL = 3` | OutlineNode, *Command, UndoManager |
| `columns` | Spaltendefinitionen + Werte je `NodeId` | `Column`, `ColumnId`, `ColumnType`, `ColumnValue` | model.columns, ColumnController |
| `formalities` | Einstellungen mit Defaults/Normalisierung | `Formalities`, `Metadata`, `Template`, `PageBreakMode`, `PageUnit` | LatexSettings, LatexMetadata, … |
| `sources` | Quellen, Typen, Felder, Pflicht, Schlüsselvorschlag | `Source`, `SourceType`, `SourceField`, `suggest_key`, `missing_required` | model.source |
| `images` | Bilder des Projekts, Import/Konvertierung, Labels, Papierkorb, Thumbnails (Raster) | `ImageLibrary`, `ImageEntry`, `Placement`, `import_files`, `rename`, `remove`, `suggest_label` | ImageLibrary, ImageEntry |
| `latex` | Generator und Vorlagen, Expansion, BibTeX, Escaping, Papierformat | `generate(&Project, &ImageLibrary) -> LatexOutput { tex, bib }`, `templates::{standard, expert}` | LATEXParser, Expander, BibtexWriter |
| `formats` | `texlinr` (neu, JSON), `legacy_xml`, `legacy_json`, `clipboard` | `read_*`, `write_*` | XMLParser, JSONParser, ClipboardXML |
| `search` | Volltextsuche in Notizen | `search(&Outline, query) -> SearchResult` | ContentSearch |
| `validation` | Labels, Schlüssel, Titel-Warnungen, Pfade | `is_valid_label`, `is_valid_key`, `title_warnings` | verstreut |
| `filesystem` | atomares Schreiben, Backups, Pfad-Sandbox, Kopieren mit mtime | `write_atomic`, `ensure_inside`, `copy_if_changed` | – |
| `pdf` (App-Crate) | TeX-Erkennung, Kompilierung, Log-Auswertung | `TexInstallation`, `detect()`, `compile(&BuildRequest) -> BuildResult` | LatexCompiler |
| `export` (App-Crate) | Build für Vorschau, Export .tex, Export .pdf | `build_preview`, `export_tex`, `export_pdf` | BuildAction, FileController |
| `settings` (App-Crate) | App-Einstellungen | `AppSettings`, `load`, `save` | AppPreferences, AppTheme |

## 4. Datenmodelle

### 4.1 Rust (Kern)

```rust
pub struct Project {
    pub schema_version: u32,              // 1
    pub title: String,                    // ADR-005: Titel des Dokuments (Header + Wurzel)
    pub columns: Vec<Column>,
    pub formalities: Formalities,
    pub sources: Vec<Source>,
    pub images: Vec<ImageMeta>,           // Angaben je Datei in img/ (ersetzt figures.properties)
    pub outline: Outline,
}

pub struct Outline { pub root: Node }     // Wurzel unsichtbar, Ebene 0
pub struct Node {
    pub id: NodeId,                       // u64, stabil innerhalb der Sitzung, nicht gespeichert
    pub title: String,
    pub content: String,                  // LaTeX, unverändert
    pub children: Vec<Node>,
}

pub struct Column { pub id: ColumnId, pub title: String /* ≤ 20 Zeichen */, pub kind: ColumnType,
                    pub values: HashMap<NodeId, ColumnValue> }
pub enum ColumnType { Checkbox, Textfield }
pub enum ColumnValue { Bool(bool), Text(String) }

pub struct Formalities {
    pub template: Template,               // Standard | Expert
    pub cover_page: bool,                 // true
    pub metadata: Metadata,
    pub page_width: u32,                  // 50..=500, Default 210
    pub page_unit: PageUnit,              // Mm | Cm | Inch
    pub page_break_mode: PageBreakMode,   // Automatic | BeforeEachSection | Manual
    pub show_page_numbers: bool,          // true
    pub logo_label: String,               // normalisiert (trim, ohne führendes '\')
}
pub struct Metadata { pub fachbereich: String, pub abteilung: String, pub titel: String,
                      pub art_der_arbeit: String, pub autoren: Vec<String>, pub ort: String,
                      pub betreuer: Vec<String> }

pub struct Source { pub key: String, pub auto_key: String, pub kind: SourceType,
                    pub corporate_author: bool, pub fields: BTreeMap<SourceField, String> }

pub struct ImageMeta { pub file_name: String, pub placement: Placement, pub width_percent: u8 /* 5..=100 */,
                       pub caption: String, pub label: String }
pub enum Placement { Auto, Here, Top, Bottom, FloatPage, Exact }   // htbp, h!, t, b, p, H
```

`NodeId`/`ColumnId` werden beim Laden vergeben. Spaltenwerte werden in `projekt.texlinr` direkt am Knoten gespeichert (wie im Java-Format), im Speicher über die ID zugeordnet.

### 4.2 Dateiformat `projekt.texlinr` (JSON, UTF-8, ohne BOM)

```json
{
  "format": "texlinr",
  "schemaVersion": 1,
  "title": "Entwicklung eines Outliners …",
  "columns": [ { "title": "Erledigt", "type": "CHECKBOX" }, { "title": "Status", "type": "TEXTFIELD" } ],
  "formalities": { "mode": "EXPERT", "coverPage": true, "pageWidth": 210, "pageUnit": "mm",
                   "pageBreakMode": "AUTOMATIC", "showPageNumbers": true, "logo": "fig:logo",
                   "fachbereich": "Technik", "abteilung": "…", "titel": "…", "artDerArbeit": "Bachelorarbeit",
                   "ort": "Musterstadt", "autoren": ["…"], "betreuer": ["…"] },
  "sources": [ { "key": "Lamport1994", "type": "BOOK", "corporate": false,
                 "fields": { "AUTHOR": "Lamport, Leslie", "TITLE": "{LaTeX}: …" } } ],
  "images": [ { "file": "architektur.png", "placement": "AUTO", "width": 80,
                "caption": "Aufbau der Anwendung", "label": "fig:architektur" } ],
  "outline": { "title": "…", "content": "", "columns": [], "children": [
      { "title": "Einleitung", "content": "…", "columns": [true, "offen"], "children": [] } ] }
}
```
Enum-Namen wie in Java, damit Import/Export trivial bleiben. Unbekannte Felder werden beim Lesen ignoriert, höhere `schemaVersion` → Fehlermeldung „mit neuerer Version erstellt“.

### 4.3 Einstellungen (`settings.json` im App-Config-Verzeichnis)

```json
{ "darkMode": false, "fullscreen": false, "selectAfterDelete": true, "showIcon": true,
  "accent": "#204AEA", "accentDark": "#1634B8", "accentLight": "#DCE4FD",
  "recentProjects": ["C:/…/Bachelorarbeit"], "texDirectory": null,
  "window": { "previewWidth": 520, "treeSplit": 0.6 } }
```
`darkMode` bleibt ein Schalter wie in Java (hell/dunkel); „System folgen“ nur, wenn du es willst.

## 5. Zustandsfluss und Undo/Redo

- `Session { project, paths, history: History, revision: u64, dirty: bool }` in `Mutex` im Tauri-State.
- Strukturelle Änderungen (neu, löschen, promote, demote, verschieben, einfügen, ausschneiden) sind `outline::Command`s mit `apply`/`revert` auf IDs; nur diese kommen in die History (wie in Java). Beim Öffnen/Neu wird die History geleert (ADR-003).
- Nicht-strukturelle Änderungen (Titel, Notiz, Spaltenwert, Formalitäten, Quellen, Bildangaben) sind direkte Setter ohne History (wie in Java).
- Jeder schreibende Command liefert `Revision { revision, dirty, outline?: OutlineSnapshot, selection?: Vec<NodeId>, status?: String }`. Nur die betroffenen Teile werden zurückgegeben.
- Notizen: Das Frontend sendet Textänderungen entprellt (300 ms) und beim Knotenwechsel sofort; Rust markiert dirty.

## 6. Tauri-Kommandos und Events

Alle Commands sind `async`, geben `Result<T, AppError>` zurück und erhalten keine freien Pfade außer aus Dialogen, die Rust selbst öffnet (siehe Sicherheit).

### 6.1 Projekt und Dateien
| Command | Zweck |
|---|---|
| `project_new(name)` | Ordner-Dialog in Rust, legt Projektordner an, öffnet ihn |
| `project_open()` / `project_open_path(path)` | Dialog bzw. Pfad aus „Zuletzt“/Dateizuordnung; prüft Struktur |
| `project_save()` / `project_save_as()` | atomar + Backup; „Speichern unter“ = Projektordner kopieren |
| `project_import_legacy()` | XML/JSON wählen, Bilderordner wählen, neuen Projektordner anlegen |
| `project_export_legacy(format)` | XML oder JSON im Java-Format |
| `project_close(force)` | Dirty-Prüfung liefert `NeedsConfirmation` ans Frontend |
| `project_snapshot()` | kompletter Zustand zum Rendern |
| `recent_projects()` | Liste |

### 6.2 Gliederung, Spalten, Suche
`outline_add_root(after_selection)`, `outline_add_sibling(id)`, `outline_add_child(id)`, `outline_delete(ids)`, `outline_promote(id)`, `outline_demote(id)`, `outline_move(ids, target, index)`, `outline_rename(id, title)`, `outline_set_content(id, content)`, `outline_copy(ids) → clipboard`, `outline_cut(ids)`, `outline_paste(target)`, `history_undo()`, `history_redo()`, `document_set_title(title)`,
`column_add(title, type)`, `column_rename(id, title)`, `column_remove(id)`, `column_set_value(column, node, value)`,
`search(query) → [{ node, start, length }]`, `completion_items() → { figures, citations }`.

### 6.3 Formalitäten, Quellen, Bilder
`formalities_set(f)`,
`source_add()`, `source_duplicate(key)`, `source_update(index, source)`, `source_delete(index)`, `source_suggest_key(index)`, `bibtex_preview() → String`, `bibtex_save()` (Dialog),
`images_list()`, `images_import(paths)` (Pfade aus Tauri-Drop-Event oder Dialog), `images_import_dialog()`, `image_update(file, meta)`, `image_rename(file, new_base)`, `image_remove(file)`, `image_latex(file) → String`, `image_thumbnail(file, max) → bytes`, `images_open_folder()`.

### 6.4 Build, Export, TeX
| Command | Zweck |
|---|---|
| `build_preview()` | generiert nach `.texlinr/build/main.tex`, kompiliert im Hintergrund-Task, sendet Events |
| `build_cancel()` | beendet den Prozessbaum |
| `export_tex()` | Dialog `.tex`, Überschreib-Rückfrage (auch `references.bib`, `img/`) |
| `export_pdf()` | Dialog `.pdf`, Rückfrage, Build, Kopie |
| `preview_pdf_bytes()` | liefert das letzte gute `main.pdf` für pdf.js |
| `tex_status()` / `tex_redetect()` / `tex_choose_directory()` | ADR-002 |

Events (Rust → Frontend): `build://started`, `build://log` (gepuffert), `build://finished { success, errors[≤15], logTail }`, `project://changed-externally` (img/ geändert → neu einlesen), `menu://<aktion>`, `app://close-requested`.

### 6.5 Einstellungen
`settings_get()`, `settings_set(patch)`, `open_manual()` (fest verdrahtete Handbuch-URL).

## 7. Frontend

### 7.1 Struktur
```
src/
├── main.tsx, App.tsx
├── lib/ipc.ts                 typisierte Wrapper um invoke/listen (Typen aus Rust per ts-rs generiert)
├── lib/shortcuts.ts           zentrale Shortcut-Registry (CmdOrCtrl, Shift+Shift)
├── state/                     zustand-Stores: project (Snapshot), view (Auswahl, Expand, Bereich), build, settings
├── app/                       AppShell, Sidebar, Toolbar, StatusBar, StartScreen, CloseGuard
├── outline/                   OutlineView, OutlineTree, OutlineRow, InlineRename, ColumnHeader, ColumnCell, dnd
├── editor/                    NoteEditor (CodeMirror 6, LaTeX-Modus), completion.ts (\cite:, \fig:, Kürzel)
├── search/                    SearchOverlay
├── images/                    ImagesView, ImageGrid, ImageCard, ImageDetail, DropZone
├── formalities/               FormalitiesView (Sektionen Dokument, Titelseite, Seite)
├── sources/                   SourcesView, SourceList, SourceForm, BibPreview
├── preview/                   PdfPreview (pdf.js, virtuelle Seitenliste), ZoomControls, BuildErrorDialog
├── settings/                  SettingsDialog (Allgemein, Farben, LaTeX)
└── components/                Button, IconButton, Input, TextArea, Select, Combobox, Checkbox, Switch,
                               NumberField, Dialog, ConfirmDialog, Toast, Tooltip, SplitPane, Tabs,
                               EmptyState, Kbd, Badge, Spinner
```

### 7.2 Layout (entspricht Java, modernisiert)
```
┌ Titelleiste (nativ, macOS mit transparentem Overlay) ───────────────────────────┐
│ Toolbar: + Root · + Eintrag · + Unter · Löschen · ← · → · Auf · Zu · Spalte   ▶ Build │
├──────┬──────────────────────────────────────┬──────────────────────────────────┤
│ Side │  Bereich (Tree | Bilder | Formal. |   │  PDF-Vorschau                    │
│ bar  │  Quellen)                            │  (Zoom-Leiste schwebend)         │
│ 4    │  Tree: Gliederung + Spalten           │                                  │
│ Icons│  ─── Trenner ───                      │                                  │
│      │  Notizeditor                          │                                  │
├──────┴──────────────────────────────────────┴──────────────────────────────────┤
│ Statusleiste: Meldung · Build-Status · gespeichert um …                         │
└─────────────────────────────────────────────────────────────────────────────────┘
```
Ab schmaler Fensterbreite (< 1100 px) klappt die Vorschau ein (Umschalter in der Toolbar), unter 800 px wird die Sidebar zur Icon-Leiste ohne Text.

### 7.3 Designsystem
- Tokens als CSS-Variablen (Tailwind-Theme): Akzent/Akzent-dunkel/Akzent-hell aus den Einstellungen (Standard wie Java: `#204AEA`, `#1634B8`, `#DCE4FD`), neutrale Grautöne für hell/dunkel, Radius 6/10 px, Abstände 4er-Raster.
- Typografie: Systemschrift (`-apple-system`, `Segoe UI Variable`, `Segoe UI`), 13 px Basis, Monospace für Notizen/Code.
- Icons: Lucide (Ersatz der 16 PNGs; Mapping in Phase C).
- Bewegung: 120–180 ms Übergänge für Hover, Panels, Dialoge; `prefers-reduced-motion` respektiert.
- Native Anmutung: natives Menü (Tauri), Kontextmenüs, keine Textauswahl auf UI-Chrome, Fokusringe in Akzentfarbe, keine Browser-Standardshortcuts (Neu laden, Zoom) im Release-Build.

## 8. Sicherheit (Tauri)

- **Capabilities:** nur `core:default`, `dialog:allow-open/save/ask/confirm`, `clipboard-manager:allow-write-text/read-text`, `opener` eingeschränkt auf die Handbuch-URL und den Bilderordner. **Kein** `fs`- und **kein** `shell`-Plugin im Frontend.
- Dateizugriffe nur in Rust; jeder Pfad wird gegen den Projektordner geprüft (`ensure_inside`), Ausnahmen sind Pfade, die Rust selbst per Dialog erhalten hat.
- Externe Prozesse: feste Whitelist, absolute Pfade, feste Argumente, `cwd` = Build-Ordner, Timeout 180 s, Prozessbaum wird beendet. Kein `shell-escape`.
- CSP: `default-src 'self'`; pdf.js-Worker lokal gebündelt; keine externen Skripte; das PDF kommt als Bytes über IPC.
- Atomare Writes + Backups; Rückfrage vor jedem Überschreiben außerhalb von `.texlinr/`.

## 9. Teststrategie (konkret)

| Test | Ort | Daten |
|---|---|---|
| Golden Master `.tex`/`.bib` | `crates/texlinr-core/tests/latex_golden.rs` | `reference/<fall>/{project.xml,main.tex,references.bib}` aus der Java-JAR |
| Legacy-Rundlauf XML/JSON | `tests/legacy_roundtrip.rs` | Beispielprojekt, Aufbau Documentation |
| Projektordner anlegen/speichern/laden/Backup | `tests/project_io.rs` | Temp-Dirs |
| Outline-Regeln (Property-Tests) | `tests/outline_props.rs` | `proptest` |
| Bilder-Import, Konvertierung, Labels | `tests/images.rs` | kleine Testbilder |
| TeX-Erkennung (mit Fake-Binaries) | `src-tauri/src/pdf/detect.rs` | Temp-Ordner mit Skripten |
| PDF-Kompilierung | `src-tauri/tests/compile.rs` (nur CI mit TeX Live) | Referenz-PDF: Seitenzahl + `pdftotext` |
| Frontend | `src/**/*.test.tsx` | Vitest |

Ablehnungsregel: CI schlägt fehl, wenn ein Golden-Master-Test fehlt oder rot ist.

## 10. CI/CD (Phase F, hier nur Gerüst)
- `ci.yml`: auf jedem Push `cargo fmt --check`, `clippy -D warnings`, `cargo test`, `npm ci`, `npm run lint`, `npm test`, `npm run build`; Job mit TeX Live (Ubuntu) für Kompilier-Tests.
- `release.yml`: Matrix `windows-latest` (x86_64-pc-windows-msvc, MSI + NSIS), `macos-latest` (aarch64-apple-darwin, optional universal), `tauri-action`, Signierung/Notarisierung über Secrets (`APPLE_CERTIFICATE`, `APPLE_ID`, `APPLE_TEAM_ID`, …), Dateizuordnung `.texlinr`.
