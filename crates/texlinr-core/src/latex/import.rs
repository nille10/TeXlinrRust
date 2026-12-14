//! Import einer `.tex`-Datei: die Umkehrung von [`super::generator`].
//!
//! Aus `\part`, `\chapter`, `\section`, `\subsection` und `\subsubsection` wird die Gliederung,
//! der Text dazwischen wird unverändert zum Inhalt der Einträge. Die Präambel (Dokumentklasse,
//! Pakete, `\lstset`, Seitenränder, Theorem-Stile …) wird nicht übernommen, denn die Vorlage
//! erzeugt TeXlinr selbst. Übernommen werden nur:
//!
//! * `\title`, `\author`, `\date` und gängige Befehle für Betreuer, Ort, Fachbereich usw. in die
//!   Formalitäten, ebenso die Angaben einer Titelseite, die TeXlinr selbst erzeugt hat;
//! * eigene Befehle und Umgebungen (`\newcommand`, `\newtheorem`, `\DeclareMathOperator`, …),
//!   soweit der Text sie benutzt. Sie stehen am Anfang des ersten Eintrags, weil TeXlinr keine
//!   eigene Präambel kennt; dort wirken sie für das ganze Dokument.
//!
//! Was TeXlinr selbst erzeugt (`\maketitle`, `\tableofcontents`, Seitenumbrüche um die Titelei,
//! `\bibliography`), fällt weg. Bilder (`figure` mit genau einem `\includegraphics`) werden zu
//! Einträgen der Bildbibliothek und im Text zu `\fig:label`.
//!
//! Der Import bricht nie ab: Was sich nicht sicher zuordnen lässt (unvollständige Klammern,
//! kaputte Formeln, unbekannte Umgebungen), bleibt Zeichen für Zeichen im Text stehen.

use std::path::PathBuf;

use crate::images::{can_import, sanitize_base_name, suggest_label};
use crate::java;
use crate::latex::generator::OWN_PREAMBLE_MARKER;
use crate::model::images::{extension_of, strip_extension};
use crate::model::{
    ImageMeta, ImagePlacement, LatexExportMode, LatexMetadata, OutlineNode, PageBreakMode, Project,
    MAX_LEVEL,
};

/// Ein Bild, auf das die `.tex`-Datei verweist.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ImportedImage {
    /// Angaben für die Bildbibliothek; `file_name` ist der Name im Bilderordner des Projekts.
    pub meta: ImageMeta,
    /// Pfad, wie er in `\includegraphics` stand.
    pub written: String,
    /// Gefundene Datei, falls es sie gibt.
    pub source: Option<PathBuf>,
}

/// Ergebnis von [`import`].
#[derive(Debug, Clone)]
pub struct TexImport {
    pub project: Project,
    pub images: Vec<ImportedImage>,
    pub warnings: Vec<String>,
}

/// Liest eine `.tex`-Datei.
///
/// `fallback_title` wird Titel des Projekts, wenn das Dokument kein `\title` hat.
/// `find_image` sucht zu einem Pfad aus `\includegraphics` die Datei (auch ohne Endung).
pub fn import(
    text: &str,
    fallback_title: &str,
    find_image: &dyn Fn(&str) -> Option<PathBuf>,
) -> TexImport {
    let text = text.trim_start_matches('\u{feff}').replace("\r\n", "\n");
    let mut im = Importer {
        find_image,
        meta: Meta::default(),
        images: Vec::new(),
        figure_images: Vec::new(),
        renames: Vec::new(),
        warnings: Vec::new(),
        gobble: false,
        list_of_figures: false,
        app_titlepage: false,
        dropped_bibliography: false,
    };

    let (preamble, body) = split_document(&text);
    let pre = preamble.map(|p| im.preamble(p)).unwrap_or_default();
    let parsed = im.body(body);

    let mut project = Project::new(fallback_title);
    let mode = if im.app_titlepage || pre.expert_template {
        LatexExportMode::Expert
    } else {
        LatexExportMode::Standard
    };
    let s = &mut project.formalities;
    s.mode = mode;
    s.cover_page = im.app_titlepage || mode == LatexExportMode::Standard;
    s.show_page_numbers = !im.gobble;
    s.list_of_figures = im.list_of_figures;
    if let Some(width) = pre.page_width_mm {
        s.page_width = width;
        s.page_unit = "mm".into();
    }
    let m = &mut s.metadata;
    im.meta.apply(m);
    if let Some(label) = im.meta.logo_label.take() {
        s.logo_label = label;
    }
    if !java::is_blank(&m.titel) {
        project.root.title = m.titel.clone();
    }

    let Parsed {
        pre: intro,
        sections,
        trailing,
    } = parsed;
    if !java::is_blank(&trailing) {
        im.warnings.push(
            "Text nach \\end{document} wird von LaTeX ignoriert und wurde nicht übernommen.".into(),
        );
    }

    let (mut nodes, page_breaks) = build_tree(intro, sections, &mut im.warnings);
    if page_breaks {
        project.formalities.page_break_mode = PageBreakMode::BeforeEachSection;
    }

    // Eigene Präambel: Pakete, die die Vorlage nicht lädt, eigene Befehle und Umgebungen.
    let all_text = collect_text(&nodes);
    let (own, kept, skipped) = own_preamble(&pre, mode, &all_text);
    project.formalities.preamble = own;

    // Umbenannte Bild-Labels auch in Verweisen ändern.
    if !im.renames.is_empty() {
        for n in nodes.iter_mut() {
            rename_refs(n, &im.renames);
        }
    }

    if !kept.is_empty() {
        im.warnings.push(format!(
            "In „Eigene Präambel“ (Formalitäten) übernommen: {}.",
            kept.join(", ")
        ));
    }
    if !skipped.is_empty() {
        im.warnings.push(format!(
            "Nicht übernommen, weil sie nur das Aussehen bestimmen oder die Vorlage sie schon \
             lädt: {}.",
            skipped.join(", ")
        ));
    }
    if im.dropped_bibliography {
        im.warnings.push(
            "\\bibliography wurde entfernt: TeXlinr erzeugt das Literaturverzeichnis aus den \
             Quellen des Projekts. Die Einträge der .bib-Datei bitte unter „Quellen“ anlegen."
                .into(),
        );
    }
    for image in &im.images {
        if image.source.is_none() {
            im.warnings.push(format!(
                "Bild „{}“ nicht gefunden. Bitte unter „Bilder“ als „{}“ hinzufügen.",
                image.written, image.meta.file_name
            ));
        }
    }

    project.root.children = nodes;
    project.images = im.images.iter().map(|i| i.meta.clone()).collect();
    project.renumber();
    TexImport {
        project,
        images: im.images,
        warnings: im.warnings,
    }
}

// ── Präambel ────────────────────────────────────────────────────────────────

#[derive(Default)]
struct Preamble {
    /// Was für die eigene Präambel in Frage kommt, in der Reihenfolge des Dokuments.
    items: Vec<Item>,
    page_width_mm: Option<i32>,
    /// Die Präambel der benutzerdefinierten TeXlinr-Vorlage.
    expert_template: bool,
    /// Eigene Präambel eines von TeXlinr exportierten Dokuments (nach der Markierung).
    own: Option<String>,
}

enum Item {
    Package {
        options: Option<String>,
        names: Vec<String>,
    },
    Definition(Definition),
    /// Ein Befehl, den der Text braucht (z. B. `\usetikzlibrary`), wörtlich.
    Line(String),
}

#[derive(Debug, Clone)]
struct Definition {
    /// `\name` bei Befehlen, `name` bei Umgebungen.
    name: String,
    environment: bool,
    /// `\renewcommand` u. Ä.: nur übernehmen, wenn der Text den Befehl benutzt (sonst ist es
    /// meist Stil wie `\familydefault`).
    renew: bool,
    source: String,
}

/// Pakete, die nur das Aussehen bestimmen; die Vorlage von TeXlinr legt das selbst fest.
const STYLE_PACKAGES: [&str; 19] = [
    "geometry",
    "inputenc",
    "fontenc",
    "lmodern",
    "microtype",
    "parskip",
    "babel",
    "setspace",
    "fancyhdr",
    "titlesec",
    "sectsty",
    "typearea",
    "scrlayer-scrpage",
    "fontspec",
    "times",
    "mathptmx",
    "helvet",
    "palatino",
    "lastpage",
];

