//! Erzeugung des vollständigen Dokuments (Java: `LATEXParser.exportTo` ohne Dateizugriffe).

use super::bibtex;
use super::cite::CitationExpander;
use super::escape::escape_latex;
use super::figures::FigureReferenceExpander;
use super::source_map::{SourceMap, SourceSpan};
use crate::java;
use crate::model::{
    ImageMeta, LatexExportMode, LatexMetadata, LatexSettings, OutlineNode, PageBreakMode, Project,
};

/// Name der BibTeX-Datei neben der `.tex`-Datei (ohne Endung).
pub const BIB_FILE: &str = "references";

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GeneratedDocument {
    /// Inhalt von `main.tex`.
    pub tex: String,
    /// Inhalt von `references.bib`, falls es brauchbare Quellen gibt.
    pub bib: Option<String>,
    /// Welche Zeilen von `main.tex` zu welchem Eintrag gehören (für SyncTeX).
    pub map: SourceMap,
}

/// Erzeugt `.tex` und `.bib`.
///
/// `images` sind die Bilder, die tatsächlich im Bilderordner liegen, in der Reihenfolge der
/// Bibliothek (Dateiname ohne Beachtung der Groß-/Kleinschreibung, siehe
/// [`crate::images::sort_like_java`]).
pub fn generate(project: &Project, images: &[ImageMeta]) -> GeneratedDocument {
    let settings = &project.formalities;
    let sources = bibtex::usable(&project.sources);
    let bib = (!sources.is_empty()).then(|| bibtex::write_usable(&sources));
    let ctx = Context {
        project,
        settings,
        images,
        figures: FigureReferenceExpander::new(images),
        citations: CitationExpander::new(&sources),
        has_sources: !sources.is_empty(),
    };
    let mut spans = Vec::new();
    let body = ctx.body(&project.root, &mut spans);
    let (tex, body_line) = match settings.mode {
        LatexExportMode::Expert => ctx.expert_document(&settings.metadata, &body),
        LatexExportMode::Standard => ctx.standard_document(&body),
    };
    let map = SourceMap::new(spans, body_line);
    GeneratedDocument { tex, bib, map }
}

struct Context<'a> {
    project: &'a Project,
    settings: &'a LatexSettings,
    images: &'a [ImageMeta],
    figures: FigureReferenceExpander<'a>,
    citations: CitationExpander,
    has_sources: bool,
}

