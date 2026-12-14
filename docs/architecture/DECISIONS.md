# DECISIONS – Architekturentscheidungen (ADR)

> Stand: 29.11.2026, nach Freigabe durch jens („Fehler beheben“, „Bilder nicht mehr global“, „Lösung für LaTeX unter Windows/macOS und PATH“).

---

## ADR-001 – Projektformat: Projektordner statt Einzeldatei

### Kontext
In Java ist ein Projekt eine einzelne `.xml`/`.json`. Die Bilder liegen global in `img/` neben der JAR, ihre Angaben in `img/figures.properties`. Dadurch teilen sich alle Arbeiten einen Bilderordner, und eine installierte App hat gar keinen beschreibbaren Ordner „neben dem Programm“.

### Entscheidung
Jede Arbeit ist ein **Projektordner** mit fester Struktur:

```
Bachelorarbeit Mustermann/              ← der Ordner, den man anlegt/öffnet/weitergibt
├── projekt.texlinr                     ← Projektdatei (JSON, versioniertes Schema)
├── img/                                ← Bilder NUR dieses Projekts
│   ├── architektur.png
│   └── logo.png
└── .texlinr/                           ← von der App verwaltet, kann gelöscht werden
    ├── build/                          ← main.tex, references.bib, img/, Hilfsdateien, main.pdf
    └── backup/                         ← letzte 5 Stände von projekt.texlinr
```

- **`projekt.texlinr`** enthält alles, was bisher in XML/JSON stand (Header, Spalten, Formalitäten, Quellen, Gliederung) **plus die Bildangaben** (Platzierung, Breite, Beschriftung, Label je Dateiname). `figures.properties` entfällt im neuen Format.
- Öffnen geht über den Ordner **oder** per Doppelklick auf `projekt.texlinr` (Dateizuordnung `.texlinr` unter Windows und macOS über den Tauri-Bundler).
- Ein neues Projekt bekommt sofort einen Ordner („Neues Projekt…“ fragt nach Name und Speicherort). Damit gibt es nie wieder Bilder ohne Projekt.
- `img/` bleibt ein normaler Ordner. Die bestehende Funktion „Bilder direkt in den Ordner kopieren, App liest neu ein“ und „Ordner öffnen“ funktioniert weiter.
- Das Build-Verzeichnis liegt im Projekt unter `.texlinr/build/` statt im System-Temp. Folge-Builds sind schneller (latexmk arbeitet inkrementell), und es wird beim Beenden nicht gelöscht.

### Kompatibilität mit der Java-Version
- **Importieren** (Datei → Importieren…): alte `.xml`/`.json` auswählen, Zielordner für das neue Projekt wählen. Die App legt den Projektordner an, übernimmt alle Daten und kopiert die **im Text per `\fig:` oder als Logo verwendeten** Bilder aus einem alten `img/`-Ordner (Ordner wird abgefragt, Vorschlag: `img/` neben der alten Datei bzw. neben der JAR) samt Angaben aus `figures.properties`.
- **Exportieren als XML/JSON** (Datei → Exportieren): schreibt das bisherige Format byte-kompatibel, damit die Java-Version die Datei weiter öffnen kann. So geht die bisherige Funktion „Speichern als XML/JSON“ nicht verloren.
- Die LaTeX-Ausgabe ändert sich dadurch **nicht**: Bilder liegen beim Build weiterhin unter `img/` neben `main.tex`.

### Verworfene Alternative
Eine einzelne `.texlinr`-Datei als ZIP mit Bildern drin. Vorteil: eine Datei zum Weitergeben. Nachteil: Bilder lassen sich nicht mehr einfach im Explorer/Finder in den Ordner legen, jedes Speichern schreibt das ganze Archiv neu, und bei einem Absturz während des Schreibens ist alles betroffen. Für die Weitergabe gibt es stattdessen später optional „Projekt als ZIP exportieren“.

### Sicherheit
- Speichern atomar (Temp-Datei im selben Ordner + Rename), vorher Kopie nach `.texlinr/backup/`.
- Bild-Dateinamen werden wie bisher bereinigt (`sanitizeBaseName`), Pfade dürfen den Projektordner nicht verlassen (kein `..`, keine absoluten Pfade in `projekt.texlinr`).
- Überschreiben bestehender Dateien beim Export nur nach Rückfrage.

