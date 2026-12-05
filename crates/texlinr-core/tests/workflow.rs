//! Integrationstest der Rust-Abläufe von Anfang bis Ende: alte Datei importieren (legt einen
//! Projektordner an), bearbeiten, speichern, wieder öffnen, „Speichern unter“, LaTeX exportieren
//! und – falls TeX installiert ist – das PDF bauen. Die exportierten Dateien müssen dabei Byte
//! für Byte denen der Java-Version entsprechen.

use std::fs;
use std::path::{Path, PathBuf};

use texlinr_core::export;
use texlinr_core::formats::texlinr;
use texlinr_core::latex;
use texlinr_core::model::Project;
use texlinr_core::outline_ops::History;
use texlinr_core::pdf::{compiler, detect};
use texlinr_core::project_dir::{self, ProjectPaths};

const GENERATOR: &str = "TeXlinr-Test";

/// Vergleicht Projekte über die gespeicherte Form (Knoten-IDs werden beim Laden neu vergeben).
#[track_caller]
fn same(a: &Project, b: &Project) {
    assert_eq!(
        texlinr::write(a, GENERATOR).unwrap(),
        texlinr::write(b, GENERATOR).unwrap()
    );
}

fn reference() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../reference")
}

#[test]
fn import_edit_save_open_export_build() {
    let reference = reference();
    let work = tempfile::tempdir().unwrap();

    // 1. Import der Java-Datei in einen neuen Projektordner, mit den verwendeten Bildern.
    let imported = project_dir::import_legacy(
        &reference.join("inputs/Beispielprojekt.xml"),
        Some(&reference.join("img")),
        work.path(),
        "Beispiel",
        GENERATOR,
    )
    .unwrap();
    assert!(imported.warnings.is_empty(), "{:?}", imported.warnings);
    assert!(
        !imported.copied_images.is_empty(),
        "keine Bilder übernommen"
    );
    let paths = imported.paths;
    assert!(paths.project_file().is_file());
    for name in &imported.copied_images {
        assert!(paths.image_dir().join(name).is_file(), "{name} fehlt");
    }
    // Ein zweiter Import in denselben Ordner darf nichts überschreiben.
    assert!(project_dir::import_legacy(
        &reference.join("inputs/Beispielprojekt.xml"),
        None,
        work.path(),
        "Beispiel",
        GENERATOR,
    )
    .is_err());

    // 2. Wieder öffnen liefert genau das importierte Projekt.
    let located = ProjectPaths::locate(&paths.project_file()).unwrap();
    let mut project = project_dir::open(&located).unwrap();
    same(&project, &imported.project);

    // 3. Bearbeiten mit Rückgängig/Wiederholen, speichern, öffnen.
    let original = project.clone();
    let mut history = History::new(&project);
    let first = project.root.children[0].id;
    let outcome = history.new_entry(&mut project, &[first]);
    assert!(outcome.changed);
    assert_ne!(project, original);
    let edited = project.clone();
    history.undo(&mut project);
    assert_eq!(project, original);
    history.redo(&mut project);
    assert_eq!(project, edited);

    project_dir::save(&located, &project, GENERATOR).unwrap();
    same(&project_dir::open(&located).unwrap(), &edited);
    // Die vorherige Fassung liegt als jüngste Sicherung bereit.
    let latest = fs::read_dir(located.backup_dir())
        .unwrap()
        .map(|e| e.unwrap().path())
        .max()
        .unwrap();
    let backup = fs::read_to_string(latest).unwrap();
    same(&texlinr::read(&backup).unwrap(), &original);

    // 4. „Speichern unter“ kopiert Projekt und Bilder in einen neuen Ordner.
    history.undo(&mut project);
    let copy = project_dir::save_as(&located, &project, work.path(), "Kopie", GENERATOR).unwrap();
    same(&project_dir::open(&copy).unwrap(), &original);
    for name in &imported.copied_images {
        assert!(
            copy.image_dir().join(name).is_file(),
            "{name} nicht kopiert"
        );
    }
    assert!(!copy.backup_dir().exists());
    assert!(project_dir::save_as(&located, &project, work.path(), "Kopie", GENERATOR).is_err());

    // 5. LaTeX-Export aus der Kopie: identisch mit der Java-Ausgabe (bis auf die
    // `parskip`-Zeile nach `babel`, ADR-003).
    let entries = project_dir::refresh_images(&copy, &mut project).unwrap();
    let out = work.path().join("export");
    let tex_file = out.join("main.tex");
    assert!(export::conflicts(&project, &entries, &tex_file).is_empty());
    export::write_document(&project, &entries, &copy.image_dir(), &tex_file).unwrap();
    let java = reference.join("ref/beispiel/build");
    let babel = latex::generator::STANDARD_BABEL;
    let expected = fs::read_to_string(java.join("main.tex")).unwrap().replacen(
        babel,
        &format!("{babel}{}", latex::generator::PARSKIP),
        1,
    );
    assert!(
        fs::read_to_string(&tex_file).unwrap() == expected,
        "main.tex weicht von Java ab"
    );
    assert!(
        fs::read(out.join("references.bib")).unwrap()
            == fs::read(java.join("references.bib")).unwrap(),
        "references.bib weicht von Java ab"
    );
    for name in &imported.copied_images {
        assert!(
            out.join("img").join(name).is_file(),
            "{name} nicht exportiert"
        );
    }
    // Ein erneuter Export meldet die vorhandenen Dateien, unveränderte Bilder aber nicht.
    let again = export::conflicts(&project, &entries, &tex_file);
    assert_eq!(again, vec![tex_file.clone(), out.join("references.bib")]);

    // 6. PDF bauen (nur mit TeX). `\today` und rohe Sonderzeichen wie in `tex_build.rs`.
    let tex = detect::detect(None);
    if !tex.found() {
        eprintln!("Keine TeX-Installation gefunden – PDF-Schritt übersprungen.");
        return;
    }
    let source = fs::read_to_string(&tex_file)
        .unwrap()
        .replace("Rust & Tauri", "Rust \\& Tauri")
        .replace("mit 50%}", "mit 50\\%}");
    fs::write(&tex_file, source).unwrap();
    let result = compiler::compile(&tex_file, &tex, None);
    assert!(result.success, "Build fehlgeschlagen: {:?}", result.errors);
    assert!(fs::read(result.pdf.unwrap()).unwrap().starts_with(b"%PDF"));
}