impl Context<'_> {
    /// Der Hauptteil; `spans` erhält je Eintrag seine Zeilen, gezählt ab dem Anfang des Hauptteils.
    fn body(&self, root: &OutlineNode, spans: &mut Vec<SourceSpan>) -> String {
        let mut s = String::new();
        for (i, child) in root.children.iter().enumerate() {
            if i > 0 && self.settings.page_break_mode == PageBreakMode::BeforeEachSection {
                s.push_str("\\clearpage\n\n");
            }
            self.node(child, 1, &mut s, spans);
        }
        s
    }

    /// Notiz mit aufgelösten `\cite:` und `\fig:`. Liefert außerdem, ab welcher Zeile der
    /// Ausgabe jede Zeile der Notiz steht (Abbildungen werden mehrzeilig).
    fn content(&self, content: &str) -> (String, Vec<u32>) {
        let expanded = self.figures.expand(&self.citations.expand(content));
        let parts: Vec<String> = content
            .split('\n')
            .map(|line| self.figures.expand(&self.citations.expand(line)))
            .collect();
        let mut starts = Vec::with_capacity(parts.len());
        if parts.join("\n") == expanded {
            let mut line = 0u32;
            for part in &parts {
                starts.push(line);
                line += 1 + part.matches('\n').count() as u32;
            }
        } else {
            // Sollte nicht vorkommen (Kürzel reichen nie über ein Zeilenende); dann eben ungefähr.
            let total = expanded.matches('\n').count() as u32;
            for i in 0..parts.len() as u32 {
                starts.push(i.min(total));
            }
        }
        (expanded, starts)
    }

    fn node(&self, node: &OutlineNode, level: usize, sb: &mut String, spans: &mut Vec<SourceSpan>) {
        let command = match level {
            1 => "section",
            2 => "subsection",
            _ => "subsubsection",
        };
        sb.push('\\');
        sb.push_str(command);
        sb.push('{');
        let heading = sb.matches('\n').count() as u32;
        sb.push_str(&node.title);
        sb.push_str("}\n");
        let mut content_lines = Vec::new();
        if !node.content.is_empty() && !java::is_blank(&node.content) {
            let (text, starts) = self.content(&node.content);
            sb.push_str(&text);
            sb.push('\n');
            content_lines = starts;
        }
        let end = sb.matches('\n').count() as u32;
        spans.push(SourceSpan::new(node.id, heading, end, content_lines));
        sb.push('\n');
        for child in &node.children {
            self.node(child, level + 1, sb, spans);
        }
    }

    /// Das Dokument und die Zeile (ab 0), in der der Hauptteil beginnt.
    fn standard_document(&self, body: &str) -> (String, u32) {
        let s = self.settings;
        let authors: Vec<String> = s.metadata.autoren.iter().map(|a| escape_latex(a)).collect();
        let mut tex = String::new();
        tex.push_str(if s.is_a4() {
            "\\documentclass[a4paper]{article}\n"
        } else {
            "\\documentclass{article}\n"
        });
        // ADR-003: Wie die Experten-Vorlage deutsch (Abbildung, Tabelle, Datum, \glqq);
        // die Java-Version lud hier kein babel.
        tex.push_str(STANDARD_BABEL);
        tex.push_str(PARSKIP);
        tex.push_str("\\usepackage{graphicx} % Required for inserting images\n");
        tex.push_str("\\usepackage{float} % Platzierung [H] für Abbildungen\n");
        if self.has_sources {
            tex.push_str("\\usepackage{url} % \\url im Literaturverzeichnis\n");
        }
        tex.push_str("\\usepackage{listings} % Codeblöcke (lstlisting)\n");
        tex.push_str("\\usepackage{amsmath}\n");
        tex.push_str("\\usepackage{amssymb}\n");
        if !s.is_a4() {
            tex.push_str(&format!(
                "\\usepackage[{}]{{geometry}}\n",
                s.paper_options()
            ));
        }
        tex.push_str(&format!(
            "\\title{{{}}}\n",
            escape_latex(self.project.title())
        ));
        tex.push_str(&format!("\\author{{{}}}\n", authors.join(" \\and ")));
        tex.push_str(&format!("\\date{{{}}}\n\n", date(&s.metadata)));
        add_own_preamble(&mut tex, s);
        tex.push_str("\\begin{document}\n");
        if !s.show_page_numbers {
            tex.push_str("\\pagenumbering{gobble}\n");
        }
        tex.push_str("\\maketitle\n\n");
        if s.list_of_figures {
            tex.push_str(LIST_OF_FIGURES);
        }
        let body_line = tex.matches('\n').count() as u32;
        tex.push_str(body);
        tex.push_str(&self.bibliography());
        tex.push_str("\\end{document}\n");
        (tex, body_line)
    }

    fn expert_document(&self, metadata: &LatexMetadata, body: &str) -> (String, u32) {
        let s = self.settings;
        let mut tex = String::new();
        tex.push_str(EXPERT_PREAMBLE_HEAD);
        tex.push_str(&format!(
            "\\geometry{{{}, margin=2.5cm}}\n\n",
            s.paper_options()
        ));
        tex.push_str(EXPERT_PREAMBLE_TAIL);
        add_own_preamble(&mut tex, s);
        tex.push_str("\\begin{document}\n\n");
        if !s.show_page_numbers {
            tex.push_str("\\pagenumbering{gobble}\n\n");
        }
        if s.cover_page {
            tex.push_str(&self.title_page(metadata));
            tex.push_str("\\newpage\n\n");
            tex.push_str("\\thispagestyle{empty}\n");
            tex.push_str("\\tableofcontents\n");
            if s.list_of_figures {
                tex.push_str("\\listoffigures\n");
            }
            tex.push_str("\\newpage\n\n");
            tex.push_str("\\setcounter{page}{1}\n\n");
        } else if s.list_of_figures {
            tex.push_str(LIST_OF_FIGURES);
        }
        let body_line = tex.matches('\n').count() as u32;
        tex.push_str(body);
        tex.push_str(&self.bibliography());
        tex.push_str("\\end{document}\n");
        (tex, body_line)
    }

    fn title_page(&self, m: &LatexMetadata) -> String {
        let mut sb = String::new();
        sb.push_str("\\begin{titlepage}\n");
        sb.push_str("\\vspace{-0.5cm}\n");
        sb.push_str("\\hspace{-2.0cm}\n");
        sb.push_str("\\begin{tabular}{p{8.0cm} p{8.0cm}}\n");
        sb.push_str(&format!("  {} &\n", self.logo_command()));
        sb.push_str("   \\parbox[b]{8.0cm}{\n");
        sb.push_str(&format!(
            "     {{\\large \t{} }}\\\\\n",
            title_line(&m.fachbereich)
        ));
        sb.push_str(&format!(
            "     {{\\large \t{} }}     \n",
            title_line(&m.abteilung)
        ));
        sb.push_str("    } \\\\\n");
        sb.push_str("   \\\\\n");
        sb.push_str("   \\hline\n");
        sb.push_str("\\end{tabular}\n");
        sb.push_str("%\n");
        sb.push_str("\\begin{center}\n");
        sb.push_str("\\vspace{2.5cm}%\n");
        sb.push_str("\\LARGE{\\textsc{ %\n");
        let title = if java::is_blank(&m.titel) {
            self.project.title()
        } else {
            &m.titel
        };
        sb.push_str(&format!("{}}}}}\\\\\n", escape_latex(title)));
        sb.push_str("\\vspace{2.5cm}%\n");
        sb.push_str("\\LARGE{\\textsc{%\n");
        sb.push_str(&format!(
            "{{{}}} % ODER: Projektarbeit\n",
            escape_latex(&m.art_der_arbeit)
        ));
        sb.push_str("}}\\\\\n");
        sb.push_str("\\vspace{2cm}%\n");
        sb.push_str("\\large\n");
        sb.push_str("Vorgelegt von\\\\\n");
        for autor in &m.autoren {
            sb.push_str(&format!("{} \\\\\n", title_line(autor)));
        }
        sb.push_str("\\vspace{1cm} \n");
        sb.push_str(&format!("{}, {} \\\\\n", escape_latex(&m.ort), date(m)));
        sb.push_str("\\vspace{2.5cm}%\n");
        sb.push_str("Betreut von\\\\ ");
        let betreuer: Vec<String> = m.betreuer.iter().map(|b| title_line(b)).collect();
        sb.push_str(&betreuer.join(" \\\\ "));
        sb.push_str("\n\\end{center}\n");
        sb.push_str("\\normalsize\n");
        sb.push_str("\\end{titlepage}\n\n");
        sb
    }

    /// Logo oben links auf der Titelseite (Java: `buildLogoCommand`).
    fn logo_command(&self) -> String {
        let label = &self.settings.logo_label;
        if !label.is_empty() {
            if let Some(entry) = self.images.iter().find(|e| &e.label == label) {
                return format!(
                    "\\includegraphics[width=6.0cm,height=3.0cm,keepaspectratio]{{{}}}",
                    entry.latex_path()
                );
            }
        }
        "\\mbox{}".into()
    }

    fn bibliography(&self) -> String {
        if !self.has_sources {
            return String::new();
        }
        format!(
            "\n\\ifdefined\\phantomsection\\phantomsection\\fi\n\\addcontentsline{{toc}}{{section}}{{\\refname}}\n\\bibliographystyle{{plain}}\n\\bibliography{{{BIB_FILE}}}\n\n"
        )
    }
}

