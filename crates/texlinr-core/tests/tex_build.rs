//! Echter PDF-Build mit der installierten TeX-Distribution, verglichen mit der Java-Version.
//!
//! Für jeden Referenzfall unter `reference/ref/*/build/main.tex` liegt in `pdf-result.txt` das
//! Ergebnis des Java-Compilers (`OK` oder `FEHLER` plus Fehlerzeilen) und bei Erfolg in `pdf.txt`
//! der Text des Java-PDFs (`pdftotext -layout`). Beides erzeugt `reference/java-harness/pdf-ref.sh`.
//!
//! Ist kein TeX installiert, wird der Test übersprungen (mit Hinweis). Der Textvergleich hängt von
//! den Paketversionen der TeX-Distribution ab, mit der die Referenz erzeugt wurde; er läuft daher
//! nur mit `TEXLINR_PDF_TEXT=1` (und vorhandenem `pdftotext`). Sonst werden Erfolg und
//! Fehlerliste verglichen.

use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

use texlinr_core::pdf::{compiler, detect};

fn reference() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../reference")
}

/// Alle Fälle mit erzeugter `main.tex` und Java-Ergebnis.
fn cases() -> Vec<String> {
    let mut out: Vec<String> = fs::read_dir(reference().join("ref"))
        .unwrap()
        .filter_map(|e| {
            let e = e.unwrap();
            let p = e.path();
            (p.join("build/main.tex").exists() && p.join("pdf-result.txt").exists())
                .then(|| e.file_name().to_string_lossy().into_owned())
        })
        .collect();
    out.sort();
    out
}

