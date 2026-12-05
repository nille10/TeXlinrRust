//! Golden-Master-Tests: Die Ausgaben werden Byte für Byte mit den Dateien verglichen, die die
//! Java-Version (TeXlinr-1.0.0.jar) für dieselben Eingaben erzeugt hat
//! (siehe `reference/java-harness/`).

use std::fs;
use std::path::{Path, PathBuf};

use texlinr_core::formats::{clipboard, legacy_json, legacy_xml, properties};
use texlinr_core::images;
use texlinr_core::latex::{self, bibtex};
use texlinr_core::model::{LatexExportMode, PageBreakMode, Project};

fn reference() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../reference")
}

/// (Name, Eingabe, Einstellungen) wie in `reference/java-harness/gen.sh`.
/// Name, Eingabe, Einstellungen.
type Case = (
    &'static str,
    &'static str,
    &'static [(&'static str, &'static str)],
);

const CASES: &[Case] = &[
    ("beispiel", "inputs/Beispielprojekt.xml", &[]),
    (
        "beispiel-standard",
        "inputs/Beispielprojekt.xml",
        &[("mode", "STANDARD")],
    ),
    (
        "beispiel-ohne-titelseite",
        "inputs/Beispielprojekt.xml",
        &[("coverPage", "false")],
    ),
    (
        "beispiel-ohne-seitenzahlen",
        "inputs/Beispielprojekt.xml",
        &[("showPageNumbers", "false")],
    ),
    (
        "beispiel-standard-ohne-seitenzahlen",
        "inputs/Beispielprojekt.xml",
        &[("mode", "STANDARD"), ("showPageNumbers", "false")],
    ),
    (
        "beispiel-umbruch",
        "inputs/Beispielprojekt.xml",
        &[("pageBreakMode", "BEFORE_EACH_SECTION")],
    ),
    (
        "beispiel-148mm",
        "inputs/Beispielprojekt.xml",
        &[("pageWidth", "148")],
    ),
    (
        "beispiel-standard-148mm",
        "inputs/Beispielprojekt.xml",
        &[("mode", "STANDARD"), ("pageWidth", "148")],
    ),
    (
        "beispiel-21cm",
        "inputs/Beispielprojekt.xml",
        &[("pageWidth", "21"), ("pageUnit", "cm")],
    ),
    (
        "beispiel-8inch",
        "inputs/Beispielprojekt.xml",
        &[("pageWidth", "8"), ("pageUnit", "inch")],
    ),
    (
        "beispiel-standard-8inch",
        "inputs/Beispielprojekt.xml",
        &[
            ("mode", "STANDARD"),
            ("pageWidth", "8"),
            ("pageUnit", "inch"),
        ],
    ),
    (
        "beispiel-ohne-logo",
        "inputs/Beispielprojekt.xml",
        &[("logo", "")],
    ),
    ("aufbau", "inputs/Aufbau Documentation.xml", &[]),
    ("sonderfaelle", "inputs/sonderfaelle.xml", &[]),
    (
        "sonderfaelle-standard",
        "inputs/sonderfaelle.xml",
        &[("mode", "STANDARD")],
    ),
    ("minimal", "inputs/minimal.xml", &[]),
    ("beispiel-json", "ref/beispiel/project.json", &[]),
    ("sonderfaelle-json", "ref/sonderfaelle/project.json", &[]),
];

fn load(input: &Path) -> Project {
    let text = fs::read_to_string(input).unwrap();
    let (project, _) = if input.extension().unwrap() == "json" {
        legacy_json::read(&text).unwrap()
    } else {
        legacy_xml::read(&text).unwrap()
    };
    project
}

fn apply(project: &mut Project, opts: &[(&str, &str)]) {
    let s = &mut project.formalities;
    for (k, v) in opts {
        match *k {
            "mode" => {
                s.mode = if *v == "EXPERT" {
                    LatexExportMode::Expert
                } else {
                    LatexExportMode::Standard
                }
            }
            "coverPage" => s.cover_page = *v == "true",
            "showPageNumbers" => s.show_page_numbers = *v == "true",
            "pageWidth" => s.page_width = v.parse().unwrap(),
            "pageUnit" => s.page_unit = v.to_string(),
            "pageBreakMode" => {
                s.page_break_mode = PageBreakMode::from_name(Some(v), s.page_break_mode)
            }
            "logo" => s.logo_label = v.to_string(),
            _ => panic!("unbekannte Option {k}"),
        }
    }
    *s = s.clone().normalized();
}

fn read(path: PathBuf) -> String {
    fs::read_to_string(&path).unwrap_or_else(|e| panic!("{}: {e}", path.display()))
}

#[track_caller]
fn same(case: &str, what: &str, actual: &str, expected: &str) {
    if actual != expected {
        let a: Vec<&str> = actual.split('\n').collect();
        let e: Vec<&str> = expected.split('\n').collect();
        let line = a
            .iter()
            .zip(&e)
            .position(|(x, y)| x != y)
            .unwrap_or(a.len().min(e.len()));
        panic!(
            "{case}/{what}: Abweichung in Zeile {}\n  Rust: {:?}\n  Java: {:?}",
            line + 1,
            a.get(line),
            e.get(line)
        );
    }
}

/// Die Java-Version schreibt den Kopf-Titel aus einem eigenen Feld; seit ADR-005 ist er
/// gleich dem Dokumenttitel. Für den Vergleich wird der Java-Kopf entsprechend ersetzt.
fn with_header(expected: &str, java_header: &str, title: &str, json: bool) -> String {
    if json {
        let esc = |s: &str| s.replace('\\', "\\\\").replace('"', "\\\"");
        expected.replacen(
            &format!("\"header\" : \"{}\"", esc(java_header)),
            &format!("\"header\" : \"{}\"", esc(title)),
            1,
        )
    } else {
        let esc = |s: &str| {
            s.replace('&', "&amp;")
                .replace('<', "&lt;")
                .replace('>', "&gt;")
                .replace('"', "&quot;")
        };
        expected.replacen(
            &format!("<head title=\"{}\"", esc(java_header)),
            &format!("<head title=\"{}\"", esc(title)),
            1,
        )
    }
}