/// Abbildungsverzeichnis vor dem ersten Abschnitt (Einstellung in den Formalitäten).
const LIST_OF_FIGURES: &str = "\\listoffigures\n\n";

/// Kopfzeile vor der eigenen Präambel; der Import erkennt daran, was der Nutzer eingetragen hat.
pub const OWN_PREAMBLE_MARKER: &str = "% ---- Eigene Präambel (TeXlinr) ----";

/// Hängt die eigene Präambel aus den Formalitäten an die Präambel der Vorlage `tex` an.
///
/// Pakete, die die Vorlage schon lädt, werden nicht noch einmal geladen: LaTeX bräche sonst
/// mit „Option clash“ ab, sobald die Optionen abweichen (etwa nach dem Wechsel der Vorlage).
/// Ihre Optionen gehen bei hyperref an `\hypersetup`, sonst per `\PassOptionsToPackage` vor
/// `\documentclass`.
fn add_own_preamble(tex: &mut String, s: &LatexSettings) {
    let text = s.preamble.trim_end();
    if java::is_blank(text) {
        return;
    }
    let loaded: Vec<String> = text_packages(tex)
        .into_iter()
        .flat_map(|(_, n)| n)
        .collect();
    let mut top = String::new();
    let mut block = String::new();
    for line in text.lines() {
        let Some((options, names)) = package_line(line) else {
            block.push_str(line);
            block.push('\n');
            continue;
        };
        let (dup, rest): (Vec<String>, Vec<String>) =
            names.into_iter().partition(|n| loaded.contains(n));
        if dup.is_empty() {
            block.push_str(line);
            block.push('\n');
            continue;
        }
        let opt = options
            .as_ref()
            .map(|o| format!("[{o}]"))
            .unwrap_or_default();
        if !rest.is_empty() {
            block.push_str(&format!("\\usepackage{opt}{{{}}}\n", rest.join(", ")));
        }
        block.push_str(&format!("% {} lädt die Vorlage schon\n", dup.join(", ")));
        if let Some(o) = &options {
            for name in &dup {
                if name == "hyperref" {
                    block.push_str(&format!("\\hypersetup{{{o}}}\n"));
                } else {
                    top.push_str(&format!("\\PassOptionsToPackage{{{o}}}{{{name}}}\n"));
                }
            }
        }
    }
    tex.insert_str(0, &top);
    tex.push_str(OWN_PREAMBLE_MARKER);
    tex.push('\n');
    tex.push_str(block.trim_end());
    tex.push_str("\n\n");
}