/// Pakete der Standard-Vorlage.
const STANDARD_PACKAGES: [&str; 8] = [
    "babel", "parskip", "graphicx", "float", "listings", "amsmath", "amssymb", "geometry",
];

/// Zusätzliche Pakete der benutzerdefinierten Vorlage.
const EXPERT_PACKAGES: [&str; 12] = [
    "inputenc", "fontenc", "xcolor", "calc", "eso-pic", "etoolbox", "mdframed", "sectsty",
    "fancyhdr", "caption", "csquotes", "hyperref",
];

/// Präambel-Befehle, die der Text braucht und die deshalb wörtlich übernommen werden.
const KEPT_COMMANDS: [(&str, &str); 16] = [
    // Aussehen von Codeblöcken: sichtbarer Teil des Inhalts, deshalb übernommen.
    ("lstset", "m"),
    ("lstdefinestyle", "mm"),
    ("lstdefinelanguage", "omom"),
    ("definecolor", "mmm"),
    ("colorlet", "mm"),
    ("usetikzlibrary", "m"),
    ("usepgfplotslibrary", "m"),
    ("pgfplotsset", "m"),
    ("tcbuselibrary", "m"),
    ("theoremstyle", "m"),
    ("newcolumntype", "mom"),
    ("DeclarePairedDelimiter", "cmm"),
    ("newcounter", "mo"),
    ("numberwithin", "omm"),
    ("newlength", "c"),
    ("newif", "c"),
];

// ── Text ────────────────────────────────────────────────────────────────────

struct Parsed {
    pre: String,
    sections: Vec<Flat>,
    trailing: String,
}

/// Ein Abschnitt in Dokument-Reihenfolge, noch ohne Verschachtelung.
struct Flat {
    rank: u8,
    title: String,
    /// Die Überschrift, wie sie im Text stand (für Ebenen, die kein Eintrag werden).
    raw: String,
    content: String,
}

/// Formalitäten, wie sie im Dokument gefunden wurden.
#[derive(Default)]
struct Meta {
    title: Option<String>,
    authors: Vec<String>,
    date: Option<String>,
    betreuer: Vec<String>,
    ort: Option<String>,
    fachbereich: Option<String>,
    abteilung: Option<String>,
    art: Option<String>,
    logo_label: Option<String>,
}

impl Meta {
    fn apply(&self, m: &mut LatexMetadata) {
        if let Some(t) = &self.title {
            m.titel = t.clone();
        }
        if !self.authors.is_empty() {
            m.autoren = self.authors.clone();
        }
        if let Some(d) = &self.date {
            m.datum = d.clone();
        }
        if !self.betreuer.is_empty() {
            m.betreuer = self.betreuer.clone();
        }
        if let Some(v) = &self.ort {
            m.ort = v.clone();
        }
        if let Some(v) = &self.fachbereich {
            m.fachbereich = v.clone();
        }
        if let Some(v) = &self.abteilung {
            m.abteilung = v.clone();
        }
        if let Some(v) = &self.art {
            m.art_der_arbeit = v.clone();
        }
    }
}

struct Importer<'a> {
    find_image: &'a dyn Fn(&str) -> Option<PathBuf>,
    meta: Meta,
    images: Vec<ImportedImage>,
    /// Bilder, die schon als eigene Abbildung übernommen wurden (Index in `images`).
    figure_images: Vec<usize>,
    /// Geänderte Labels (alt, neu).
    renames: Vec<(String, String)>,
    warnings: Vec<String>,
    gobble: bool,
    /// `\listoffigures` stand im Text.
    list_of_figures: bool,
    app_titlepage: bool,
    dropped_bibliography: bool,
}

const HEADINGS: [(&str, u8); 5] = [
    ("part", 0),
    ("chapter", 1),
    ("section", 2),
    ("subsection", 3),
    ("subsubsection", 4),
];

/// Umgebungen, deren Inhalt nicht als LaTeX gelesen wird.
const VERBATIM: [&str; 9] = [
    "verbatim",
    "verbatim*",
    "Verbatim",
    "lstlisting",
    "minted",
    "comment",
    "filecontents",
    "filecontents*",
    "BVerbatim",
];

/// Befehle, deren Ausgabe TeXlinr selbst erzeugt.
const GENERATED: [&str; 4] = [
    "maketitle",
    "tableofcontents",
    "listoffigures",
    "listoftables",
];

const PAGE_BREAKS: [&str; 3] = ["newpage", "clearpage", "cleardoublepage"];

const PHANTOM: &str = "\\ifdefined\\phantomsection\\phantomsection\\fi";
const TOC_BIB: &str = "\\addcontentsline{toc}{section}{\\refname}";

