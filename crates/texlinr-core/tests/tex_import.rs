//! Import von `.tex`-Dateien: ein fremdes Beispieldokument (mit absichtlich kaputten Stellen)
//! und der Rückweg für alle Referenzprojekte (Export → Import → Export ergibt dasselbe).

use std::fs;
use std::path::{Path, PathBuf};

use texlinr_core::formats::{legacy_xml, properties};
use texlinr_core::images;
use texlinr_core::latex::{self, import::import};
use texlinr_core::model::{ImageMeta, LatexExportMode, OutlineNode, PageBreakMode, Project};

fn root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).to_path_buf()
}

fn fixture() -> String {
    fs::read_to_string(root().join("tests/fixtures/texstudio-beispiel.tex")).unwrap()
}

fn none(_: &str) -> Option<PathBuf> {
    None
}

fn outline(nodes: &[OutlineNode], depth: usize, out: &mut Vec<String>) {
    for n in nodes {
        out.push(format!("{}{}", "  ".repeat(depth), n.title));
        outline(&n.children, depth + 1, out);
    }
}

fn all_text(p: &Project) -> String {
    let mut s = String::new();
    for n in p.root.preorder() {
        s.push_str(&n.title);
        s.push('\n');
        s.push_str(&n.content);
        s.push('\n');
    }
    s
}