/// Alle `\usepackage[…]{…}` einer Präambel, je Zeile.
fn text_packages(tex: &str) -> Vec<(Option<String>, Vec<String>)> {
    tex.lines().filter_map(package_line).collect()
}

/// Eine Zeile `\usepackage[Optionen]{a, b}` (Kommentar dahinter erlaubt).
fn package_line(line: &str) -> Option<(Option<String>, Vec<String>)> {
    let rest = line.trim_start().strip_prefix("\\usepackage")?;
    let (options, rest) = match rest.strip_prefix('[') {
        Some(r) => {
            let end = r.find(']')?;
            (Some(r[..end].trim().to_string()), &r[end + 1..])
        }
        None => (None, rest),
    };
    let rest = rest.trim_start().strip_prefix('{')?;
    let end = rest.find('}')?;
    let after = rest[end + 1..].trim();
    if !(after.is_empty() || after.starts_with('%')) {
        return None;
    }
    let names = rest[..end]
        .split(',')
        .map(|n| n.trim().to_string())
        .filter(|n| !n.is_empty())
        .collect();
    Some((options, names))
}

/// Datum des Dokuments: `\today`, solange keins eingetragen ist (wie in Java immer).
fn date(m: &LatexMetadata) -> String {
    if java::is_blank(&m.datum) {
        "\\today".into()
    } else {
        escape_latex(java::trim(&m.datum))
    }
}

/// Wörtlich aus `LATEXParser.buildExpertLatexDocument` bis vor `\geometry{…}`.
/// Eine Zeile der Titelseite, die auf `\\` folgt oder mit `\\` endet (ADR-003, Abweichung von
/// Java). Leer bräche LaTeX mit „There's no line here to end“ ab, deshalb steht dann `\mbox{}`
/// da. Beginnt der Text mit `[`, läse LaTeX ihn als Abstandsangabe des vorigen `\\`
/// („Missing number“); ein vorangestelltes `{}` verhindert das. Sonst bleibt die Ausgabe wie in
/// Java.
fn title_line(text: &str) -> String {
    if java::is_blank(text) {
        return "\\mbox{}".into();
    }
    let escaped = escape_latex(text);
    if escaped.starts_with('[') {
        format!("{{}}{escaped}")
    } else {
        escaped
    }
}

/// Zeile, die die Standard-Vorlage gegenüber Java zusätzlich enthält (ADR-003).
pub const STANDARD_BABEL: &str = "\\usepackage[ngerman]{babel}\n";

/// Absätze ohne Einzug, dafür mit Abstand (ADR-003, Wunsch des Nutzers). Steht in beiden
/// Vorlagen direkt nach der `babel`-Zeile; die Java-Version rückte Absätze ein.
pub const PARSKIP: &str = "\\usepackage{parskip} % Absätze ohne Einzug, mit Abstand\n";

const EXPERT_PREAMBLE_HEAD: &str = "\\documentclass[12pt]{article}\n\n\
% ---- Encoding & Sprache ----\n\
\\usepackage[utf8]{inputenc}\n\
\\usepackage[T1]{fontenc}\n\
\\usepackage[ngerman]{babel}\n\
\\usepackage{parskip} % Absätze ohne Einzug, mit Abstand\n\n\
% ---- Grafiken, Farben, Layout ----\n\
\\usepackage{graphicx}\n\
\\usepackage{xcolor}\n\
\\usepackage{geometry}\n\
\\usepackage{calc}\n";

/// Wörtlich aus `LATEXParser.buildExpertLatexDocument` nach `\geometry{…}` bis `\usepackage{hyperref}`.
const EXPERT_PREAMBLE_TAIL: &str = include_str!("expert_preamble.tex");
