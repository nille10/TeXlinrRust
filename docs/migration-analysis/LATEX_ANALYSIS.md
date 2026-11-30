# LATEX_ANALYSIS – LaTeX-Generierung und PDF-Erstellung in TeXlinr

> Quelle: `model/LATEXParser.java`, `model/FigureReferenceExpander.java`, `model/image/*`, `model/source/*`, `model/LatexSettings.java`, `service/LatexCompiler.java`, `action/actions/BuildAction.java`, `view/PDFPreviewPanel.java`.
> Ziel dieses Dokuments: Die Rust-Implementierung muss **byte-identische** `.tex`- und `.bib`-Dateien erzeugen können. Darum sind alle Strings, Reihenfolgen und Sonderfälle hier wörtlich festgehalten.

---

## 1. Überblick der Pipeline

```
Projektzustand (Baum, Formalitäten, Quellen, Bilder)
        │
        ▼  LATEXParser.exportTo(texFile)
 1. settings = Momentaufnahme der Formalitäten
 2. Zielordner anlegen (createDirectories)
 3. imageLibrary.refresh()         → img/ neu einlesen, figures.properties ggf. ergänzen
 4. imageLibrary.copyImagesTo(dir) → <dir>/img/<datei> (nur wenn Größe/mtime abweichen)
 5. FigureReferenceExpander(library)
 6. sources = BibtexWriter.usable(alle Quellen)   (gültiger Schlüssel, Duplikate raus)
 7. CitationExpander(sources)
 8. wenn sources nicht leer: <dir>/references.bib schreiben (UTF-8)
 9. body = toLatexString(root)
10. document = Standard- oder Expertenvorlage(body)
11. Files.writeString(texFile, document)      (UTF-8 ohne BOM, Zeilenende "\n")
        │
        ▼  LatexCompiler.compile(main.tex)  (nur beim Build/PDF-Export)
latexmk -pdf … | Fallback pdflatex → bibtex/biber → pdflatex → pdflatex
        │
        ▼  PDFPreviewPanel.showPdf(main.pdf) / Files.copy(main.pdf, Ziel)
```

Es gibt drei Einstiegspunkte, die alle **dasselbe Dokument** erzeugen:
- Menü „Export als LaTeX“ → Dateidialog → `exportTo(gewählte Datei)` (ohne Kompilierung).
- Build (F5) → `exportTo(<temp>/texlinr-build*/main.tex)` → Kompilierung → Vorschau.
- „Export als PDF“ → wie Build, danach Kopie von `main.pdf` zum Ziel.

## 2. Dokumentkörper (`toLatexString` / `getNodes`)

- Die Wurzel selbst erzeugt nichts (auch ihr Inhalt wird ignoriert).
- Für jedes Kind der Wurzel in Reihenfolge: Bei `PageBreakMode.BEFORE_EACH_SECTION` wird **vor jedem außer dem ersten** `\clearpage\n\n` geschrieben.
- Pro Knoten (rekursiv, Vorordnung):
  - Ebene 1: `\section{<titel>}\n`, Ebene 2: `\subsection{<titel>}\n`, sonst: `\subsubsection{<titel>}\n`
  - **Der Titel wird nicht escaped.**
  - Ist der Inhalt nicht leer und nicht nur Leerzeichen: `figures.expand(citations.expand(inhalt))` + `\n`. Reihenfolge wichtig: **zuerst Zitate, dann Abbildungen.**
  - Danach immer `\n`.
  - Dann alle Kinder.
- Der Inhalt selbst wird **unverändert** übernommen (Notizen sind LaTeX). Kein Escaping, keine Zeilenende-Normalisierung (Zeilenenden kommen aus dem `JTextArea`, also `\n`).
- `PageBreakMode.MANUAL` und `AUTOMATIC` verhalten sich im Generator identisch (kein Umbruch); der Unterschied ist nur semantisch.

## 3. Kürzel-Expansion