#[test]
fn imports_texstudio_example() {
    let r = import(&fixture(), "texstudio-beispiel", &none);
    let p = &r.project;

    let mut t = Vec::new();
    outline(&p.root.children, 0, &mut t);
    assert_eq!(
        t,
        vec![
            "Zusammenfassung",
            "Text und Listen",
            "  Aufzählungen",
            "Mathematische Formeln",
            "  Formeln im Text und abgesetzt",
            "  Mehrzeilige Gleichungen",
            "  Matrizen",
            "  Analysis und Symbole",
            "Theoreme und Beweise",
            "Tabellen",
            "Grafiken mit TikZ und PGFPlots",
            "Quellcode",
            "Fazit",
        ]
    );

    // Formalitäten
    let m = &p.formalities.metadata;
    assert_eq!(p.root.title, "Ein Beispieldokument für TeXstudio");
    assert_eq!(m.titel, "Ein Beispieldokument für TeXstudio");
    assert_eq!(m.autoren, vec!["Max Mustermann"]);
    assert_eq!(m.datum, "", "\\today heißt in TeXlinr: kein festes Datum");
    assert_eq!(p.formalities.mode, LatexExportMode::Standard);
    assert!(p.formalities.is_a4());

    // Was TeXlinr selbst erzeugt, fällt weg; die Präambel wird nicht übernommen.
    let text = all_text(p);
    for gone in [
        "\\maketitle",
        "\\tableofcontents",
        "\\newpage",
        "\\documentclass",
        "\\usepackage",
        "\\lstset",
        "\\theoremstyle",
        "\\pgfplotsset",
        "\\title",
        "\\author",
        "\\date",
        "% =====",
        "\\end{document}",
    ] {
        assert!(
            !text.contains(gone),
            "{gone} sollte nicht übernommen werden"
        );
    }

    // Pakete, die die Vorlage nicht lädt, und eigene Befehle landen in der eigenen Präambel;
    // Stil (Ränder, Schriften, \lstset) nicht.
    assert_eq!(
        p.formalities.preamble,
        "\\usepackage{amsthm}\n\
         \\usepackage{mathtools}\n\
         \\usepackage{booktabs}\n\
         \\usepackage{multirow}\n\
         \\usepackage{array}\n\
         \\usepackage{xcolor}\n\
         \\usepackage{tikz}\n\
         \\usepackage{pgfplots}\n\
         \\pgfplotsset{compat=1.17}\n\
         \\usepackage[colorlinks=true, linkcolor=blue!60!black, urlcolor=teal]{hyperref}\n\
         \\theoremstyle{plain}\n\
         \\newtheorem{satz}{Satz}[section]\n\
         \\theoremstyle{definition}\n\
         \\newtheorem{definition}[satz]{Definition}\n\
         \\theoremstyle{remark}\n\
         \\newtheorem*{bemerkung}{Bemerkung}\n\
         \\newcommand{\\R}{\\mathbb{R}}\n\
         \\newcommand{\\N}{\\mathbb{N}}\n\
         \\newcommand{\\abs}[1]{\\left\\lvert #1 \\right\\rvert}\n\
         \\DeclareMathOperator{\\grad}{grad}\n\
         \\lstset{\n  basicstyle=\\ttfamily\\small,\n  keywordstyle=\\color{blue!70!black}\\bfseries,\n  \
         commentstyle=\\color{green!50!black}\\itshape,\n  stringstyle=\\color{red!60!black},\n  \
         numbers=left, numberstyle=\\tiny\\color{gray},\n  frame=single, breaklines=true,\n  \
         literate={ä}{{\\\"a}}1 {ö}{{\\\"o}}1 {ü}{{\\\"u}}1 {ß}{{\\ss}}1\n}"
    );
    assert!(p.root.children[0]
        .content
        .starts_with("\\begin{abstract}\n  Dieses Dokument zeigt"));

    // Kaputte Stellen bleiben Zeichen für Zeichen erhalten.
    let s1 = &p.root.children[1];
    assert!(s1
        .content
        .contains("\\underline{gesetzt$$$ $$$} werden. Auch"));
    assert!(s1.content.ends_with("\\cos\\cot\\liminf\\amalg"));
    let formeln = &p.root.children[2].children[0].content;
    assert!(formeln.contains("= \\sqrt{\\pi\\right) \\left. }\n  \\label{eq:gauss}"));
    // Quellcode samt Kommentarzeichen
    let code = &p.root.children[6].content;
    assert!(code.contains("print(fakultaet(5))  # Ausgabe: 120\n\\end{lstlisting}"));
    // TikZ-Abbildungen bleiben wie sie sind (kein Bild aus der Bibliothek).
    assert!(p.root.children[5].content.contains("% Einheitskreis"));
    assert!(p.images.is_empty());

    // Kein Text geht verloren: jede Zeile des Dokuments (außer Präambel, Gliederungsbefehlen und
    // dem, was TeXlinr selbst erzeugt) steht unverändert in einem Eintrag.
    let src = fixture();
    let body = src
        .split("\\begin{document}")
        .nth(1)
        .unwrap()
        .split("\\end{document}")
        .next()
        .unwrap();
    for line in body.lines().map(str::trim_end) {
        let skip = line.trim().is_empty()
            || line.starts_with("% =====")
            || line.starts_with("\\section{")
            || line.starts_with("\\subsection{")
            || ["\\maketitle", "\\tableofcontents", "\\newpage"].contains(&line);
        if !skip {
            assert!(text.contains(line), "Zeile fehlt: {line:?}");
        }
    }

    // Wieder exportiert: kein \maketitle doppelt, eigene Präambel vor \begin{document}.
    let doc = latex::generate(p, &[]);
    assert_eq!(doc.tex.matches("\\maketitle").count(), 1);
    assert!(doc.tex.contains("{ß}{{\\ss}}1\n}\n\n\\begin{document}\n"));
    assert!(doc.tex.contains("\\date{\\today}"));
}

/// Jedes abgeschnittene Stück des Dokuments wird ohne Absturz gelesen und behält seinen Text.
#[test]
fn truncated_documents_never_fail() {
    let src = fixture();
    let cuts: Vec<usize> = (0..src.len())
        .filter(|i| src.is_char_boundary(*i))
        .step_by(13)
        .collect();
    for cut in cuts {
        let part = &src[..cut];
        let r = import(part, "x", &none);
        let text = all_text(&r.project);
        // Der letzte vollständige Absatz im Text steht im Ergebnis.
        if let Some(body) = part.split("\\begin{document}").nth(1) {
            let last = body
                .lines()
                .rev()
                .skip(1)
                .find(|l| {
                    let l = l.trim();
                    l.len() > 3 && !l.starts_with('%') && !l.starts_with('\\')
                })
                .map(str::trim);
            if let Some(line) = last {
                assert!(text.contains(line), "Schnitt bei {cut}: {line:?} fehlt");
            }
        }
    }
}