impl Importer<'_> {
    fn preamble(&mut self, p: &str) -> Preamble {
        let mut out = Preamble {
            expert_template: p.contains("\\BackgroundWave"),
            ..Default::default()
        };
        // Von TeXlinr selbst geschrieben: Die Pakete gehören zur Vorlage.
        let app_template =
            out.expert_template || p.contains("{listings} % Codeblöcke (lstlisting)");
        // Was der Nutzer in TeXlinr selbst eingetragen hat, steht hinter der Markierung.
        let p = match p.find(OWN_PREAMBLE_MARKER) {
            Some(pos) => {
                let own = &p[pos + OWN_PREAMBLE_MARKER.len()..];
                out.own = Some(own.trim_matches('\n').trim_end().to_string());
                &p[..pos]
            }
            None => p,
        };
        let b = p.as_bytes();
        let mut i = 0;
        let mut depth = 0usize;
        while i < b.len() {
            match b[i] {
                b'%' => i = comment_end(b, i),
                b'{' => {
                    depth += 1;
                    i += 1;
                }
                b'}' => {
                    depth = depth.saturating_sub(1);
                    i += 1;
                }
                b'\\' => {
                    let (name, end) = read_cs(p, i);
                    if depth > 0 {
                        i = end;
                        continue;
                    }
                    if let Some((def, next)) = self.definition(p, i, name, end) {
                        out.items.push(Item::Definition(def));
                        i = next;
                    } else if let Some(next) = self.metadata(p, name, end) {
                        i = next;
                    } else if name == "usepackage" || name == "RequirePackage" {
                        match parse_args(p, end, "om") {
                            Some((args, next)) => {
                                if let Some(w) = paper_width(args[0].unwrap_or("")) {
                                    out.page_width_mm = Some(w);
                                }
                                let names = strip_comments(args[1].unwrap_or(""))
                                    .split(',')
                                    .map(|n| n.trim().to_string())
                                    .filter(|n| !n.is_empty())
                                    .collect();
                                out.items.push(Item::Package {
                                    options: args[0].map(collapse_ws),
                                    names,
                                });
                                i = next;
                            }
                            None => i = end,
                        }
                    } else if name == "documentclass" || name == "geometry" {
                        match parse_args(p, end, if name == "geometry" { "m" } else { "om" }) {
                            Some((args, next)) => {
                                if let Some(w) = paper_width(args[0].unwrap_or("")) {
                                    out.page_width_mm = Some(w);
                                }
                                i = next;
                            }
                            None => i = end,
                        }
                    } else if let Some((_, spec)) = KEPT_COMMANDS.iter().find(|(c, _)| *c == name) {
                        match parse_args(p, end, spec) {
                            Some((_, next)) => {
                                out.items.push(Item::Line(p[i..next].to_string()));
                                i = next;
                            }
                            None => i = end,
                        }
                    } else {
                        i = end;
                    }
                }
                _ => i += 1,
            }
        }
        if app_template {
            // Die Vorlage bringt ihre Pakete und Befehle selbst mit.
            out.items.clear();
        }
        out
    }

    /// Eigene Befehle und Umgebungen.
    fn definition(
        &mut self,
        p: &str,
        start: usize,
        name: &str,
        end: usize,
    ) -> Option<(Definition, usize)> {
        let spec = match name {
            "newcommand" | "renewcommand" | "providecommand" | "DeclareRobustCommand" => "scoom",
            "DeclareMathOperator" => "scm",
            "newtheorem" => "smomo",
            "newenvironment" | "renewenvironment" => "smoomm",
            "def" | "gdef" | "edef" | "xdef" => "cpm",
            "let" => "c=t",
            "NewDocumentCommand" | "RenewDocumentCommand" | "ProvideDocumentCommand" => "cmm",
            "NewDocumentEnvironment" => "mmmm",
            _ => return None,
        };
        let (args, next) = parse_args(p, end, spec)?;
        let (def_name, environment) = match spec {
            "smomo" | "smoomm" | "mmmm" => {
                let idx = spec.find('m').unwrap();
                (args[idx]?.trim().to_string(), true)
            }
            _ => {
                let idx = spec.find('c').unwrap();
                (cs_name(args[idx]?)?, false)
            }
        };
        let def = Definition {
            name: def_name,
            environment,
            renew: name.starts_with("renew") || name.starts_with("Renew"),
            source: p[start..next].to_string(),
        };
        Some((def, next))
    }

    /// `\title`, `\author`, `\date` und ähnliche Angaben. Liefert das Ende des Befehls.
    fn metadata(&mut self, p: &str, name: &str, end: usize) -> Option<usize> {
        enum Target {
            Title,
            Author,
            Date,
            Betreuer,
            Ort,
            Fachbereich,
            Abteilung,
            Art,
            Ignored,
        }
        let target = match name {
            "title" => Target::Title,
            "author" => Target::Author,
            "date" => Target::Date,
            "betreuer" | "supervisor" | "advisor" | "referee" | "gutachter" | "erstgutachter"
            | "zweitgutachter" | "pruefer" | "erstpruefer" | "zweitpruefer" | "examiner" => {
                Target::Betreuer
            }
            "ort" | "place" | "location" | "city" => Target::Ort,
            "fachbereich" | "faculty" | "fakultaet" => Target::Fachbereich,
            "abteilung" | "department" | "institute" | "institut" => Target::Abteilung,
            "subject" | "artderarbeit" | "arbeit" | "thesistype" => Target::Art,
            "subtitle" | "publishers" | "titlehead" | "dedication" | "uppertitleback"
            | "lowertitleback" | "extratitle" => Target::Ignored,
            _ => return None,
        };
        let (args, next) = parse_args(p, end, "om")?;
        let raw = args[1].unwrap_or("");
        match target {
            Target::Title => self.meta.title = Some(plain(raw)),
            Target::Author => self.meta.authors = split_people(raw),
            Target::Date => {
                let d = plain(raw);
                // Leer heißt in TeXlinr „heute“ (\today).
                self.meta.date = Some(d);
            }
            Target::Betreuer => self.meta.betreuer.extend(split_people(raw)),
            Target::Ort => self.meta.ort = Some(plain(raw)),
            Target::Fachbereich => self.meta.fachbereich = Some(plain(raw)),
            Target::Abteilung => self.meta.abteilung = Some(plain(raw)),
            Target::Art => self.meta.art = Some(plain(raw)),
            Target::Ignored => {
                let text = plain(raw);
                if !text.is_empty() {
                    self.warnings.push(format!(
                        "\\{name}{{{text}}} hat in TeXlinr kein Feld und wurde nicht übernommen."
                    ));
                }
            }
        }
        Some(next)
    }

    fn body(&mut self, body: &str) -> Parsed {
        let b = body.as_bytes();
        let mut pre = String::new();
        let mut sections: Vec<Flat> = Vec::new();
        let mut copy_from = 0usize;
        let mut i = 0usize;
        let mut depth = 0usize;
        let mut trailing = String::new();

        macro_rules! out {
            () => {
                match sections.last_mut() {
                    Some(s) => &mut s.content,
                    None => &mut pre,
                }
            };
        }

        while i < b.len() {
            match b[i] {
                b'%' => {
                    let end = comment_end(b, i);
                    let ls = line_start(b, i);
                    if is_separator_comment(body, ls, i, end) {
                        let upto = ls.max(copy_from);
                        out!().push_str(&body[copy_from..upto]);
                        copy_from = end;
                    }
                    i = end;
                }
                b'{' => {
                    depth += 1;
                    i += 1;
                }
                b'}' => {
                    depth = depth.saturating_sub(1);
                    i += 1;
                }
                b'\\' => {
                    let start = i;
                    let (name, end) = read_cs(body, i);
                    let in_pre = sections.is_empty();
                    // Ersetzt body[start..next] durch `replacement`.
                    let mut replace = |next: usize, replacement: &str, copy_from: &mut usize| {
                        let target = out!();
                        target.push_str(&body[*copy_from..start]);
                        target.push_str(replacement);
                        *copy_from = next;
                    };
                    match name {
                        "verb" => i = verb_end(body, end),
                        "begin" => {
                            let Some((env, after)) = env_name(body, end) else {
                                i = end;
                                continue;
                            };
                            if VERBATIM.contains(&env) {
                                i = verbatim_end(body, after, env);
                            } else if env == "figure" || env == "figure*" {
                                match find_env_end(body, after, env) {
                                    Some((inner_end, next)) => {
                                        match self.figure(body, after, inner_end) {
                                            Some(fig) => {
                                                // `\fig:` erzeugt die Umgebung samt Zeilenende;
                                                // ohne das wäre der Rückweg nicht gleich.
                                                let next = match (b.get(next), b.get(next + 1)) {
                                                    (Some(b'\n'), Some(c))
                                                        if !(c.is_ascii_alphanumeric()
                                                            || matches!(
                                                                c,
                                                                b':' | b'_' | b'-' | b'\\'
                                                            )) =>
                                                    {
                                                        next + 1
                                                    }
                                                    _ => next,
                                                };
                                                replace(next, &fig, &mut copy_from);
                                                i = next;
                                            }
                                            None => i = after,
                                        }
                                    }
                                    None => i = after,
                                }
                            } else if env == "titlepage" {
                                match find_env_end(body, after, env) {
                                    Some((inner_end, next))
                                        if self.app_titlepage(&body[after..inner_end]) =>
                                    {
                                        replace(next, "", &mut copy_from);
                                        i = next;
                                    }
                                    _ => i = after,
                                }
                            } else {
                                i = after;
                            }
                        }
                        "end" => {
                            if let Some(("document", after)) = env_name(body, end) {
                                out!().push_str(&body[copy_from..start]);
                                trailing = body[after..].to_string();
                                copy_from = b.len();
                                break;
                            }
                            i = end;
                        }
                        // Am Zeilenanfang gilt eine Überschrift auch nach einer nicht
                        // geschlossenen Klammer weiter oben (kaputter Text davor soll nicht die
                        // ganze restliche Gliederung verschlucken).
                        _ if (depth == 0 || at_line_start(b, start))
                            && HEADINGS.iter().any(|(h, _)| *h == name) =>
                        {
                            match parse_args(body, end, "som") {
                                Some((args, next)) => {
                                    depth = 0;
                                    out!().push_str(&body[copy_from..start]);
                                    copy_from = next;
                                    i = next;
                                    let rank = HEADINGS.iter().find(|(h, _)| *h == name).unwrap().1;
                                    let title = collapse_ws(args[2].unwrap_or(""));
                                    if args[1].is_some() {
                                        self.warnings.push(format!(
                                            "Kurztitel von „{title}“ wurde nicht übernommen."
                                        ));
                                    }
                                    sections.push(Flat {
                                        rank,
                                        title,
                                        raw: body[start..next].to_string(),
                                        content: String::new(),
                                    });
                                }
                                None => i = end,
                            }
                        }
                        _ if depth == 0 && GENERATED.contains(&name) => {
                            if name == "listoffigures" {
                                self.list_of_figures = true;
                            }
                            replace(end, "", &mut copy_from);
                            i = end;
                        }
                        _ if depth == 0 && in_pre => {
                            if let Some(next) = self.metadata(body, name, end) {
                                replace(next, "", &mut copy_from);
                                i = next;
                                continue;
                            }
                            let spec = match name {
                                "thispagestyle" | "pagestyle" | "pagenumbering" => "m",
                                "setcounter" => "mm",
                                _ => "",
                            };
                            match (spec, parse_args(body, end, spec)) {
                                ("mm", Some((args, next))) if args[0] == Some("page") => {
                                    replace(next, "", &mut copy_from);
                                    i = next;
                                }
                                ("m", Some((args, next))) => {
                                    if name == "pagenumbering"
                                        && args[0].map(str::trim) == Some("gobble")
                                    {
                                        self.gobble = true;
                                    }
                                    replace(next, "", &mut copy_from);
                                    i = next;
                                }
                                _ => {
                                    i = self.common(
                                        body,
                                        name,
                                        start,
                                        end,
                                        &mut replace,
                                        &mut copy_from,
                                    )
                                }
                            }
                        }
                        _ => i = self.common(body, name, start, end, &mut replace, &mut copy_from),
                    }
                }
                _ => i += 1,
            }
        }
        if copy_from < b.len() {
            out!().push_str(&body[copy_from..]);
        }
        Parsed {
            pre,
            sections,
            trailing,
        }
    }

    /// Befehle, die überall gleich behandelt werden. Liefert die Position danach.
    fn common(
        &mut self,
        body: &str,
        name: &str,
        start: usize,
        end: usize,
        replace: &mut dyn FnMut(usize, &str, &mut usize),
        copy_from: &mut usize,
    ) -> usize {
        match name {
            "bibliography" | "bibliographystyle" | "addbibresource" => {
                match parse_args(body, end, "om") {
                    Some((_, next)) => {
                        self.dropped_bibliography = true;
                        replace(next, "", copy_from);
                        next
                    }
                    None => end,
                }
            }
            "printbibliography" => {
                let next = parse_args(body, end, "o").map(|(_, n)| n).unwrap_or(end);
                self.dropped_bibliography = true;
                replace(next, "", copy_from);
                next
            }
            "ifdefined" if body[start..].starts_with(PHANTOM) => {
                let next = start + PHANTOM.len();
                replace(next, "", copy_from);
                next
            }
            "addcontentsline" if body[start..].starts_with(TOC_BIB) => {
                let next = start + TOC_BIB.len();
                replace(next, "", copy_from);
                next
            }
            "includegraphics" => match parse_args(body, end, "som") {
                Some((args, next)) => {
                    let written = args[2].unwrap_or("").trim();
                    if let Some(index) = self.register_image(written) {
                        let file = self.images[index].meta.latex_path();
                        let star = if args[0].is_some() { "*" } else { "" };
                        let opt = args[1].map(|o| format!("[{o}]")).unwrap_or_default();
                        replace(
                            next,
                            &format!("\\includegraphics{star}{opt}{{{file}}}"),
                            copy_from,
                        );
                    }
                    next
                }
                None => end,
            },
            _ => end,
        }
    }

    /// Eine `figure`-Umgebung mit genau einem Bild wird zu `\fig:label`.
    fn figure(&mut self, body: &str, after_begin: usize, inner_end: usize) -> Option<String> {
        let mut i = after_begin;
        let mut placement = ImagePlacement::Auto;
        if let Some((args, next)) = parse_args(body, i, "o") {
            if let Some(code) = args[0] {
                placement = match code.trim() {
                    "h!" | "h" | "!h" | "ht" | "h!t" => ImagePlacement::Here,
                    "t" | "!t" => ImagePlacement::Top,
                    "b" | "!b" => ImagePlacement::Bottom,
                    "p" | "!p" => ImagePlacement::FloatPage,
                    "H" => ImagePlacement::Exact,
                    _ => ImagePlacement::Auto,
                };
            }
            i = next;
        }
        let inner = &body[i..inner_end];
        let b = inner.as_bytes();
        let mut j = 0;
        let mut graphic: Option<(Option<&str>, &str)> = None;
        let mut caption: Option<&str> = None;
        let mut label: Option<&str> = None;
        while j < b.len() {
            match b[j] {
                b'%' => j = comment_end(b, j),
                c if c.is_ascii_whitespace() => j += 1,
                b'\\' => {
                    let (name, end) = read_cs(inner, j);
                    match name {
                        "centering" => j = end,
                        "begin" | "end" => match env_name(inner, end) {
                            Some(("center", next)) => j = next,
                            _ => return None,
                        },
                        "includegraphics" if graphic.is_none() => {
                            let (args, next) = parse_args(inner, end, "som")?;
                            graphic = Some((args[1], args[2]?));
                            j = next;
                        }
                        "caption" if caption.is_none() => {
                            let (args, next) = parse_args(inner, end, "om")?;
                            caption = Some(args[1]?);
                            j = next;
                        }
                        "label" if label.is_none() => {
                            let (args, next) = parse_args(inner, end, "m")?;
                            label = Some(args[0]?);
                            j = next;
                        }
                        _ => return None,
                    }
                }
                _ => return None,
            }
        }
        let (options, written) = graphic?;
        let index = self.register_image(written.trim())?;
        if self.figure_images.contains(&index) {
            return None;
        }
        self.figure_images.push(index);
        let taken = |images: &[ImportedImage], l: &str| {
            images
                .iter()
                .enumerate()
                .any(|(k, e)| k != index && e.meta.label == l)
        };
        let old = label.map(str::trim).unwrap_or("");
        let new_label =
            if old.contains(':') && crate::images::is_valid_label(old) && !taken(&self.images, old)
            {
                old.to_string()
            } else {
                let prefixed = format!("fig:{old}");
                let label = if !old.is_empty()
                    && crate::images::is_valid_label(&prefixed)
                    && !taken(&self.images, &prefixed)
                {
                    prefixed
                } else {
                    let file = self.images[index].meta.file_name.clone();
                    let images = &self.images;
                    suggest_label(&file, |l| taken(images, l))
                };
                if !old.is_empty() {
                    self.renames.push((old.to_string(), label.clone()));
                }
                label
            };
        let meta = &mut self.images[index].meta;
        meta.label = new_label.clone();
        meta.placement = placement;
        meta.caption = caption.map(|c| c.trim().to_string()).unwrap_or_default();
        meta.set_width_percent(width_percent(options.unwrap_or("")));
        Some(format!("\\{new_label}"))
    }

    /// Nimmt ein Bild in die Bibliothek auf (einmal je Pfad). `None` bei Formaten, die LaTeX
    /// nicht einbinden kann (dann bleibt der Befehl unverändert).
    fn register_image(&mut self, written: &str) -> Option<usize> {
        if written.is_empty() {
            return None;
        }
        if let Some(k) = self.images.iter().position(|e| e.written == written) {
            return Some(k);
        }
        let source = (self.find_image)(written);
        let name = match &source {
            Some(path) => path
                .file_name()
                .map(|n| n.to_string_lossy().into_owned())
                .unwrap_or_default(),
            None => written
                .rsplit(['/', '\\'])
                .next()
                .unwrap_or(written)
                .to_string(),
        };
        let mut ext = extension_of(&name);
        let has_ext = !ext.is_empty() && name.rfind('.').is_some_and(|d| d > 0);
        let base_name = if has_ext {
            strip_extension(&name)
        } else {
            ext = "png".into();
            name.as_str()
        };
        if has_ext && !can_import(&name) {
            self.warnings.push(format!(
                "Bild „{written}“: Das Format .{ext} wird nicht unterstützt, der Befehl bleibt \
                 unverändert."
            ));
            return None;
        }
        if ext == "gif" || ext == "bmp" {
            ext = "png".into();
        }
        let base = sanitize_base_name(base_name);
        let mut file_name = format!("{base}.{ext}");
        let mut n = 2;
        while self
            .images
            .iter()
            .any(|e| e.meta.file_name.eq_ignore_ascii_case(&file_name))
        {
            file_name = format!("{base}_{n}.{ext}");
            n += 1;
        }
        let mut meta = ImageMeta::new(&file_name);
        let images = &self.images;
        meta.label = suggest_label(&file_name, |l| images.iter().any(|e| e.meta.label == l));
        self.images.push(ImportedImage {
            meta,
            written: written.to_string(),
            source,
        });
        Some(self.images.len() - 1)
    }

    /// Erkennt die Titelseite, die TeXlinr selbst erzeugt, und übernimmt ihre Angaben.
    fn app_titlepage(&mut self, inner: &str) -> bool {
        let (Some(by), Some(sup)) = (inner.find("Vorgelegt von"), inner.find("Betreut von")) else {
            return false;
        };
        if sup < by {
            return false;
        }
        let groups = |cmd: &str| -> Vec<String> {
            let mut out = Vec::new();
            let mut from = 0;
            while let Some(pos) = inner[from..].find(cmd) {
                let open = from + pos + cmd.find('{').unwrap_or(0);
                match group_end(inner.as_bytes(), open) {
                    Some(close) => {
                        out.push(inner[open + 1..close - 1].to_string());
                        from = close;
                    }
                    None => break,
                }
            }
            out
        };
        let large = groups("{\\large");
        let large: Vec<String> = large
            .iter()
            .map(|g| plain(g.strip_prefix("\\large").unwrap_or(g)))
            .collect();
        let textsc: Vec<String> = groups("\\textsc{").iter().map(|g| plain(g)).collect();

        let after_by = &inner[by + "Vorgelegt von".len()..sup];
        let after_by = after_by
            .trim_start()
            .strip_prefix("\\\\")
            .unwrap_or(after_by);
        let (authors_part, place_part) = match after_by.find("\\vspace{1cm}") {
            Some(v) => (&after_by[..v], &after_by[v + "\\vspace{1cm}".len()..]),
            None => (after_by, ""),
        };
        let authors: Vec<String> = authors_part
            .split("\\\\")
            .map(plain)
            .filter(|a| !a.is_empty())
            .collect();
        let place_line = place_part
            .split("\\vspace")
            .next()
            .unwrap_or("")
            .trim()
            .trim_end_matches("\\\\")
            .trim();
        let (ort, datum) = match place_line.split_once(", ") {
            Some((o, d)) => (plain(o), plain(d)),
            None => (plain(place_line), String::new()),
        };
        let after_sup = &inner[sup + "Betreut von".len()..];
        let after_sup = after_sup.split("\\end{center}").next().unwrap_or("");
        let betreuer: Vec<String> = after_sup
            .split("\\\\")
            .map(plain)
            .filter(|b| !b.is_empty())
            .collect();

        // Logo
        if let Some(pos) = inner.find("\\includegraphics") {
            let end = pos + "\\includegraphics".len();
            if let Some((args, _)) = parse_args(inner, end, "som") {
                if let Some(index) = args[2].and_then(|w| self.register_image(w.trim())) {
                    self.meta.logo_label = Some(self.images[index].meta.label.clone());
                }
            }
        }

        let m = &mut self.meta;
        if let Some(f) = large.first() {
            m.fachbereich = Some(f.clone());
        }
        if let Some(a) = large.get(1) {
            m.abteilung = Some(a.clone());
        }
        if let Some(t) = textsc.first().filter(|t| !t.is_empty()) {
            m.title = Some(t.clone());
        }
        if let Some(a) = textsc.get(1) {
            m.art = Some(a.clone());
        }
        m.authors = authors;
        m.ort = Some(ort);
        m.date = Some(datum);
        m.betreuer = betreuer;
        self.app_titlepage = true;
        true
    }
}