### 3.1 Zitate: `\cite:key1,key2` (`CitationExpander`)
- Präfix `\cite:`; ignoriert, wenn direkt davor ein `\` steht (`\\cite:` bleibt Text).
- Schlüssel: Buchstaben/Ziffern (`Character.isLetterOrDigit`, also Unicode); `_ : - .` nur **innerhalb** eines Schlüssels, wenn danach wieder Buchstabe/Ziffer folgt (so wird ein Satzpunkt nicht Teil des Schlüssels).
- Mehrere Schlüssel durch `,` ohne Leerzeichen. Ein hängendes Komma gehört nicht dazu.
- Bekannte Schlüssel (Vergleich ohne Groß-/Kleinschreibung gegen die *brauchbaren* Quellen) werden gesammelt, die Original-Schreibweise aus dem Text bleibt: `\cite{a,b}`.
- Jeder unbekannte Schlüssel erzeugt **vor** dem `\cite{…}` den Text `\textbf{[Quelle <key> nicht gefunden]}` (nur `_` wird zu `\_`).
- Kein Treffer nach dem Präfix (z. B. `\cite: `): Text bleibt unverändert.

### 3.2 Abbildungen: `\fig:label` (`FigureReferenceExpander`)
- Kandidaten: alle Bilder, deren Label ein `:` enthält, **nach Labellänge absteigend** sortiert (längstes Label gewinnt).
- Scan Zeichen für Zeichen; `\\` (Zeilenumbruch) wird übersprungen und nie als Kürzel gewertet.
- Nach einem `\` wird geprüft, ob ein Label exakt folgt und danach **kein** Label-Zeichen (`[A-Za-z0-9:_-]`) kommt. Treffer → Block `ImageEntry.toLatex()` einfügen, mit vorangestelltem `\n`, falls die Ausgabe bisher nicht auf `\n` endet.
- Kein bekanntes Label, aber Text beginnt mit `fig:` und hat mindestens ein Label-Zeichen danach → Block `\textbf{[Abbildung <label> nicht gefunden]}\n` (mit `_` → `\_`), ebenfalls mit vorangestelltem Zeilenumbruch.
- Andere `\befehle` bleiben unverändert.
- Hinweis: Das funktioniert für jedes Präfix mit `:` (z. B. `\tab:x`, wenn ein Bild so heißt). Nur die Fehlermeldung ist auf `fig:` beschränkt.

### 3.3 `figure`-Block (`ImageEntry.toLatex`)
```
\begin{figure}[<code>]
    \centering
    \includegraphics[width=<faktor>\textwidth]{img/<dateiname>}
    \caption{<beschriftung>}      ← nur wenn nicht leer; trim, Zeilenumbrüche (mit Umgebungs-Whitespace) → ein Leerzeichen; NICHT escaped
    \label{<label>}               ← nur wenn nicht leer
\end{figure}
```
- Einrückung: genau 4 Leerzeichen.
- `<code>` aus `ImagePlacement`: AUTO=`htbp`, HERE=`h!`, TOP=`t`, BOTTOM=`b`, FLOAT_PAGE=`p`, EXACT=`H`.
- `<faktor>` = Prozent/100 als Dezimalzahl **ohne überflüssige Nullen** (`BigDecimal.movePointLeft(2).stripTrailingZeros().toPlainString()`): 100→`1`, 80→`0.8`, 75→`0.75`, 5→`0.05`. Breite ist auf 5…100 begrenzt.
- Pfad immer mit `/`, Ordner `img`.

## 4. Vorlage „Standard“ (`buildStandardLatexDocument`)

Wörtliche Ausgabe (bedingte Zeilen markiert):

```latex
\documentclass[a4paper]{article}          ← bei A4; sonst \documentclass{article}
\usepackage{graphicx} % Required for inserting images
\usepackage{float} % Platzierung [H] für Abbildungen
\usepackage{url} % \url im Literaturverzeichnis            ← nur wenn Quellen vorhanden
\usepackage{listings} % Codeblöcke (lstlisting)
\usepackage{amsmath}
\usepackage{amssymb}
\usepackage[<paperOptions>]{geometry}                    ← nur wenn NICHT A4
\title{<escape(Titel des Wurzelknotens)>}
\author{<escape(autor1)> \and <escape(autor2)> …}
\date{\today}

\begin{document}
\pagenumbering{gobble}                                    ← nur wenn Seitenzahlen aus
\maketitle