#[test]
fn author_date_and_supervisors_from_preamble() {
    let r = import(
        "\\documentclass[a5paper]{scrreprt}\n\\title{Über \\textit{Dinge}}\n\
         \\author{Anna A. \\and Bernd B.}\n\\date{1.~März 2026}\n\\betreuer{Prof. Dr. C}\n\
         \\subject{Bachelorarbeit}\n\\begin{document}\n\\chapter{Eins}\nText\n\\end{document}\n",
        "x",
        &none,
    );
    let f = &r.project.formalities;
    assert_eq!(f.metadata.titel, "Über Dinge");
    assert_eq!(f.metadata.autoren, vec!["Anna A.", "Bernd B."]);
    assert_eq!(f.metadata.datum, "1. März 2026");
    assert_eq!(f.metadata.betreuer, vec!["Prof. Dr. C"]);
    assert_eq!(f.metadata.art_der_arbeit, "Bachelorarbeit");
    assert_eq!(f.page_width, 148);
    assert_eq!(r.project.root.children[0].title, "Eins");
    assert_eq!(r.project.root.children[0].content, "Text");
    let doc = latex::generate(&r.project, &[]);
    assert!(doc.tex.contains("\\date{1. März 2026}"));
}

// ── Rückweg ─────────────────────────────────────────────────────────────────

fn reference() -> PathBuf {
    root().join("../../reference")
}

/// Exportiert, importiert und exportiert erneut.
fn round_trip(input: &str, change: impl Fn(&mut Project)) {
    let reference = reference();
    let text = fs::read_to_string(reference.join(input)).unwrap();
    let (mut project, _) = legacy_xml::read(&text).unwrap();
    change(&mut project);
    project.formalities = project.formalities.clone().normalized();
    let props =
        properties::parse(&fs::read_to_string(reference.join("img/figures.properties")).unwrap());
    let work = tempfile::tempdir().unwrap();
    let img = work.path().join("img");
    fs::create_dir_all(&img).unwrap();
    for f in fs::read_dir(reference.join("img")).unwrap().flatten() {
        fs::copy(f.path(), img.join(f.file_name())).unwrap();
    }
    let entries = images::refresh_with(&mut project, &img, Some(&props)).unwrap();
    let metas: Vec<ImageMeta> = entries.iter().map(|e| e.meta.clone()).collect();
    let first = latex::generate(&project, &metas).tex;

    let find = |written: &str| {
        let p = work.path().join(written);
        p.is_file().then_some(p)
    };
    let r = import(&first, "x", &find);
    let mut imported = r.project;
    imported.sources = project.sources.clone();
    // Bilder in der Reihenfolge der Bibliothek, nur vorhandene (wie beim Export).
    let mut again_metas: Vec<ImageMeta> = r
        .images
        .iter()
        .filter(|i| i.source.is_some())
        .map(|i| i.meta.clone())
        .collect();
    again_metas.sort_by(|a, b| images::compare_case_insensitive(&a.file_name, &b.file_name));
    let second = latex::generate(&imported, &again_metas).tex;

    let norm = |s: &str| {
        let mut out = Vec::new();
        for line in s.lines().map(str::trim_end) {
            if line.is_empty() && out.last().is_some_and(|l: &String| l.is_empty()) {
                continue;
            }
            out.push(line.to_string());
        }
        out.join("\n")
    };
    let (a, b) = (norm(&first), norm(&second));
    if a != b {
        let la: Vec<&str> = a.lines().collect();
        let lb: Vec<&str> = b.lines().collect();
        let k = la
            .iter()
            .zip(&lb)
            .position(|(x, y)| x != y)
            .unwrap_or(la.len().min(lb.len()));
        panic!(
            "{input}: Abweichung in Zeile {}\n  vorher:  {:?}\n  nachher: {:?}\nWarnungen: {:?}",
            k + 1,
            la.get(k),
            lb.get(k),
            r.warnings
        );
    }
}