// ── Gliederung ──────────────────────────────────────────────────────────────

/// Baut die Gliederung. Liefert außerdem, ob vor jedem Haupteintrag ein Seitenumbruch stand
/// (dann wird daraus die Einstellung „Vor jedem Haupteintrag“).
fn build_tree(
    intro: String,
    sections: Vec<Flat>,
    warnings: &mut Vec<String>,
) -> (Vec<OutlineNode>, bool) {
    let mut intro = strip_edge_page_breaks(&intro);
    let min_rank = sections.iter().map(|s| s.rank).min().unwrap_or(0);

    // Ebenen zuordnen; zu tiefe Ebenen bleiben als Überschrift im Text.
    let mut flat: Vec<(usize, String, String)> = Vec::new();
    let mut current = 0usize;
    let mut inlined = false;
    let mut starred = false;
    for s in sections {
        let wanted = (s.rank - min_rank) as usize + 1;
        if s.raw.contains('*') && s.raw.find('*') < s.raw.find('{') {
            starred = true;
        }
        if wanted > MAX_LEVEL {
            inlined = true;
            let text = format!("{}{}", s.raw, s.content);
            match flat.last_mut() {
                Some(last) => last.2.push_str(&text),
                None => intro.push_str(&text),
            }
            continue;
        }
        let level = wanted.min(current + 1);
        current = level;
        flat.push((level, s.title, s.content));
    }
    if inlined {
        warnings.push(format!(
            "TeXlinr kennt nur {MAX_LEVEL} Gliederungsebenen; tiefere Überschriften stehen \
             unverändert im Text des übergeordneten Eintrags."
        ));
    }
    if starred {
        warnings.push(
            "Überschriften ohne Nummer (\\section* usw.) werden in TeXlinr normale, nummerierte \
             Einträge."
                .into(),
        );
    }

    // Seitenumbrüche vor jedem Haupteintrag?
    let boundaries: Vec<usize> = (1..flat.len())
        .filter(|&k| flat[k].0 == 1)
        .map(|k| k - 1)
        .collect();
    let page_breaks =
        !boundaries.is_empty() && boundaries.iter().all(|&k| ends_with_page_break(&flat[k].2));
    if page_breaks {
        for &k in &boundaries {
            flat[k].2 = strip_trailing_page_break(&flat[k].2);
        }
    }

    let mut roots: Vec<OutlineNode> = Vec::new();
    let intro = trim_content(&intro);
    if !intro.is_empty() {
        let title = if flat.is_empty() {
            "Text"
        } else if intro.starts_with("\\begin{abstract}") {
            "Zusammenfassung"
        } else {
            "Einleitung"
        };
        let mut n = OutlineNode::new(0, title);
        n.content = intro;
        roots.push(n);
    }
    // Stapel der offenen Einträge je Ebene.
    let mut stack: Vec<OutlineNode> = Vec::new();
    fn close_to(stack: &mut Vec<OutlineNode>, roots: &mut Vec<OutlineNode>, level: usize) {
        while stack.len() >= level {
            let node = stack.pop().unwrap();
            match stack.last_mut() {
                Some(parent) => parent.children.push(node),
                None => roots.push(node),
            }
        }
    }
    for (level, title, content) in flat {
        close_to(&mut stack, &mut roots, level);
        let mut n = OutlineNode::new(0, &title);
        n.content = trim_content(&content);
        stack.push(n);
    }
    close_to(&mut stack, &mut roots, 1);
    (roots, page_breaks)
}