/// Die Standard-Vorlage lädt seit ADR-003 zusätzlich deutsches babel (direkt nach
/// `\documentclass`); die Java-Ausgabe wird für den Vergleich entsprechend ergänzt.
/// Außerdem folgt in beiden Vorlagen auf die `babel`-Zeile `\usepackage{parskip}`.
fn with_standard_babel(expected: &str) -> String {
    let expected = if expected.contains("{babel}") {
        expected.to_string()
    } else {
        let end = expected.find('\n').unwrap() + 1;
        format!(
            "{}{}{}",
            &expected[..end],
            latex::generator::STANDARD_BABEL,
            &expected[end..]
        )
    };
    let babel = latex::generator::STANDARD_BABEL;
    expected.replacen(babel, &format!("{babel}{}", latex::generator::PARSKIP), 1)
}

fn java_header(input: &Path) -> String {
    let text = fs::read_to_string(input).unwrap();
    if input.extension().unwrap() == "json" {
        let v: serde_json::Value = serde_json::from_str(&text).unwrap();
        v["header"].as_str().unwrap_or("").to_string()
    } else {
        let doc = roxmltree_header(&text);
        doc.unwrap_or_else(|| "Outliner".into())
    }
}

fn roxmltree_header(text: &str) -> Option<String> {
    let start = text.find("<head title=\"")? + "<head title=\"".len();
    let end = text[start..].find('"')? + start;
    Some(
        text[start..end]
            .replace("&quot;", "\"")
            .replace("&lt;", "<")
            .replace("&gt;", ">")
            .replace("&amp;", "&"),
    )
}

#[test]
fn outputs_match_java_byte_for_byte() {
    let reference = reference();
    let legacy_props = properties::parse(&read(reference.join("img/figures.properties")));
    for (name, input, opts) in CASES {
        let input_path = reference.join(input);
        let mut project = load(&input_path);
        apply(&mut project, opts);

        let work = tempfile::tempdir().unwrap();
        let img = work.path().join("img");
        fs::create_dir_all(&img).unwrap();
        for f in fs::read_dir(reference.join("img")).unwrap().flatten() {
            fs::copy(f.path(), img.join(f.file_name())).unwrap();
        }
        let entries = images::refresh_with(&mut project, &img, Some(&legacy_props)).unwrap();
        let metas: Vec<_> = entries.iter().map(|e| e.meta.clone()).collect();
        let doc = latex::generate(&project, &metas);

        let out = reference.join("ref").join(name);
        same(
            name,
            "main.tex",
            &doc.tex,
            &with_standard_babel(&read(out.join("build/main.tex"))),
        );
        let bib_path = out.join("build/references.bib");
        match (&doc.bib, bib_path.exists()) {
            (Some(bib), true) => same(name, "references.bib", bib, &read(bib_path)),
            (None, false) => {}
            (a, b) => panic!("{name}: .bib vorhanden? Rust {} / Java {b}", a.is_some()),
        }
        same(
            name,
            "bibtex-all.bib",
            &bibtex::write_all(&project.sources),
            &read(out.join("bibtex-all.bib")),
        );

        // Nach einem JSON-Rundlauf verlor Java den Typ von Textfeld-Spalten (ADR-003 behoben):
        // Rust muss dann wieder genau die Dateien des ursprünglichen XML-Projekts liefern.
        let (out, header_source) = match *name {
            "beispiel-json" => (
                reference.join("ref/beispiel"),
                reference.join("inputs/Beispielprojekt.xml"),
            ),
            "sonderfaelle-json" => (
                reference.join("ref/sonderfaelle"),
                reference.join("inputs/sonderfaelle.xml"),
            ),
            _ => (out, input_path.clone()),
        };
        let header = java_header(&header_source);
        same(
            name,
            "project.xml",
            &legacy_xml::write(&project),
            &with_header(
                &read(out.join("project.xml")),
                &header,
                project.title(),
                false,
            ),
        );
        same(
            name,
            "project.json",
            &legacy_json::write(&project),
            &with_header(
                &read(out.join("project.json")),
                &header,
                project.title(),
                true,
            ),
        );

        let top: Vec<_> = project.root.children.iter().collect();
        same(
            name,
            "clipboard.xml",
            &clipboard::serialize(&top, &project),
            &read(out.join("clipboard.xml")),
        );

        let mut figures = String::new();
        for e in &entries {
            figures.push_str(&format!("== {}\n{}", e.meta.file_name, e.meta.to_latex()));
        }
        same(
            name,
            "figures.txt",
            &figures,
            &read(out.join("figures.txt")),
        );
    }
}

#[test]
fn clipboard_roundtrip_keeps_structure_and_columns() {
    let reference = reference();
    let project = load(&reference.join("inputs/sonderfaelle.xml"));
    let top: Vec<_> = project.root.children.iter().collect();
    let xml = clipboard::serialize(&top, &project);
    let pasted = clipboard::deserialize(&xml, &project);
    assert!(pasted.new_columns.is_empty());
    assert_eq!(pasted.nodes.len(), project.root.children.len());
    let mut again = project.clone();
    again.root.children = pasted.nodes;
    let top: Vec<_> = again.root.children.iter().collect();
    assert_eq!(clipboard::serialize(&top, &again), xml);
}