#[test]
fn round_trip_reference_projects() {
    for input in [
        "inputs/Beispielprojekt.xml",
        "inputs/Aufbau Documentation.xml",
        "inputs/sonderfaelle.xml",
        "inputs/minimal.xml",
    ] {
        round_trip(input, |_| {});
        round_trip(input, |p| p.formalities.mode = LatexExportMode::Standard);
        round_trip(input, |p| p.formalities.cover_page = false);
        round_trip(input, |p| p.formalities.show_page_numbers = false);
        round_trip(input, |p| {
            p.formalities.page_break_mode = PageBreakMode::BeforeEachSection
        });
        round_trip(input, |p| {
            p.formalities.mode = LatexExportMode::Standard;
            p.formalities.page_width = 148;
            p.formalities.page_unit = "mm".into();
            p.formalities.metadata.datum = "1. Mai 2026".into();
        });
        round_trip(input, |p| {
            p.formalities.metadata.datum = "1. Mai 2026".into()
        });
    }
}

/// Nach dem Wechsel zur benutzerdefinierten Vorlage dürfen Pakete aus der eigenen Präambel,
/// die die Vorlage schon lädt, nicht noch einmal geladen werden („Option clash“).
#[test]
fn own_preamble_does_not_reload_template_packages() {
    let mut p = import(&fixture(), "x", &none).project;
    p.formalities.mode = LatexExportMode::Expert;
    p.formalities
        .preamble
        .push_str("\n\\usepackage[dvipsnames]{xcolor, siunitx}");
    let tex = latex::generate(&p, &[]).tex;
    assert_eq!(
        tex.matches("{hyperref}").count(),
        1,
        "hyperref nur aus der Vorlage"
    );
    assert!(tex.contains(
        "% hyperref lädt die Vorlage schon\n\
         \\hypersetup{colorlinks=true, linkcolor=blue!60!black, urlcolor=teal}\n"
    ));
    assert!(tex.starts_with("\\PassOptionsToPackage{dvipsnames}{xcolor}\n\\documentclass"));
    assert!(tex.contains("\\usepackage[dvipsnames]{siunitx}\n% xcolor lädt die Vorlage schon\n"));
    assert_eq!(tex.matches("\\usepackage{xcolor}").count(), 1);

    // In der Standard-Vorlage bleibt hyperref mit seinen Optionen.
    p.formalities.mode = LatexExportMode::Standard;
    let tex = latex::generate(&p, &[]).tex;
    assert!(tex.contains(
        "\\usepackage[colorlinks=true, linkcolor=blue!60!black, urlcolor=teal]{hyperref}\n"
    ));
}

/// Datum, Abbildungsverzeichnis und eigene Präambel überstehen den Export nach XML und JSON.
#[test]
fn new_settings_survive_xml_and_json() {
    let mut p = import(&fixture(), "x", &none).project;
    p.formalities.list_of_figures = true;
    p.formalities.metadata.datum = "1. Mai 2026 \"<&>\"".into();
    p.formalities
        .preamble
        .push_str("\n% Tab\tund \\ Backslash & <Klammern>\n\n  eingerückt");
    let expected = p.formalities.clone();

    let (from_xml, _) = legacy_xml::read(&legacy_xml::write(&p)).unwrap();
    assert_eq!(from_xml.formalities, expected);
    let (from_json, _) =
        texlinr_core::formats::legacy_json::read(&texlinr_core::formats::legacy_json::write(&p))
            .unwrap();
    assert_eq!(from_json.formalities, expected);

    // Ohne die neuen Angaben bleiben die Dateien wie in Java (ohne neue Felder).
    let plain = Project::default();
    let xml = legacy_xml::write(&plain);
    let json = texlinr_core::formats::legacy_json::write(&plain);
    for key in ["datum", "listOfFigures", "preamble"] {
        assert!(!xml.contains(key) && !json.contains(key), "{key}");
    }
}