/// Text der eigenen Präambel; dazu die übernommenen und die weggelassenen Pakete.
fn own_preamble(
    pre: &Preamble,
    mode: LatexExportMode,
    text: &str,
) -> (String, Vec<String>, Vec<String>) {
    let mut lines: Vec<String> = Vec::new();
    let mut kept = Vec::new();
    let mut skipped = Vec::new();
    let in_template = |name: &str| {
        STANDARD_PACKAGES.contains(&name)
            || (mode == LatexExportMode::Expert && EXPERT_PACKAGES.contains(&name))
    };
    let defs: Vec<Definition> = pre
        .items
        .iter()
        .filter_map(|i| match i {
            Item::Definition(d) if d.renew => Some(d.clone()),
            _ => None,
        })
        .collect();
    let used_renews = used_definitions(&defs, text);
    for item in &pre.items {
        match item {
            Item::Package { options, names } => {
                let mut take = Vec::new();
                for n in names {
                    if STYLE_PACKAGES.contains(&n.as_str()) || in_template(n) {
                        if !skipped.contains(n) {
                            skipped.push(n.clone());
                        }
                    } else if !kept.contains(n) {
                        kept.push(n.clone());
                        take.push(n.as_str());
                    }
                }
                if !take.is_empty() {
                    let opt = options
                        .as_ref()
                        .map(|o| format!("[{o}]"))
                        .unwrap_or_default();
                    lines.push(format!("\\usepackage{opt}{{{}}}", take.join(", ")));
                }
            }
            Item::Definition(d) => {
                if !d.renew || used_renews.iter().any(|u| u.source == d.source) {
                    lines.push(d.source.clone());
                }
            }
            Item::Line(l) => lines.push(l.clone()),
        }
    }
    if let Some(own) = &pre.own {
        if !own.trim().is_empty() {
            lines.push(own.clone());
        }
    }
    (lines.join("\n"), kept, skipped)
}

fn collect_text(nodes: &[OutlineNode]) -> String {
    let mut s = String::new();
    for n in nodes {
        for m in n.preorder() {
            s.push_str(&m.title);
            s.push('\n');
            s.push_str(&m.content);
            s.push('\n');
        }
    }
    s
}

/// Definitionen, die der Text (direkt oder über andere Definitionen) benutzt.
fn used_definitions(defs: &[Definition], text: &str) -> Vec<Definition> {
    let mut used = vec![false; defs.len()];
    let mut haystack = text.to_string();
    loop {
        let mut changed = false;
        for (k, d) in defs.iter().enumerate() {
            if !used[k] && uses(&haystack, d) {
                used[k] = true;
                haystack.push_str(&d.source);
                changed = true;
            }
        }
        if !changed {
            break;
        }
    }
    defs.iter()
        .zip(used)
        .filter(|(_, u)| *u)
        .map(|(d, _)| d.clone())
        .collect()
}