---

## ADR-002 – TeX unter Windows und macOS finden und aufrufen

### Kontext
Java ruft `latexmk`/`pdflatex` über den `PATH` auf und ergänzt unter macOS drei feste Pfade. Probleme in der Praxis:
- macOS: aus dem Finder/Dock gestartete Apps erben den Shell-PATH nicht; MacTeX liegt unter `/Library/TeX/texbin`, BasicTeX/Homebrew/MiKTeX-für-Mac woanders.
- Windows: MiKTeX installiert sich oft nur für den Benutzer (`%LOCALAPPDATA%`), der PATH wird erst nach Neuanmeldung wirksam; `latexmk` braucht bei MiKTeX ein separat installiertes **Perl** und schlägt sonst fehl; MiKTeX möchte fehlende Pakete nachinstallieren und zeigt dafür evtl. einen Dialog; Konsolenfenster blitzen auf.

### Entscheidung: Modul `pdf::detect` mit fester Suchreihenfolge

1. **Vom Nutzer festgelegter TeX-Ordner** aus den Einstellungen (optional, nur wenn er gesetzt ist).
2. **PATH des Prozesses**, unter macOS vorher ergänzt um den **Login-Shell-PATH** (einmal beim Start `"$SHELL" -l -c 'printf %s "$PATH"'`, mit Timeout 3 s; Ansatz wie `fix-path-env` von Tauri).
3. **Bekannte Installationsorte**:

| System | Orte (in dieser Reihenfolge) |
|---|---|
| macOS | `/Library/TeX/texbin` (MacTeX, BasicTeX), `/usr/local/texlive/<jahr>/bin/universal-darwin` (neuestes Jahr zuerst), `/opt/homebrew/bin`, `/usr/local/bin`, `~/bin` (MiKTeX für Mac) |
| Windows | `%LOCALAPPDATA%\Programs\MiKTeX\miktex\bin\x64`, `%ProgramFiles%\MiKTeX\miktex\bin\x64`, `C:\texlive\<jahr>\bin\windows` bzw. `bin\win64`/`bin\win32` (neuestes Jahr zuerst), Installationspfad aus der Registry (`HKCU`/`HKLM\Software\MiKTeX.org\MiKTeX`) |

4. Für jeden Kandidaten werden `latexmk`, `pdflatex`, `bibtex` einzeln mit `--version` geprüft (Timeout 15 s wie bisher). Das Ergebnis (Distribution, Version, Pfade, ob latexmk wirklich lauffähig ist) wird gecacht und in den Einstellungen angezeigt.

### Aufruf
- Gleiche Kommandozeilen wie in Java (latexmk-Weg, sonst pdflatex → bibtex/biber → pdflatex → pdflatex), **absolute Programmpfade** statt Namen, Kind-PATH = gefundener TeX-Ordner vorn + System-PATH (damit latexmk seine Hilfsprogramme findet).
- **Windows:** Prozesse mit `CREATE_NO_WINDOW` (kein Konsolenfenster), in einem **Job Object**, damit beim Timeout (180 s) oder Abbruch der ganze Baum (latexmk → perl → pdflatex) beendet wird. Ist `latexmk --version` wegen fehlendem Perl nicht lauffähig, greift automatisch der Fallback ohne latexmk (wie in Java, nur jetzt mit Hinweis im TeX-Status).
- **MiKTeX:** fehlende Pakete. Erkennt die App MiKTeX, bekommt `pdflatex` die Option `--enable-installer` (bei latexmk über `-pdflatex="pdflatex --enable-installer %O %S"`), damit fehlende Pakete ohne Dialog nachinstalliert werden, sofern MiKTeX das erlaubt (umgesetzt in Phase E, `pdf/compiler.rs`). Der Test mit einer frischen MiKTeX-Installation unter Windows steht in der Abnahme-Checkliste (`docs/ABNAHME.md`).
- **macOS/Linux:** eigene Prozessgruppe, beim Timeout `killpg`.
- Keine Shell, keine freien Argumente aus dem Frontend, nur die Whitelist `latexmk`, `pdflatex`, `bibtex`, `biber`.

