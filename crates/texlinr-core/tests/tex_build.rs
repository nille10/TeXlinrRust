//! Echter PDF-Build mit der installierten TeX-Distribution.
//!
//! Ist kein TeX installiert, wird der Test übersprungen (mit Hinweis). In CI ohne TeX läuft er
//! also leer durch; lokal und im Entwicklungscontainer baut er die Referenzdokumente wirklich.

use std::fs;
use std::path::Path;

use texlinr_core::pdf::{compiler, detect};

/// Diese Fälle müssen bauen.
const CASES: &[&str] = &[
    "aufbau",
    "beispiel",
    "beispiel-148mm",
    "beispiel-21cm",
    "beispiel-8inch",
    "beispiel-ohne-logo",
    "beispiel-ohne-seitenzahlen",
    "beispiel-ohne-titelseite",
    "beispiel-umbruch",
    "minimal",
];

/// Diese Fälle scheitern auch mit der Java-Version, weil der Inhalt absichtlich rohes LaTeX
/// enthält (Notizen werden nicht escaped; `\glqq` gibt es nur mit babel in der Experten-Vorlage).
/// Sie prüfen, dass Fehler sauber mit Zeilennummer gemeldet werden.
const FAILING: &[(&str, &str)] = &[
    (
        "beispiel-standard",
        "./main.tex:19: Undefined control sequence.",
    ),
    (
        "sonderfaelle",
        "./main.tex:195: Misplaced alignment tab character &.",
    ),
    (
        "sonderfaelle-standard",
        "./main.tex:16: Misplaced alignment tab character &.",
    ),
];

fn copy_case(case: &str, target: &Path) {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../reference");
    let build = root.join("ref").join(case).join("build");
    // Bildunterschriften werden wie in Java absichtlich nicht escaped (man darf dort LaTeX
    // schreiben). Die Referenzdaten enthalten zum Testen der Ausgabe rohe `&` und `%`; für den
    // Build werden sie hier so geschrieben, wie ein Nutzer es tun müsste.
    let tex = fs::read_to_string(build.join("main.tex"))
        .unwrap()
        .replace("Rust & Tauri", "Rust \\& Tauri")
        .replace("mit 50%}", "mit 50\\%}");
    fs::write(target.join("main.tex"), tex).unwrap();
    let bib = build.join("references.bib");
    if bib.exists() {
        fs::copy(&bib, target.join("references.bib")).unwrap();
    }
    let img = target.join("img");
    fs::create_dir_all(&img).unwrap();
    for e in fs::read_dir(root.join("img")).unwrap() {
        let e = e.unwrap();
        let name = e.file_name();
        if name != "figures.properties" {
            fs::copy(e.path(), img.join(name)).unwrap();
        }
    }
}

#[test]
fn builds_reference_documents() {
    let tex = detect::detect(None);
    if !tex.found() {
        eprintln!("Keine TeX-Installation gefunden – Build-Test übersprungen.");
        return;
    }
    for case in CASES {
        let dir = tempfile::tempdir().unwrap();
        copy_case(case, dir.path());
        let main = dir.path().join("main.tex");
        let result = compiler::compile(&main, &tex, None);
        assert!(
            result.success,
            "{case}: Build fehlgeschlagen: {:?}",
            result.errors
        );
        let pdf = result.pdf.expect("PDF-Pfad");
        let bytes = fs::read(&pdf).unwrap();
        assert!(bytes.starts_with(b"%PDF"), "{case}: keine PDF-Datei");

        // Zweiter Lauf ohne Änderung nutzt die vorhandenen Hilfsdateien und klappt ebenso.
        let again = compiler::compile(&main, &tex, None);
        assert!(again.success, "{case}: zweiter Build fehlgeschlagen");
    }
    for (case, first_error) in FAILING {
        let dir = tempfile::tempdir().unwrap();
        copy_case(case, dir.path());
        let result = compiler::compile(&dir.path().join("main.tex"), &tex, None);
        assert!(!result.success, "{case}: Build sollte scheitern");
        assert_eq!(
            result.errors.first().map(String::as_str),
            Some(*first_error),
            "{case}"
        );
        assert!(!result.log.is_empty(), "{case}: Log fehlt");
    }
}