fn uses(text: &str, d: &Definition) -> bool {
    if d.environment {
        return text.contains(&format!("\\begin{{{}}}", d.name));
    }
    let letters = d.name[1..]
        .chars()
        .all(|c| c.is_ascii_alphabetic() || c == '@');
    let mut from = 0;
    while let Some(pos) = text[from..].find(&d.name) {
        let end = from + pos + d.name.len();
        if !letters || !text[end..].starts_with(|c: char| c.is_ascii_alphabetic()) {
            return true;
        }
        from = end;
    }
    false
}

fn rename_refs(node: &mut OutlineNode, renames: &[(String, String)]) {
    for (old, new) in renames {
        for cmd in [
            "ref", "autoref", "cref", "Cref", "pageref", "nameref", "vref",
        ] {
            node.content = node
                .content
                .replace(&format!("\\{cmd}{{{old}}}"), &format!("\\{cmd}{{{new}}}"));
        }
    }
    for c in &mut node.children {
        rename_refs(c, renames);
    }
}

/// Entfernt Leerzeilen am Anfang und Leerraum am Ende.
fn trim_content(s: &str) -> String {
    let start = match s.find(|c: char| !c.is_whitespace()) {
        Some(p) => s[..p].rfind('\n').map(|n| n + 1).unwrap_or(0),
        None => return String::new(),
    };
    s[start..].trim_end().to_string()
}

fn page_break_at_end(s: &str) -> Option<usize> {
    let t = s.trim_end();
    PAGE_BREAKS
        .iter()
        .find(|c| t.ends_with(&format!("\\{c}")))
        .map(|c| t.len() - c.len() - 1)
}

fn ends_with_page_break(s: &str) -> bool {
    page_break_at_end(s).is_some()
}

fn strip_trailing_page_break(s: &str) -> String {
    match page_break_at_end(s) {
        Some(p) => s[..p].to_string(),
        None => s.to_string(),
    }
}

/// Seitenumbrüche vor und nach der Titelei.
fn strip_edge_page_breaks(s: &str) -> String {
    let mut t = s.to_string();
    while let Some(p) = page_break_at_end(&t) {
        t.truncate(p);
    }
    loop {
        let trimmed = t.trim_start();
        match PAGE_BREAKS.iter().find(|c| {
            trimmed.starts_with(&format!("\\{c}"))
                && !trimmed[c.len() + 1..].starts_with(|ch: char| ch.is_ascii_alphabetic())
        }) {
            Some(c) => t = trimmed[c.len() + 1..].to_string(),
            None => break,
        }
    }
    t
}

// ── Lesen von LaTeX ─────────────────────────────────────────────────────────

/// Teilt in Präambel und Text (zwischen `\begin{document}` und dem Ende).
fn split_document(text: &str) -> (Option<&str>, &str) {
    let b = text.as_bytes();
    let mut i = 0;
    while i < b.len() {
        match b[i] {
            b'%' => i = comment_end(b, i),
            b'\\' => {
                let (name, end) = read_cs(text, i);
                if name == "begin" {
                    if let Some(("document", after)) = env_name(text, end) {
                        return (Some(&text[..i]), &text[after..]);
                    }
                }
                i = end;
            }
            _ => i += 1,
        }
    }
    (None, text)
}

/// Position nach dem Zeilenende eines Kommentars ab `%` bei `i`.
fn comment_end(b: &[u8], i: usize) -> usize {
    match b[i..].iter().position(|&c| c == b'\n') {
        Some(p) => i + p + 1,
        None => b.len(),
    }
}

fn at_line_start(b: &[u8], i: usize) -> bool {
    b[line_start(b, i)..i]
        .iter()
        .all(|&c| c == b' ' || c == b'\t')
}

fn line_start(b: &[u8], i: usize) -> usize {
    b[..i]
        .iter()
        .rposition(|&c| c == b'\n')
        .map(|p| p + 1)
        .unwrap_or(0)
}

/// Eine Kommentarzeile nur aus Trennzeichen (`% ======`), die keinen Text trägt.
fn is_separator_comment(s: &str, line_start: usize, i: usize, end: usize) -> bool {
    if !s[line_start..i].chars().all(|c| c == ' ' || c == '\t') {
        return false;
    }
    let text = s[i..end].trim();
    text.chars().count() >= 4 && text.chars().all(|c| "%=-*#~_+/ \t".contains(c))
}

/// Liest einen Befehl ab `\` bei `i`. Liefert den Namen ohne `\` und das Ende.
fn read_cs(s: &str, i: usize) -> (&str, usize) {
    let b = s.as_bytes();
    let mut j = i + 1;
    if j >= b.len() {
        return ("", b.len());
    }
    if b[j].is_ascii_alphabetic() || b[j] == b'@' {
        while j < b.len() && (b[j].is_ascii_alphabetic() || b[j] == b'@') {
            j += 1;
        }
        return (&s[i + 1..j], j);
    }
    j += 1;
    while j < b.len() && !s.is_char_boundary(j) {
        j += 1;
    }
    (&s[i + 1..j], j)
}

/// Name eines Befehls wie `\R` oder `{\R}`.
fn cs_name(arg: &str) -> Option<String> {
    let a = arg.trim();
    let a = a
        .strip_prefix('{')
        .and_then(|x| x.strip_suffix('}'))
        .unwrap_or(a)
        .trim();
    (a.starts_with('\\') && a.len() > 1).then(|| a.to_string())
}

fn skip_ws_and_comments(b: &[u8], mut i: usize) -> usize {
    while i < b.len() {
        match b[i] {
            b' ' | b'\t' | b'\n' | b'\r' => i += 1,
            b'%' => i = comment_end(b, i),
            _ => break,
        }
    }
    i
}

/// Ende einer Gruppe ab `{` bei `i` (Position nach der schließenden Klammer).
fn group_end(b: &[u8], i: usize) -> Option<usize> {
    let mut depth = 0usize;
    let mut j = i;
    while j < b.len() {
        match b[j] {
            b'\\' => j += 2,
            b'%' => j = comment_end(b, j),
            b'{' => {
                depth += 1;
                j += 1;
            }
            b'}' => {
                depth = depth.checked_sub(1)?;
                j += 1;
                if depth == 0 {
                    return Some(j);
                }
            }
            _ => j += 1,
        }
    }
    None
}

/// Ende eines optionalen Arguments ab `[` bei `i`. Bricht an einer Leerzeile ab.
fn optional_end(b: &[u8], i: usize) -> Option<usize> {
    let mut depth = 0usize;
    let mut j = i + 1;
    while j < b.len() {
        match b[j] {
            b'\\' => j += 2,
            b'%' => j = comment_end(b, j),
            b'{' => {
                depth += 1;
                j += 1;
            }
            b'}' => {
                depth = depth.checked_sub(1)?;
                j += 1;
            }
            b']' if depth == 0 => return Some(j + 1),
            b'\n' if b.get(j + 1) == Some(&b'\n') => return None,
            _ => j += 1,
        }
    }
    None
}

/// Liest Argumente nach `spec`: `s` Stern, `o` optional `[…]`, `m` Pflicht `{…}` oder ein
/// Zeichen, `c` Befehlsname (`\x` oder `{\x}`), `p` Parametertext bis `{`, `=` optionales `=`,
/// `t` ein Token. Liefert die Argumente (ohne Klammern) und das Ende; `None`, wenn das
/// Pflichtargument fehlt oder die Klammern nicht schließen.
fn parse_args<'s>(s: &'s str, mut i: usize, spec: &str) -> Option<(Vec<Option<&'s str>>, usize)> {
    let b = s.as_bytes();
    let mut args = Vec::with_capacity(spec.len());
    for kind in spec.chars() {
        let j = skip_ws_and_comments(b, i);
        match kind {
            's' => {
                if b.get(j) == Some(&b'*') {
                    args.push(Some("*"));
                    i = j + 1;
                } else {
                    args.push(None);
                }
            }
            'o' => {
                if b.get(j) == Some(&b'[') {
                    let end = optional_end(b, j)?;
                    args.push(Some(&s[j + 1..end - 1]));
                    i = end;
                } else {
                    args.push(None);
                }
            }
            '=' => {
                if b.get(j) == Some(&b'=') {
                    i = j + 1;
                }
                args.push(None);
            }
            'm' | 'c' | 't' => {
                let c = *b.get(j)?;
                if c == b'{' {
                    let end = group_end(b, j)?;
                    args.push(Some(if kind == 'c' {
                        &s[j..end]
                    } else {
                        &s[j + 1..end - 1]
                    }));
                    i = end;
                } else if c == b'\\' {
                    let (_, end) = read_cs(s, j);
                    args.push(Some(&s[j..end]));
                    i = end;
                } else if c == b'}' || (kind == 'c') {
                    return None;
                } else {
                    let mut end = j + 1;
                    while end < b.len() && !s.is_char_boundary(end) {
                        end += 1;
                    }
                    args.push(Some(&s[j..end]));
                    i = end;
                }
            }
            'p' => {
                let mut end = j;
                while end < b.len() && b[end] != b'{' {
                    if b[end] == b'\n' && b.get(end + 1) == Some(&b'\n') {
                        return None;
                    }
                    end += 1;
                }
                args.push(Some(&s[j..end]));
                i = end;
            }
            _ => unreachable!("unbekannte Argumentart"),
        }
    }
    Some((args, i))
}