### Oberfläche
- Einstellungen → **„LaTeX“**: gefundene Distribution, Version, Pfad, Status von latexmk/pdflatex/bibtex, Buttons „Erneut suchen“ und „TeX-Ordner wählen…“.
- Findet die App nichts, zeigt der Build statt der bisherigen einzeiligen Meldung eine Hilfe mit Links: Windows → MiKTeX, macOS → MacTeX (oder BasicTeX), plus „Erneut suchen“.
- Optional, noch nicht umgesetzt: Prüfung, ob die Pakete der Experten-Vorlage vorhanden sind (`kpsewhich mdframed.sty` usw.), mit verständlicher Meldung statt eines TeX-Logs.

### Tectonic
Bleibt wie in der Analyse beschrieben eine spätere Option (z. B. als Rückfall, wenn gar kein TeX installiert ist). Kein Wechsel ohne Vergleichstest.

---

## ADR-003 – Bekannte Fehler werden behoben

| Fehler in Java | Behebung |
|---|---|
| Öffnen und Beenden beide auf Strg/Cmd+Q | Öffnen = CmdOrCtrl+O, Beenden = CmdOrCtrl+Q |
| Strg+Umschalt+Enter doppelt belegt | „Neuer Untereintrag“ = CmdOrCtrl+Umschalt+Enter, „Alles auf/zuklappen“ = CmdOrCtrl+Alt+Enter |
| Strg+1 in der Vorschau kollidiert mit „Bereich Tree“ | Vorschau 100 % = CmdOrCtrl+Alt+0, Bereiche bleiben CmdOrCtrl+1…4 |
| Ctrl statt Cmd auf macOS (Strg+W, Strg+←/→, Strg+Umschalt+N/R) | überall `CmdOrCtrl` |
| Undo-Verlauf bleibt nach Neu/Öffnen bestehen | wird beim Laden/Neu geleert |
| Speichern unter / LaTeX-Export überschreiben ohne Rückfrage | Rückfrage; beim LaTeX-Export auch für `references.bib` und `img/` im Zielordner |
| Akzentfarben werden nicht gespeichert | werden in den Einstellungen gespeichert |
| Umbenennen des Gliederungstitels markiert nicht „geändert“ | markiert „geändert“ |
| JSON-Import verliert den Spaltentyp aus `headerColumns` | Typ aus den Knotenwerten übernehmen, sonst Textfeld |
| Unbekannter Spaltentyp in XML bricht das Laden ab | Spalte wird als Textfeld übernommen, mit Hinweis |
| Wurzeltitel (= `\title{}` der Standard-Vorlage) nicht editierbar | **offen**, siehe ADR-005 |
| Leeres Feld auf der Titelseite (Fachbereich, Abteilung, Autor, Betreuer) bricht den Build ab („There's no line here to end“) | leeres Feld wird als `\mbox{}` geschrieben (gefunden im Test des Nutzers, 5.12.2026) |
| Autor oder Betreuer, der mit `[` beginnt, bricht den Build ab („Missing number“, LaTeX liest es als Abstand von `\\`) | `{}` davor |
| Standard-Vorlage lädt kein deutsches `babel`: `\glqq` & Co. fehlen, „Figure“/„Contents“ statt „Abbildung“/„Inhaltsverzeichnis“ | lädt `\usepackage[ngerman]{babel}` direkt nach `\documentclass` (Entscheidung des Nutzers, 5.12.2026) |
| Absätze mit Einzug (LaTeX-Standard, auch nach Abbildungen) | beide Vorlagen laden `\usepackage{parskip}` direkt nach `babel`: kein Einzug, Abstand zwischen Absätzen (Wunsch des Nutzers, 5.12.2026) |

Die letzten vier Punkte ändern die `.tex`-Ausgabe gegenüber Java; der Golden-Master-Test ergänzt die Java-Referenz um die `babel`-Zeile (Standard-Vorlage) und die `parskip`-Zeile (beide Vorlagen), leere Felder und `[` kommen in den Referenzdaten nicht vor.

**Bewusst nicht geändert** (würde die `.tex`-Ausgabe verändern): Abschnittstitel werden weiter nicht escaped. Stattdessen warnt die Gliederung bei `& % $ # _ { } ~ ^` in einem Titel.

---

## ADR-004 – Weitere Festlegungen aus der Analyse

- Kein Dashboard, keine Projektliste, keine Template-Dateien, keine Kapitel-Ebene (gibt es in Java nicht). Stattdessen: Startseite nur, wenn kein Projekt offen ist, mit „Neues Projekt“, „Projekt öffnen“, „Importieren“ und den zuletzt geöffneten Projekten (die Java-Version merkt sich eine Datei; wir zeigen bis zu 5).
- Notizeditor: CodeMirror 6, PDF-Vorschau: pdf.js.
- Rust hält den Projektzustand, Undo/Redo im Backend.
- Java-Preferences werden nicht übernommen.

## ADR-005 – Dokumenttitel der Standard-Vorlage (angenommen)

In Java kommt `\title{}` der Standard-Vorlage vom unsichtbaren Wurzelknoten, der sich in der Oberfläche nicht ändern lässt (nach „Neu“ heißt er immer „Outliner“). Entscheidung: Der sichtbare Gliederungstitel (Header) und der Wurzeltitel werden zu **einem** Feld „Titel des Dokuments“ zusammengelegt. Beim Import alter Dateien gewinnt der Wurzeltitel, damit die erzeugte `.tex` gleich bleibt.

## ADR-006 – Festlegungen aus Phase D

- **Pfade nur in Rust.** Alle Datei- und Ordnerdialoge öffnet Rust, die Oberfläche bekommt nie einen Pfad zum Schreiben. Die Oberfläche hat keine Rechte für Dateisystem, Shell oder Zwischenablage (`capabilities/default.json`: nur `core:default` und die Rückfragen des Dialog-Plugins). Kopieren läuft über Rust-Befehle; per Drag & Drop abgelegte Dateien merkt sich Rust aus dem Fensterereignis.
- **Einstellungen:** `settings_set` kann die zuletzt geöffneten Projekte und den TeX-Ordner nicht ändern; den TeX-Ordner setzt nur der Ordnerdialog, nachdem `pdflatex` darin geprüft wurde.
- **Start:** Das zuletzt geöffnete Projekt wird wieder geöffnet (Java: `tryImportLastEditedFile`); scheitert das, erscheint still die Startseite.
- **Fenster schließen / Beenden:** Rust hält das Schließen an, die Oberfläche schreibt offene Eingaben und fragt dann über Rust nativ „Speichern / Nicht speichern / Abbrechen“.
- **Tastatur:** Kürzel, die beim Tippen stören würden (Enter, Entf, ⌘←/→, Kopieren/Ausschneiden/Einfügen von Einträgen), stehen nicht im nativen Menü; sie gelten nur, wenn die Gliederung den Fokus hat. Rückgängig/Wiederholen wirken im Textfeld auf den Text, sonst auf die Gliederung. Strg+W, Strg+Umschalt+R und Strg+Umschalt+Enter bleiben wie in Java an der Strg-Taste, auch unter macOS.
- **Ziehen in der Gliederung** mit Pointer-Ereignissen statt HTML5-Drag-and-Drop, weil Letzteres unter Windows mit dem Ablegen von Dateien kollidiert.
- **Notizfeld:** CodeMirror ohne Syntaxhervorhebung (Java hat ein einfaches Textfeld), Zeilenumbruch nur an `\n`, damit `\r` im Inhalt unverändert bleibt.
- **PDF-Vorschau:** pdf.js mit gebündeltem Worker, ohne `eval`; gerendert werden nur sichtbare Seiten, höchstens 220 dpi wie in Java.
- **Abbrechen eines Builds** gibt es nur intern (beim Beenden), keinen Knopf: die Java-Version hat keinen.

## ADR-007 – Import von `.tex`-Dateien

„Datei → LaTeX-Datei importieren (.tex)…“ legt aus einem beliebigen LaTeX-Dokument ein neues Projekt an, als Umkehrung des Exports (`latex::import`).

- **Gliederung:** `\part`, `\chapter`, `\section`, `\subsection`, `\subsubsection` werden Einträge; die oberste vorkommende Ebene wird Ebene 1. Was tiefer als Ebene 3 liegt (und `\paragraph`), bleibt als Befehl im Text. Text vor der ersten Überschrift (z. B. `abstract`) wird ein eigener erster Eintrag „Zusammenfassung“ bzw. „Einleitung“, weil der Inhalt der Wurzel nicht angezeigt und nicht exportiert wird.
- **Nichts geht verloren:** Der Text zwischen den Überschriften wird Zeichen für Zeichen übernommen, auch kaputte Formeln oder nicht geschlossene Klammern. Kommentare bleiben, nur reine Trennlinien (`% =====`) fallen weg. Wörtliche Umgebungen (`lstlisting`, `verbatim`, …) werden nicht ausgewertet. Eine Überschrift am Zeilenanfang gilt auch nach einer offenen Klammer, damit ein Fehler weiter oben nicht die restliche Gliederung verschluckt.
- **Präambel:** Neu gibt es in den Formalitäten das Feld „Eigene Präambel“; sein Inhalt steht im Export direkt vor `\begin{document}` (nach einer Markierungszeile, an der der Import ihn wiedererkennt). Der Import füllt es mit den Paketen, die die gewählte Vorlage nicht schon lädt, mit eigenen Befehlen und Umgebungen (`\newcommand`, `\newtheorem`, `\theoremstyle`, `\DeclareMathOperator`, `\def`, …) und mit Befehlen, die der Text braucht (`\usetikzlibrary`, `\pgfplotsset`, `\newcolumntype`, …). Das Aussehen von Codeblöcken (`\lstset`, `\lstdefinestyle`, `\definecolor`) wird übernommen, weil es sichtbarer Teil des Inhalts ist. Nicht übernommen wird der Seitenstil: Pakete wie geometry, fontenc, lmodern, microtype, babel, fancyhdr sowie `\hypersetup`, `\setlength`; `\renewcommand` nur, wenn der Text den Befehl benutzt. Bei Dokumenten aus einer Vorlage von TeXlinr wird nur die eigene Präambel zurückgelesen. Beim Export lädt die eigene Präambel kein Paket ein zweites Mal, das die gewählte Vorlage schon lädt (sonst „Option clash“, etwa nach dem Wechsel der Vorlage): Die Zeile wird zum Kommentar, Optionen gehen bei hyperref an `\hypersetup`, sonst per `\PassOptionsToPackage` vor `\documentclass`.
- **Formalitäten:** `\title`, `\author` (getrennt an `\and`), `\date` und gängige Befehle wie `\betreuer`, `\supervisor`, `\subject` (Art der Arbeit), `\institute` werden zu Klartext. Eine von TeXlinr erzeugte Titelseite wird erkannt und vollständig zurückgelesen (Fachbereich, Abteilung, Titel, Art, Autoren, Ort, Datum, Betreuer, Logo); dann ist die Vorlage „Benutzerdefiniert“. Für das Datum gibt es neu das Feld „Datum“ (leer = `\today` wie bisher).
- **Entfällt, weil TeXlinr es erzeugt:** `\maketitle`, `\tableofcontents`, `\listoffigures`, `\listoftables`, Seitenumbrüche direkt um die Titelei, `\pagenumbering` (aus `gobble` wird „Seitenzahlen aus“), `\bibliography`/`\bibliographystyle` (Hinweis: Quellen bitte anlegen). Steht vor jedem Haupteintrag `\clearpage`, wird daraus die Einstellung „Vor jedem Haupteintrag“.
- **Bilder:** Eine `figure` mit genau einem `\includegraphics` (plus `\centering`, `\caption`, `\label`) wird ein Bild der Bibliothek (Breite, Platzierung, Unterschrift, Label) und im Text `\fig:label`. Labels ohne `:` bekommen `fig:` vorangestellt, Verweise darauf werden angepasst. Andere `\includegraphics` behalten ihre Optionen und zeigen auf `img/<name>`. Gefundene Dateien (relativ zur `.tex`, auch ohne Endung) werden kopiert, GIF/BMP zu PNG. Fehlende Bilder bleiben in der Bibliothek, damit man sie unter dem angegebenen Namen nachreicht; bis dahin meldet der Build einen Fehler bzw. „Abbildung nicht gefunden“.
- **Prüfung:** Für alle Referenzprojekte ergibt Export → Import → Export dieselbe `.tex` (bis auf Leerzeilen).
- **Abbildungsverzeichnis:** Neuer Schalter in den Formalitäten (Standard: aus). In der Standard-Vorlage steht `\listoffigures` nach `\maketitle`, in der benutzerdefinierten nach dem Inhaltsverzeichnis (ohne Titelseite vor dem ersten Abschnitt). Ein `\listoffigures` in einer importierten Datei schaltet ihn ein.