/// Kopiert einen Fall wie `pdf-ref.sh` in ein leeres Verzeichnis.
fn copy_case(case: &str, target: &Path) {
    let root = reference();
    let build = root.join("ref").join(case).join("build");
    // Bildunterschriften werden wie in Java absichtlich nicht escaped (man darf dort LaTeX
    // schreiben). Die Referenzdaten enthalten zum Testen der Ausgabe rohe `&` und `%`; für den
    // Build werden sie hier so geschrieben, wie ein Nutzer es tun müsste. `\today` wird
    // festgelegt, damit der Text unabhängig vom Tag vergleichbar ist.
    let tex = fs::read_to_string(build.join("main.tex"))
        .unwrap()
        .replace("Rust & Tauri", "Rust \\& Tauri")
        .replace("mit 50%}", "mit 50\\%}")
        .replace("\\today", "1. Januar 2026");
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

fn pdftotext(pdf: &Path) -> Option<String> {
    std::env::var_os("TEXLINR_PDF_TEXT").filter(|v| v == "1")?;
    let out = Command::new("pdftotext")
        .arg("-layout")
        .arg(pdf)
        .arg("-")
        .output()
        .ok()?;
    out.status
        .success()
        .then(|| String::from_utf8_lossy(&out.stdout).into_owned())
}

#[test]
fn builds_reference_documents_like_java() {
    let tex = detect::detect(None);
    if !tex.found() {
        eprintln!("Keine TeX-Installation gefunden – Build-Test übersprungen.");
        return;
    }
    let all = cases();
    assert!(all.len() >= 10, "Referenzfälle fehlen: {all:?}");
    let mut text_compared = 0;
    for case in &all {
        let dir_ref = reference().join("ref").join(case);
        let expected = fs::read_to_string(dir_ref.join("pdf-result.txt")).unwrap();
        let mut lines = expected.lines();
        let java_ok = lines.next() == Some("OK");
        let java_errors: Vec<&str> = lines.collect();

        let dir = tempfile::tempdir().unwrap();
        copy_case(case, dir.path());
        let main = dir.path().join("main.tex");
        let result = compiler::compile(&main, &tex, None);
        assert_eq!(
            result.success, java_ok,
            "{case}: Erfolg weicht von Java ab, Fehler: {:?}",
            result.errors
        );
        if !java_ok {
            assert_eq!(result.errors, java_errors, "{case}: Fehlerliste");
            assert!(!result.log.is_empty(), "{case}: Log fehlt");
            continue;
        }
        let pdf = result.pdf.expect("PDF-Pfad");
        assert!(
            fs::read(&pdf).unwrap().starts_with(b"%PDF"),
            "{case}: keine PDF-Datei"
        );
        if let Some(text) = pdftotext(&pdf) {
            let java = fs::read_to_string(dir_ref.join("pdf.txt")).unwrap();
            assert!(text == java, "{case}: PDF-Text weicht von Java ab");
            text_compared += 1;
        }

        // Zweiter Lauf ohne Änderung nutzt die vorhandenen Hilfsdateien und klappt ebenso.
        let again = compiler::compile(&main, &tex, None);
        assert!(again.success, "{case}: zweiter Build fehlgeschlagen");
    }
    eprintln!(
        "{} Fälle gebaut, {text_compared} PDF-Texte verglichen.",
        all.len()
    );
}

/// Leere Felder der Titelseite, Platzhalter in eckigen Klammern und `\glqq` in der
/// Standard-Vorlage dürfen den Build nicht brechen (ADR-003; die Java-Version brach hier mit „There's no line here to end“ bzw.
/// „Missing number“ ab).
#[test]
fn title_page_fields_and_german_quotes_build() {
    use texlinr_core::latex;
    use texlinr_core::model::{LatexExportMode, OutlineNode, Project};

    let mut project = Project::new("Arbeit");
    project
        .root
        .children
        .push(OutlineNode::new(1, "Einleitung"));
    let f = &mut project.formalities;
    f.mode = LatexExportMode::Expert;
    f.cover_page = true;
    f.metadata.fachbereich = String::new();
    f.metadata.abteilung = String::new();
    f.metadata.ort = String::new();
    f.metadata.autoren = vec![String::new(), "[Vorname Nachname]".into()];
    f.metadata.betreuer = vec!["[Prof. Dr. X]".into(), " ".into()];
    let doc = latex::generate(&project, &[]);
    assert!(doc.tex.contains("{\\large \t\\mbox{} }\\\\"), "{}", doc.tex);
    assert!(doc
        .tex
        .contains("Vorgelegt von\\\\\n\\mbox{} \\\\\n{}[Vorname Nachname] \\\\\n"));
    assert!(doc
        .tex
        .contains("Betreut von\\\\ {}[Prof. Dr. X] \\\\ \\mbox{}\n"));

    // Die Standard-Vorlage lädt deutsches babel (ADR-003), `\glqq` funktioniert also auch dort.
    project.root.children[0].content = "\\glqq Zitat\\grqq{}".into();
    project.formalities.mode = LatexExportMode::Standard;
    let standard = latex::generate(&project, &[]);
    assert!(standard.tex.contains("\\usepackage[ngerman]{babel}"));

    let tex = detect::detect(None);
    if !tex.found() {
        eprintln!("Keine TeX-Installation gefunden – Build übersprungen.");
        return;
    }
    for (mode, doc) in [("Experte", doc), ("Standard", standard)] {
        let dir = tempfile::tempdir().unwrap();
        let main = dir.path().join("main.tex");
        fs::write(&main, &doc.tex).unwrap();
        let result = compiler::compile(&main, &tex, None);
        assert!(
            result.success,
            "{mode}: Build fehlgeschlagen: {:?}",
            result.errors
        );
    }
}

/// SyncTeX mit echtem pdflatex: Jede Notizzeile wird im PDF gefunden, und ein Klick auf die
/// gefundene Stelle führt zurück zu genau diesem Eintrag und dieser Zeile.
#[test]
fn synctex_round_trip_between_entries_and_pdf() {
    use texlinr_core::latex;
    use texlinr_core::model::{LatexExportMode, OutlineNode, Project};
    use texlinr_core::pdf::SyncTex;

    let tex = detect::detect(None);
    if !tex.found() {
        eprintln!("Keine TeX-Installation gefunden – Test übersprungen.");
        return;
    }
    for mode in [LatexExportMode::Standard, LatexExportMode::Expert] {
        let mut project = Project::new("Arbeit");
        let mut a = OutlineNode::new(1, "Einleitung");
        a.content = "Erste Zeile der Einleitung.\nZweite Zeile, die ein wenig länger ist.\n\nNeuer Absatz mit $x^2$.".into();
        let mut b = OutlineNode::new(2, "Unterpunkt");
        b.content = "Text im Unterpunkt.".into();
        a.children.push(b);
        let mut c = OutlineNode::new(3, "Schluss");
        c.content = "Letzter Satz.".into();
        project.root.children.push(a);
        project.root.children.push(c);
        project.formalities.mode = mode;
        let doc = latex::generate(&project, &[]);

        let dir = tempfile::tempdir().unwrap();
        let main = dir.path().join("main.tex");
        fs::write(&main, &doc.tex).unwrap();
        let result = compiler::compile(&main, &tex, None);
        assert!(result.success, "{mode:?}: {:?}", result.errors);
        let sync = SyncTex::load_for(&result.pdf.unwrap()).unwrap();

        for (node, lines) in [
            (1, vec![None, Some(0), Some(1), Some(3)]),
            (2, vec![None, Some(0)]),
            (3, vec![Some(0)]),
        ] {
            for line in lines {
                let tex_line = doc.map.tex_line(node, line).unwrap();
                let at = sync.view("main.tex", tex_line).unwrap_or_else(|| {
                    panic!("{mode:?}: Eintrag {node}, Zeile {line:?} nicht im PDF")
                });
                assert!(at.width > 0.0 && at.height > 0.0, "{at:?}");
                // Klick etwas rechts vom Anfang der Stelle, auf halber Höhe.
                let back = sync
                    .edit("main.tex", at.page, at.x + 2.0, at.y + at.height / 2.0)
                    .and_then(|l| doc.map.locate(l))
                    .unwrap();
                assert_eq!(back.node, node, "{mode:?}: Zeile {line:?} → {back:?}");
                assert_eq!(back.line, line, "{mode:?}: Eintrag {node}");
            }
        }
    }
}