/// Name der Umgebung nach `\begin`/`\end` und die Position danach.
fn env_name(s: &str, i: usize) -> Option<(&str, usize)> {
    let b = s.as_bytes();
    let j = skip_ws_and_comments(b, i);
    if b.get(j) != Some(&b'{') {
        return None;
    }
    let close = j + b[j..].iter().position(|&c| c == b'}' || c == b'\n')?;
    (b[close] == b'}').then(|| (s[j + 1..close].trim(), close + 1))
}

/// Ende einer wörtlichen Umgebung (nach `\end{name}`), sonst das Textende.
fn verbatim_end(s: &str, from: usize, name: &str) -> usize {
    let end = format!("\\end{{{name}}}");
    match s[from..].find(&end) {
        Some(p) => from + p + end.len(),
        None => s.len(),
    }
}

/// `\verb|…|`: Ende hinter dem zweiten Begrenzer, wenn er in derselben Zeile steht.
fn verb_end(s: &str, after: usize) -> usize {
    let b = s.as_bytes();
    let mut j = after;
    if b.get(j) == Some(&b'*') {
        j += 1;
    }
    let Some(&delim) = b.get(j) else {
        return after;
    };
    if delim.is_ascii_alphabetic() || delim.is_ascii_whitespace() || delim >= 0x80 {
        return after;
    }
    match b[j + 1..].iter().position(|&c| c == delim || c == b'\n') {
        Some(p) if b[j + 1 + p] == delim => j + 2 + p,
        _ => after,
    }
}

/// Findet das passende `\end{name}` ab `from`. Liefert (Beginn von `\end`, Position danach).
fn find_env_end(s: &str, from: usize, name: &str) -> Option<(usize, usize)> {
    let b = s.as_bytes();
    let mut depth = 0usize;
    let mut i = from;
    while i < b.len() {
        match b[i] {
            b'%' => i = comment_end(b, i),
            b'\\' => {
                let (cs, end) = read_cs(s, i);
                match cs {
                    "begin" => match env_name(s, end) {
                        Some((env, after)) if VERBATIM.contains(&env) => {
                            i = verbatim_end(s, after, env)
                        }
                        Some((env, after)) => {
                            if env == name {
                                depth += 1;
                            }
                            i = after;
                        }
                        None => i = end,
                    },
                    "end" => match env_name(s, end) {
                        Some((env, after)) if env == name => {
                            if depth == 0 {
                                return Some((i, after));
                            }
                            depth -= 1;
                            i = after;
                        }
                        Some(("document", _)) => return None,
                        _ => i = end,
                    },
                    "verb" => i = verb_end(s, end),
                    _ => i = end,
                }
            }
            _ => i += 1,
        }
    }
    None
}

fn strip_comments(s: &str) -> String {
    let b = s.as_bytes();
    let mut out = String::new();
    let mut i = 0;
    let mut from = 0;
    while i < b.len() {
        match b[i] {
            b'\\' => i += 2,
            b'%' => {
                out.push_str(&s[from..i]);
                i = comment_end(b, i);
                from = i;
            }
            _ => i += 1,
        }
    }
    if from < s.len() {
        out.push_str(&s[from.min(s.len())..]);
    }
    out
}

fn collapse_ws(s: &str) -> String {
    strip_comments(s)
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
}

/// Breite aus `width=0.8\textwidth` in Prozent (sonst 100).
fn width_percent(options: &str) -> i32 {
    for opt in options.split(',') {
        let Some((key, value)) = opt.split_once('=') else {
            continue;
        };
        if key.trim() != "width" {
            continue;
        }
        let value = value.trim();
        for unit in ["\\textwidth", "\\linewidth", "\\columnwidth", "\\hsize"] {
            if let Some(factor) = value.strip_suffix(unit) {
                let factor = factor.trim();
                if factor.is_empty() {
                    return 100;
                }
                if let Ok(f) = factor.parse::<f64>() {
                    return (f * 100.0).round().clamp(5.0, 100.0) as i32;
                }
            }
        }
    }
    100
}

/// Seitenbreite in mm aus Optionen wie `a5paper` oder `paperwidth=148mm`.
fn paper_width(options: &str) -> Option<i32> {
    let mut width = None;
    for opt in options.split(',') {
        let opt = opt.trim();
        match opt {
            "a4paper" => width = Some(210),
            "a5paper" => width = Some(148),
            "a3paper" => width = Some(297),
            "b5paper" => width = Some(176),
            "letterpaper" => width = Some(216),
            "legalpaper" => width = Some(216),
            _ => {
                if let Some((key, value)) = opt.split_once('=') {
                    if key.trim() == "paperwidth" {
                        let value = value.trim();
                        let (num, factor) = if let Some(n) = value.strip_suffix("mm") {
                            (n, 1.0)
                        } else if let Some(n) = value.strip_suffix("cm") {
                            (n, 10.0)
                        } else if let Some(n) = value.strip_suffix("in") {
                            (n, 25.4)
                        } else {
                            continue;
                        };
                        if let Ok(v) = num.trim().parse::<f64>() {
                            let mm = (v * factor).round();
                            if (50.0..=500.0).contains(&mm) {
                                width = Some(mm as i32);
                            }
                        }
                    }
                }
            }
        }
    }
    width
}

/// Personen aus `\author{A \and B}` (Zeilenumbrüche trennen ebenfalls).
fn split_people(raw: &str) -> Vec<String> {
    let mut parts = vec![String::new()];
    let b = raw.as_bytes();
    let mut i = 0;
    let mut from = 0;
    while i < b.len() {
        if b[i] == b'\\' {
            let (name, end) = read_cs(raw, i);
            if name == "and" || name == "\\" || name == "newline" {
                parts.last_mut().unwrap().push_str(&raw[from..i]);
                parts.push(String::new());
                from = end;
            }
            i = end;
        } else {
            i += 1;
        }
    }
    parts.last_mut().unwrap().push_str(&raw[from..]);
    parts
        .iter()
        .map(|p| plain(p))
        .filter(|p| !p.is_empty())
        .collect()
}