<body><bibliography>\end{document}
```

Eigenschaften: kein `inputenc`/`fontenc`/`babel` → Computer Modern (OT1), englische Datums- und Bezeichnungsformate („References“), UTF-8 über den LaTeX-Kernel-Default (seit 2018). Kein `geometry` bei A4 → Standardränder von `article`.

## 5. Vorlage „Experte / Benutzerdefiniert“ (`buildExpertLatexDocument`)

Reihenfolge der Präambel (vollständiger Wortlaut in `LATEXParser.buildExpertLatexDocument`, muss 1:1 als Golden-Master übernommen werden):

| Block | Inhalt |
|---|---|
| Klasse | `\documentclass[12pt]{article}` |
| Encoding & Sprache | `inputenc[utf8]`, `fontenc[T1]`, `babel[ngerman]` |
| Grafik/Layout | `graphicx`, `xcolor`, `geometry`, `calc`; `\geometry{<paperOptions>, margin=2.5cm}` |
| Hintergrund | `eso-pic`, `\newcommand\BackgroundWave{…\includegraphics[width=\paperwidth]{logo/hsel-welle-grey}…}` (definiert, nie benutzt) |
| Beispiel-Boxen | `etoolbox`, `mdframed[framemethod=TikZ]`, Zähler `exmp` je `section`, Umgebung `exmp` mit TikZ-Titel „Beispiel~\theexmp“ |
| Überschriften | `sectsty`, `\allsectionsfont{\sffamily}` |
| Kopf/Fuß | `fancyhdr`, `\pagestyle{fancy}`, `\headheight 14.5pt`, `\sectionmark` → `\markright{\thesection.\ #1}`, Kopf `[RO,LE]` Seitenzahl, `[LO]` `\rightmark`, `[RE]` `\leftmark`, Linie 0.4pt; `plain`-Stil nur Seitenzahl |
| Listen | `\Nospacing`, `\noitemsep`, `\doitemsep` (Umdefinition von itemize/enumerate/description) |
| Bildgrößen | Längen `\OneFig` … `\FourFig` = (`\textwidth`−10mm)/n |
| Listings | `listings`, `caption`, `csquotes`, `amsmath`, `amssymb`, `float`; Farben `dkgreen`, `dkblue`, `dkyellow`; `\lstset{language=C++, frame=single, numbers=left, …}`; `\DeclareCaptionFormat{listing}`, `\captionsetup[lstlisting]{…}` |
| Links | `hyperref` (zuletzt) |

Dokument:
```latex
\begin{document}

\pagenumbering{gobble}                ← nur wenn Seitenzahlen aus (gefolgt von Leerzeile)

<Titelseite>                          ← nur wenn coverPage
\newpage

\thispagestyle{empty}
\tableofcontents
\newpage

\setcounter{page}{1}

<body><bibliography>\end{document}
```

### 5.1 Titelseite (`buildTitlePage`)
- `titlepage`-Umgebung, oben eine Tabelle `p{8.0cm} p{8.0cm}`: links das Logo, rechts `\parbox` mit `{\large Fachbereich}` und `{\large Abteilung}`, darunter `\hline`.
- Logo: `\includegraphics[width=6.0cm,height=3.0cm,keepaspectratio]{img/<datei>}` für das Bild, dessen Label exakt dem Logo-Label entspricht; sonst `\mbox{}`. Das Logo-Label wird beim Setzen bereinigt (Trim, führende `\` entfernt).
- Zentriert: `\LARGE{\textsc{ %` + Titel (Formalitäten-Titel, sonst Wurzeltitel), `\LARGE{\textsc{%` + `{Art der Arbeit} % ODER: Projektarbeit`, „Vorgelegt von“ + je Autor eine Zeile, `Ort, \today`, „Betreut von\\ “ + Betreuer durch ` \\ ` getrennt.
- Abstände: `\vspace{-0.5cm}`, `\hspace{-2.0cm}`, `\vspace{2.5cm}`, `\vspace{2cm}`, `\vspace{1cm}`.
- Alle Textfelder der Titelseite gehen durch `escapeLatex`. Die Tabulatoren (`\t`) und Leerzeichen im Wortlaut gehören zur Ausgabe.

### 5.2 Literaturverzeichnis (`buildBibliography`, beide Vorlagen)
Nur wenn mindestens eine brauchbare Quelle existiert:
```latex

\ifdefined\phantomsection\phantomsection\fi
\addcontentsline{toc}{section}{\refname}
\bibliographystyle{plain}
\bibliography{references}

```
Es wird **jede** brauchbare Quelle in die `.bib` geschrieben, im PDF erscheinen aber nur zitierte (Standardverhalten von BibTeX).

## 6. Hilfsfunktionen

### 6.1 `escapeLatex` (Titelseite, Autoren, Standard-Titel)
Zeichenweise, jede Ersetzung genau einmal:
`\`→`\textbackslash{}`, `&`→`\&`, `%`→`\%`, `$`→`\$`, `#`→`\#`, `_`→`\_`, `{`→`\{`, `}`→`\}`, `~`→`\textasciitilde{}`, `^`→`\textasciicircum{}`. `null` → leer.

### 6.2 Seitenformat
- Breite in mm: `mm` = Wert, `cm` = ×10, `inch`/`in` = ×25,4 (Einheit case-insensitiv).
- A4, wenn |Breite − 210 mm| < 0,5.
- `paperOptions`: A4 → `a4paper`; sonst `paperwidth=%.1fmm, paperheight=%.1fmm` mit Höhe = Breite·√2, formatiert mit `Locale.ROOT` (Punkt als Dezimaltrenner, Java-Rundung HALF_UP).
- Testfälle für Rust: 148 mm → `paperwidth=148.0mm, paperheight=209.3mm`; 8 inch → `203.2mm`/`287.4mm`; 21 cm → A4.

## 7. BibTeX-Erzeugung (`BibtexWriter`)

### 7.1 Auswahl
`usable()`: nur Einträge mit gültigem Schlüssel (`[A-Za-z0-9][A-Za-z0-9_:.\-]*`), Duplikate (ohne Groß-/Kleinschreibung) werden verworfen, erste gewinnt. Reihenfolge = Reihenfolge in der Quellenliste.

### 7.2 Quellenarten

| Typ (Enum) | Anzeige | BibTeX-Typ | Felder | Pflicht | URL als `howpublished` |
|---|---|---|---|---|---|
| BOOK | Buch | `book` | AUTHOR, TITLE, EDITION, PUBLISHER, ADDRESS, YEAR, ISBN, URL | AUTHOR, TITLE, PUBLISHER, YEAR | nein |
| CHAPTER | Buchkapitel | `incollection` | AUTHOR, TITLE, BOOKTITLE, EDITOR, PUBLISHER, ADDRESS, PAGES, YEAR, URL | AUTHOR, TITLE, BOOKTITLE, PUBLISHER, YEAR | nein |
| ARTICLE | Zeitschriftenartikel | `article` | AUTHOR, TITLE, JOURNAL, VOLUME, NUMBER, PAGES, YEAR, DOI, URL | AUTHOR, TITLE, JOURNAL, YEAR | nein |
| CONFERENCE | Konferenzbeitrag | `inproceedings` | AUTHOR, TITLE, BOOKTITLE, PAGES, PUBLISHER, ADDRESS, YEAR, DOI, URL | AUTHOR, TITLE, BOOKTITLE, YEAR | nein |
| WEBSITE | Internetseite | `misc` | AUTHOR, TITLE, YEAR, URL, ACCESSED | TITLE, URL, ACCESSED | ja |
| SOFTWARE | Software / Dokumentation | `misc` | AUTHOR, TITLE, YEAR, URL, ACCESSED, NOTE | TITLE, URL, ACCESSED | ja |
| THESIS | Abschlussarbeit | `mastersthesis` / `phdthesis` | AUTHOR, TITLE, THESIS_KIND, SCHOOL, ADDRESS, YEAR, URL | AUTHOR, TITLE, SCHOOL, YEAR | nein |
| REPORT | Bericht / Whitepaper | `techreport` | AUTHOR, TITLE, INSTITUTION, NUMBER, ADDRESS, YEAR, URL | AUTHOR, TITLE, INSTITUTION, YEAR | nein |
| MISC | Sonstiges | `misc` | AUTHOR, TITLE, YEAR, URL, ACCESSED, NOTE | TITLE | ja |

### 7.3 Feldregeln
- Felder werden in **Enum-Reihenfolge von `SourceField`** ausgegeben (AUTHOR, EDITOR, TITLE, BOOKTITLE, JOURNAL, THESIS_KIND, SCHOOL, INSTITUTION, EDITION, PUBLISHER, ADDRESS, VOLUME, NUMBER, PAGES, YEAR, ISBN, DOI, URL, ACCESSED, NOTE), nur Felder des Typs, nur nicht leere (nach `strip`).
- `author`/`editor`: eine Person pro Zeile, mit ` and ` verbunden. „Vorname Nachname“ wird zu „Nachname, Vorname“ (letztes Leerzeichen), Namen mit Komma bleiben, `{…}`-Namen bleiben roh. Organisation (nur Autor): jede Zeile `{…}`.
- `url`: alle Whitespaces entfernt; bei `howpublished`-Typen `howpublished = {\url{…}}`, sonst `url = {…}` (nicht escaped).
- `doi`: Präfix `http(s)://(dx.)doi.org/` entfernt (nicht escaped).
- `pages`: escaped, Ziffer–Bindestrich/Halbgeviert/Geviert–Ziffer → `--`. **Regex mit Lookbehind/Lookahead**, in Rust nicht mit dem `regex`-Crate möglich (manuell oder `fancy-regex`).
- THESIS: `type` = Art der Arbeit, außer bei Dissertation (`diss`, `phd`, `promotion` im Text, case-insensitiv) → BibTeX-Typ `phdthesis` und kein `type`.
- `ACCESSED` → „Abgerufen am: <wert>“, `NOTE` → Wert; beide zusammen als `note = {a; b}`.
- Alle übrigen Werte: `escape()` – wie `escapeLatex`, aber `{`/`}` bleiben erhalten, **wenn die Klammern im Wert balanciert sind**, und Zeilenumbrüche werden zu Leerzeichen; `~` und `^` werden **nicht** ersetzt.
- Layout: `@typ{key,` dann je Feld zwei Leerzeichen, Feldname linksbündig auf die Länge des längsten Feldnamens aufgefüllt, ` = `, Wert, Komma außer beim letzten; `}` + `\n`. Einträge durch eine Leerzeile getrennt.

### 7.4 Schlüsselvorschlag (`SourceEntry.suggestKey`)
- Jahr = erste vierstellige Zahl im Jahresfeld.
- Bei `howpublished`-Typen: Titel in CamelCase (max. 2 Wörter), sonst Autor+Jahr.
- Sonst: Nachname des ersten Autors (Text vor Komma bzw. nach letztem Leerzeichen; bei Organisation CamelCase aus 2 Wörtern) + Jahr; ohne Autor Titel-CamelCase + Jahr.
- ASCII-Faltung: `ß`→`ss`, NFD + Entfernen der Kombinationszeichen, dann nur `[A-Za-z0-9]`. In Rust: `unicode-normalization`.
- Leer → `Quelle`. Eindeutigkeit stellt das UI über `uniqueKey(...)` her.

## 8. Bilderordner (`ImageLibrary`)

- Ordner `img/` neben der JAR (bzw. Arbeitsverzeichnis), Metadaten in `img/figures.properties` (Java-Properties-Format, UTF-8, mit Kommentarzeile „TeXlinr - Angaben zu den Abbildungen …“ und Zeitstempel).
- Schlüssel je Datei: `<dateiname>.placement` (Enum-Name), `.width` (Zahl), `.caption`, `.label`.
- Eingelesen werden nur PNG/JPG/JPEG/PDF; Sortierung case-insensitiv nach Dateiname (`TreeMap(CASE_INSENSITIVE_ORDER)`).
- Neue Dateien ohne oder mit doppeltem Label bekommen `fig:<slug>` (`_2`, `_3` …) und lösen ein Speichern aus.
- Beim Export werden alle Bilder nach `<ziel>/img/` kopiert (Attribute inkl. mtime werden mitkopiert, nur bei Abweichung von Größe/mtime).
- Format-Hinweis: GIF/BMP werden beim Import via `ImageIO` zu PNG. In Rust: `image`-Crate.

## 9. Projektdateiformate (für die Kompatibilität)

### 9.1 XML (`XMLParser`, Java DOM + Transformer, Einrückung)
```xml
<?xml version="1.0" encoding="UTF-8" standalone="no"?>
<outline>
    <head title="…"><ColumnHeader type="CHECKBOX|TEXTFIELD">Titel</ColumnHeader>…</head>
    <formalities mode="STANDARD|EXPERT" coverPage="true" pageWidth="210" pageUnit="mm"
                 pageBreakMode="AUTOMATIC|BEFORE_EACH_SECTION|MANUAL" showPageNumbers="true" logo="fig:logo">
        <fachbereich/><abteilung/><titel/><artDerArbeit/><ort/><autor/>…<betreuer/>…
    </formalities>
    <sources>
        <source key="…" type="BOOK|…" corporate="false"><field name="AUTHOR">…</field>…</source>
    </sources>
    <node title="<Wurzeltitel>">
        <column columnTitle="…" columnType="…" columnValue="…"/>…   ← je Spalte
        <content>…</content>
        <node …>…</node>
    </node>
</outline>
```
Schreiben: Der Java-Transformer gibt Attribute **alphabetisch sortiert** aus (z. B. `coverPage logo mode pageBreakMode …`), Einrückung 4 Leerzeichen, leere Elemente als `<content/>`. Für byte-gleiche Ausgabe muss der Rust-Writer das nachbilden.
Lesen: fehlende `formalities` → Standardwerte; fehlende Attribute → Standardwerte; unbekannte Enum-Namen → Fallback (Mode STANDARD, Quelle MISC, Umbruch AUTOMATIC). Spaltentyp fehlt → TEXTFIELD; unbekannter Spaltentyp → **Exception** (`valueOf`).

### 9.2 JSON (`JSONParser`, handgeschrieben)
Schlüsselreihenfolge: `header`, `headerColumns` (nur Titel), `formalities` {mode, coverPage, pageWidth, pageUnit, pageBreakMode, showPageNumbers, logo, fachbereich, abteilung, titel, artDerArbeit, ort, autoren[], betreuer[]}, `sources` [{key, type, corporate, fields{FELD: wert}}], danach **Wurzelknoten direkt im Hauptobjekt**: `title`, `content`, `columns` [{columnTitle, columnType, columnValue (immer String)}], `children` [rekursiv]. Der Import bricht nach dem Wurzelknoten ab. Die Formatierung (Leerzeichen um `:`, Einrückung) ist eigen; `serde_json` kann alles lesen, für byte-gleiches Schreiben braucht es einen eigenen Formatter (oder man verzichtet bewusst darauf, siehe Plan).

### 9.3 Zwischenablage (`ClipboardXML`)
Wie XML, Wurzel-Tag `<clip>`, `head` mit Spalten, dann ein oder mehrere `<node>`, ohne XML-Deklaration.

## 10. PDF-Kompilierung (`LatexCompiler`)

| Aspekt | Verhalten |
|---|---|
| Engines | `PDFLATEX` (Standard, fest verdrahtet), `XELATEX`, `LUALATEX` vorhanden, aber im UI nicht wählbar |
| Erkennung | `<programm> --version` mit Exit-Code 0, Timeout 15 s |
| Primärweg | `latexmk -pdf -interaction=nonstopmode -halt-on-error -file-line-error -synctex=1 main.tex` |
| Fallback | `pdflatex` (gleiche Flags) → `biber main` wenn `.bcf` existiert und biber vorhanden, sonst `bibtex main` wenn `.aux` `\bibdata` enthält → `pdflatex` → `pdflatex` |
| Keine TeX-Installation | Fehlermeldung „Keine TeX-Installation gefunden (weder latexmk noch pdflatex) …“ |
| Arbeitsverzeichnis | Ordner der `.tex`-Datei |
| Zeitlimit | 180 s pro Prozess, danach werden Prozess **und alle Nachfahren** beendet |
| Ein-/Ausgabe | stdin sofort geschlossen (EOF statt Warten), stdout+stderr zusammengeführt, UTF-8 gelesen |
| Präambel-Marker | `main.texlinr-preamble` speichert alles vor `\begin{document}`; bei Änderung werden Hilfsdateien gelöscht |
| Hilfsdateien | `.aux .toc .out .lof .lot .log .fls .fdb_latexmk .synctex.gz .bbl .blg .bcf .run.xml .pdf .xdv` |
| Retry | schlägt der Build fehl und wurde vorher nicht bereinigt → bereinigen und einmal wiederholen |
| Erfolg | Exit 0 **und** PDF existiert; dann Marker schreiben, sonst Marker löschen |
| Fehlerauswertung | Zeilen, die mit `!` beginnen oder `datei.(tex|sty|cls|bib|bbl):zeile:` enthalten, max. 15, ohne Duplikate |
| macOS-PATH | ergänzt `/Library/TeX/texbin`, `/opt/homebrew/bin`, `/usr/local/bin` (GUI-Apps erben den Shell-PATH nicht) |
| Shell-Escape | **nicht** verwendet |
| Build-Verzeichnis | `Files.createTempDirectory("texlinr-build")`, beim Beenden gelöscht; Dateiname fest `main.tex` |

## 11. PDF-Vorschau
PDFBox rendert Seiten zu Bitmaps (Swing). In Tauri wird die Vorschau im WebView gerendert; empfohlen ist **pdf.js** im Frontend (siehe `FEATURE_MAPPING.md`). Die Bedienung (Zoomstufen, Fit-to-width, Scrollposition halten, kein Flackern) muss nachgebaut werden. SyncTeX wird zwar erzeugt (`-synctex=1`), aber von der Java-App **nicht genutzt**.

## 12. Abdeckung der im Masterprompt genannten LaTeX-Aspekte

| Aspekt | Im Java-Generator vorhanden? |
|---|---|
| Dokumentklassen | ja: `article` (Standard ohne Option bzw. `a4paper`; Experte `12pt`) |
| Präambeln | ja, zwei feste Präambeln |
| Pakete | ja, siehe Kap. 4/5 |
| Formatierungen | ja (sectsty serifenlose Überschriften, Listen-Spacing, listings-Stil) |
| Schriftarten | nur indirekt: Standard CM/OT1, Experte CM mit T1 (cm-super/EC) |
| Seitenränder | Standard: article-Default (A4) bzw. geometry ohne Rand; Experte `margin=2.5cm` |
| Kopf-/Fußzeilen | nur Experte (fancyhdr) |
| Inhaltsverzeichnis | nur Experte mit Titelseite |
| Abbildungs-/Tabellenverzeichnis | **nein** (nur manuell im Notiztext möglich) |
| Literaturverzeichnis / Quellenangaben | ja, BibTeX `plain`, über `\cite:` |
| Fußnoten | **nein** (nur manuell, `\footnote` im Text) |
| Kapitelstrukturen | `\section`–`\subsubsection`, kein `\chapter` |
| Sonderzeichen | `escapeLatex` für Metadaten; Notizen roh; Titel roh |
| Bilder | ja, `figure` über `\fig:` |
| Tabellen | **nein** als Funktion (nur manuell, z. B. im Beispielprojekt) |

## 13. Tectonic – Einschätzung (zu verifizieren in Phase D, nicht ersetzen ohne Test)

| Prüfpunkt | Einschätzung für die beiden TeXlinr-Vorlagen |
|---|---|
| Engine | Tectonic basiert auf **XeTeX**. Die Java-App nutzt **pdfLaTeX**. Damit ändern sich Schriften (Latin Modern OpenType statt CM Type 1) und minimal Laufweiten/Umbrüche → **kein pixelgleiches PDF** zu erwarten. |
| `inputenc`/`fontenc[T1]` | unter XeTeX funktionsfähig, aber nicht vorgesehen (Warnungen, ggf. andere Glyphen). Die Experten-Präambel müsste für exakte Gleichheit nicht geändert werden, liefert aber andere Schrift. |
| Pakete | alle verwendeten Pakete (`mdframed`/TikZ, `eso-pic`, `sectsty`, `fancyhdr`, `listings`, `caption`, `csquotes`, `hyperref`, `babel-german`) sind in TeX-Live-basierten Bundles enthalten; Tectonic lädt sie bei der ersten Nutzung **aus dem Internet** nach und cached sie. Offline-Erstnutzung ist ein Risiko. |
| Bibliografie | Tectonic führt BibTeX selbst aus (eingebaut). `biber` ist nicht enthalten, wird von TeXlinr aber auch nicht benötigt (klassisches BibTeX). |
| Eigene Klassen | TeXlinr nutzt keine eigenen `.cls`/`.sty`. |
| Externe Ressourcen | nur `img/…` relativ zum Arbeitsverzeichnis – unkritisch. |
| Shell-Escape | nicht benötigt. |
| Bildverarbeitung | PNG/JPG/PDF über `graphicx` – bei XeTeX unkritisch. |
| Integration in Rust | als Crate (`tectonic`) mit großem Abhängigkeitsbaum (C-Bibliotheken: harfbuzz, ICU, freetype, graphite …), erschwert Cross-Builds für Windows/macOS, oder als separates Binary (sidecar). |
| Fazit | **Phase D: Kompilierung zuerst exakt wie bisher über latexmk/pdflatex.** Tectonic als optionale zweite Engine erst nach einem Vergleichstest beider Vorlagen mit dem Beispielprojekt (Text-Diff der Seiteninhalte + visueller Diff). |