/// Wandelt LaTeX in schlichten Text für die Formalitäten (Gegenstück zu `escape_latex`).
pub fn plain(raw: &str) -> String {
    let chars: Vec<char> = raw.chars().collect();
    let mut out = String::new();
    let mut i = 0;
    let skip_group = |i: usize| -> usize {
        let mut j = i;
        while j < chars.len() && chars[j].is_whitespace() {
            j += 1;
        }
        if j < chars.len() && chars[j] == '{' {
            let mut depth = 0;
            while j < chars.len() {
                match chars[j] {
                    '\\' => j += 1,
                    '{' => depth += 1,
                    '}' => {
                        depth -= 1;
                        if depth == 0 {
                            return j + 1;
                        }
                    }
                    _ => {}
                }
                j += 1;
            }
            return chars.len();
        }
        i
    };
    while i < chars.len() {
        let c = chars[i];
        match c {
            '%' => {
                while i < chars.len() && chars[i] != '\n' {
                    i += 1;
                }
            }
            '{' | '}' | '$' => i += 1,
            '~' => {
                out.push(' ');
                i += 1;
            }
            '-' if chars.get(i + 1) == Some(&'-') => {
                if chars.get(i + 2) == Some(&'-') {
                    out.push('—');
                    i += 3;
                } else {
                    out.push('–');
                    i += 2;
                }
            }
            '\\' => {
                let Some(&n) = chars.get(i + 1) else {
                    i += 1;
                    continue;
                };
                if n.is_ascii_alphabetic() {
                    let mut j = i + 1;
                    while j < chars.len() && chars[j].is_ascii_alphabetic() {
                        j += 1;
                    }
                    let word: String = chars[i + 1..j].iter().collect();
                    while j < chars.len() && (chars[j] == ' ' || chars[j] == '\t') {
                        j += 1;
                    }
                    i = j;
                    match word.as_str() {
                        "textbackslash" => out.push('\\'),
                        "textasciitilde" => out.push('~'),
                        "textasciicircum" => out.push('^'),
                        "TeX" => out.push_str("TeX"),
                        "LaTeX" => out.push_str("LaTeX"),
                        "LaTeXe" => out.push_str("LaTeX2e"),
                        "ss" => out.push('ß'),
                        "glqq" => out.push('„'),
                        "grqq" => out.push('“'),
                        "dots" | "ldots" | "textellipsis" => out.push('…'),
                        "and" | "quad" | "qquad" | "newline" | "linebreak" | "hfill" => {
                            out.push(' ')
                        }
                        "thanks" | "footnote" | "label" | "vspace" | "hspace"
                        | "includegraphics" => {
                            i = skip_group(i);
                        }
                        _ => {}
                    }
                } else {
                    i += 2;
                    match n {
                        '&' | '%' | '$' | '#' | '_' | '{' | '}' => out.push(n),
                        ',' | ';' | ' ' | ':' | '\\' | '\n' => out.push(' '),
                        '"' | '\'' | '`' | '^' | '~' | '=' | '.' => {
                            let mut j = i;
                            let braced = chars.get(j) == Some(&'{');
                            if braced {
                                j += 1;
                            }
                            if let Some(&letter) = chars.get(j) {
                                if letter.is_alphabetic() {
                                    out.push(accent(n, letter));
                                    j += 1;
                                    if braced && chars.get(j) == Some(&'}') {
                                        j += 1;
                                    }
                                    i = j;
                                }
                            }
                        }
                        _ => {}
                    }
                }
            }
            _ => {
                out.push(c);
                i += 1;
            }
        }
    }
    out.split_whitespace().collect::<Vec<_>>().join(" ")
}

fn accent(mark: char, letter: char) -> char {
    match (mark, letter) {
        ('"', 'a') => 'ä',
        ('"', 'o') => 'ö',
        ('"', 'u') => 'ü',
        ('"', 'A') => 'Ä',
        ('"', 'O') => 'Ö',
        ('"', 'U') => 'Ü',
        ('"', 'e') => 'ë',
        ('"', 'i') => 'ï',
        ('\'', 'e') => 'é',
        ('\'', 'a') => 'á',
        ('\'', 'o') => 'ó',
        ('\'', 'i') => 'í',
        ('\'', 'u') => 'ú',
        ('\'', 'E') => 'É',
        ('`', 'e') => 'è',
        ('`', 'a') => 'à',
        ('^', 'e') => 'ê',
        ('^', 'o') => 'ô',
        ('~', 'n') => 'ñ',
        _ => letter,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn none(_: &str) -> Option<PathBuf> {
        None
    }

    fn titles(nodes: &[OutlineNode], depth: usize, out: &mut Vec<String>) {
        for n in nodes {
            out.push(format!("{}{}", "  ".repeat(depth), n.title));
            titles(&n.children, depth + 1, out);
        }
    }

    #[test]
    fn plain_text_from_latex() {
        assert_eq!(
            plain("Ein Beispiel für \\TeX studio"),
            "Ein Beispiel für TeXstudio"
        );
        assert_eq!(plain("M\\\"uller \\& S\\\"ohne"), "Müller & Söhne");
        assert_eq!(
            plain("a\\textbackslash{}b \\_ \\textbf{fett}"),
            "a\\b _ fett"
        );
        assert_eq!(plain("\\today"), "");
        assert_eq!(plain("{\\\"a}"), "ä");
    }

    #[test]
    fn people() {
        assert_eq!(
            split_people("Max Mustermann \\and Erika M\\\"usterfrau\\thanks{Uni}"),
            vec!["Max Mustermann", "Erika Müsterfrau"]
        );
    }

    #[test]
    fn sections_nest_and_skip_levels() {
        let r = import(
            "\\begin{document}\\subsection{A}a\\subsubsection{B}b\\subsection{C}c\\end{document}",
            "x",
            &none,
        );
        let mut t = Vec::new();
        titles(&r.project.root.children, 0, &mut t);
        assert_eq!(t, vec!["A", "  B", "C"]);
        assert_eq!(r.project.root.children[0].children[0].content, "b");
    }

    #[test]
    fn chapter_documents_keep_paragraph_level_in_text() {
        let r = import(
            "\\begin{document}\\chapter{K}\\section{S}\\subsection{U}\\subsubsection{T}t\\end{document}",
            "x",
            &none,
        );
        let k = &r.project.root.children[0];
        assert_eq!(k.title, "K");
        assert_eq!(k.children[0].children[0].title, "U");
        assert_eq!(k.children[0].children[0].content, "\\subsubsection{T}t");
    }

    #[test]
    fn broken_input_never_panics_and_keeps_text() {
        for input in [
            "\\",
            "{",
            "}",
            "\\section{",
            "\\section",
            "\\begin{figure}",
            "\\begin{",
            "\\verb",
            "\\verb|x",
            "%",
            "\\begin{document}\\section{A",
            "\\end{document}",
            "\\begin{document}\\begin{lstlisting}% \\section{x}",
            "}}}}\\section{A}{{{{",
            "\\includegraphics[",
            "\\includegraphics{}",
            "ä\\ö\\",
            "\\newcommand{\\x",
            "\\begin{document}\\title{\\begin{document}",
            "\\section[{]{x}",
        ] {
            let r = import(input, "x", &none);
            let all = collect_text(&r.project.root.children);
            for word in input
                .split(|c: char| !c.is_alphanumeric())
                .filter(|w| w.len() > 1)
            {
                if ["begin", "document", "end", "section", "newcommand"].contains(&word) {
                    continue;
                }
                assert!(all.contains(word), "{input:?}: „{word}“ fehlt in {all:?}");
            }
        }
    }

    #[test]
    fn unclosed_brace_does_not_swallow_later_sections() {
        let r = import(
            "\\begin{document}\\section{A}\n\\textbf{kaputt\n\n\\section{B}\nb\n\\end{document}",
            "x",
            &none,
        );
        let mut t = Vec::new();
        titles(&r.project.root.children, 0, &mut t);
        assert_eq!(t, vec!["A", "B"]);
        assert_eq!(r.project.root.children[0].content, "\\textbf{kaputt");
    }

    #[test]
    fn figure_becomes_library_image() {
        let r = import(
            "\\begin{document}\\section{A}\nSiehe \\ref{kreis}.\n\\begin{figure}[H]\n  \\centering\n  \
             \\includegraphics[width=0.5\\textwidth]{bilder/Mein Bild}\n  \\caption{Ein Kreis}\n  \
             \\label{kreis}\n\\end{figure}\nDanach \\includegraphics[scale=2]{logo.gif}\n\\end{document}",
            "x",
            &none,
        );
        let a = &r.project.root.children[0];
        assert_eq!(
            a.content,
            "Siehe \\ref{fig:kreis}.\n\\fig:kreis\nDanach \\includegraphics[scale=2]{img/logo.png}"
        );
        let img = &r.project.images[0];
        assert_eq!(img.file_name, "Mein_Bild.png");
        assert_eq!(img.label, "fig:kreis");
        assert_eq!(img.caption, "Ein Kreis");
        assert_eq!(img.width_percent, 50);
        assert_eq!(img.placement, ImagePlacement::Exact);
        assert_eq!(r.project.images[1].file_name, "logo.png");
        assert_eq!(r.images[0].written, "bilder/Mein Bild");
    }

    #[test]
    fn complex_figures_stay_verbatim() {
        let src = "\\begin{figure}\n\\begin{tikzpicture}\\draw (0,0) circle (1);\\end{tikzpicture}\n\\caption{K}\n\\end{figure}";
        let r = import(
            &format!("\\begin{{document}}\\section{{A}}{src}\\end{{document}}"),
            "x",
            &none,
        );
        assert_eq!(r.project.root.children[0].content, src);
        assert!(r.project.images.is_empty());
    }
}
#[cfg(test)]
mod paper_tests {
    #[test]
    fn page_width_from_geometry() {
        let r = super::import("\\documentclass{article}\n\\usepackage[ngerman]{babel}\n\\usepackage[paperwidth=148.0mm, paperheight=209.3mm]{geometry}\n\\begin{document}\n\\end{document}", "x", &|_| None);
        assert_eq!(r.project.formalities.page_width, 148);
    }
}
