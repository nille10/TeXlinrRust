//! Import von `.bib`-Dateien in die Quellen: die Beispieldatei aus der Anfrage, Schutz
//! vorhandener Quellen, Fehlerberichte für kaputte Einträge und der Rückweg über den Export.

use std::fs;
use std::path::Path;

use texlinr_core::latex::bib_import::{append, decode, import, BibImport};
use texlinr_core::latex::bibtex;
use texlinr_core::model::{SourceEntry, SourceField as F, SourceType};

fn fixture() -> String {
    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/beispiel-literatur.bib");
    decode(&fs::read(path).unwrap()).unwrap().0
}

fn find<'a>(r: &'a BibImport, key: &str) -> &'a SourceEntry {
    r.added.iter().find(|e| e.key == key).unwrap()
}

fn messages(issues: &[texlinr_core::latex::bib_import::ImportIssue]) -> Vec<String> {
    issues
        .iter()
        .map(|i| format!("{}@{}: {}", i.key, i.line, i.message))
        .collect()
}

#[test]
fn imports_the_example_file() {
    let r = import(&fixture(), &[]).unwrap();
    let keys: Vec<&str> = r.added.iter().map(|e| e.key.as_str()).collect();
    assert_eq!(
        keys,
        [
            "knuth1984",
            "lamport1994",
            "einstein1905",
            "turing1936",
            "shannon1948",
            "vaswani2017",
            "mustermann2020",
            "ctan"
        ]
    );
    assert!(r.invalid.is_empty(), "{:?}", messages(&r.invalid));
    assert!(r.skipped.is_empty());

    let knuth = find(&r, "knuth1984");
    assert_eq!(knuth.source_type, SourceType::Book);
    assert_eq!(knuth.get(F::Author), "Donald E. Knuth");
    assert_eq!(knuth.get(F::Title), "The {TeX}book");
    assert_eq!(knuth.get(F::Publisher), "Addison-Wesley");
    assert_eq!(knuth.get(F::Address), "Reading, MA");
    assert_eq!(knuth.get(F::Year), "1984");
    // Eigener Schlüssel: Änderungen an Autor/Jahr dürfen ihn nicht umbenennen.
    assert!(knuth.auto_key.is_empty());

    let lamport = find(&r, "lamport1994");
    assert_eq!(
        lamport.get(F::Title),
        "{LaTeX}: A Document Preparation System"
    );
    assert_eq!(lamport.get(F::Edition), "2");

    let einstein = find(&r, "einstein1905");
    assert_eq!(einstein.source_type, SourceType::Article);
    assert_eq!(einstein.get(F::Title), "Zur Elektrodynamik bewegter Körper");
    assert_eq!(einstein.get(F::Journal), "Annalen der Physik");
    assert_eq!(einstein.get(F::Volume), "17");
    assert_eq!(einstein.get(F::Number), "10");
    assert_eq!(einstein.get(F::Pages), "891–921");

    let turing = find(&r, "turing1936");
    assert_eq!(
        turing.get(F::Title),
        "On Computable Numbers, with an Application to the {Entscheidungsproblem}"
    );
    assert_eq!(turing.get(F::Volume), "s2-42");

    let vaswani = find(&r, "vaswani2017");
    assert_eq!(vaswani.source_type, SourceType::Conference);
    let authors: Vec<&str> = vaswani.get(F::Author).lines().collect();
    assert_eq!(authors.len(), 8);
    assert_eq!(authors[6], "Łukasz Kaiser");
    assert_eq!(authors[7], "Illia Polosukhin");
    assert_eq!(
        vaswani.get(F::Booktitle),
        "Advances in Neural Information Processing Systems"
    );

    let thesis = find(&r, "mustermann2020");
    assert_eq!(thesis.source_type, SourceType::Thesis);
    assert_eq!(thesis.get(F::ThesisKind), "Dissertation");
    assert_eq!(thesis.get(F::School), "Universität Musterstadt");
    assert_eq!(
        thesis.get(F::Title),
        "Numerische Verfahren für partielle Differentialgleichungen"
    );

    let ctan = find(&r, "ctan");
    assert_eq!(ctan.source_type, SourceType::Misc);
    assert!(ctan.corporate_author);
    assert_eq!(ctan.get(F::Author), "CTAN");
    assert_eq!(
        ctan.get(F::Title),
        "The Comprehensive {TeX} Archive Network"
    );
    assert_eq!(ctan.get(F::Url), "https://ctan.org");
    assert_eq!(ctan.get(F::Accessed), "14.12.2026");
    assert_eq!(ctan.get(F::Note), "");

    // Nur ein Hinweis: „Konferenzbeitrag“ hat in TeXlinr kein Feld „Band“.
    assert_eq!(
        messages(&r.notes),
        ["vaswani2017@58: Die Art „Konferenzbeitrag“ hat in TeXlinr kein Feld für: Band; nicht übernommen."]
    );
    for e in &r.added {
        assert!(e.missing_required().is_empty(), "{}", e.key);
    }
}

#[test]
fn export_after_import_is_stable() {
    let first = import(&fixture(), &[]).unwrap().added;
    let bib = bibtex::write_all(&first);
    assert!(bib.contains("@phdthesis{mustermann2020,"));
    assert!(bib.contains("pages   = {891--921}"));
    assert!(bib.contains("author       = {{CTAN}}"));
    assert!(bib.contains("howpublished = {\\url{https://ctan.org}}"));
    assert!(bib.contains("note         = {Abgerufen am: 14.12.2026}"));
    let again = import(&bib, &[]).unwrap();
    assert!(again.invalid.is_empty(), "{:?}", messages(&again.invalid));
    assert_eq!(bibtex::write_all(&again.added), bib);
}

#[test]
fn never_overwrites_existing_sources() {
    let mut project = vec![SourceEntry::new(SourceType::Book)];
    project[0].key = "Knuth1984".into(); // andere Schreibweise: gilt trotzdem als vergeben
    project[0].set(F::Title, "Eigener Titel");
    let before = project.clone();

    let r = import(&fixture(), &project).unwrap();
    assert_eq!(r.added.len(), 7);
    assert_eq!(
        messages(&r.skipped),
        ["knuth1984@8: Schlüssel ist im Projekt schon vergeben; die vorhandene Quelle bleibt unverändert."]
    );
    assert_eq!(append(&mut project, r), Some(1));
    assert_eq!(project.len(), 8);
    assert_eq!(project[0], before[0]);

    // Zweiter Import derselben Datei: nichts kommt hinzu, nichts ändert sich.
    let before = project.clone();
    let r = import(&fixture(), &project).unwrap();
    assert!(r.added.is_empty());
    assert_eq!(r.skipped.len(), 8);
    assert_eq!(append(&mut project, r), None);
    assert_eq!(project, before);
}

#[test]
fn reports_broken_entries_and_keeps_the_good_ones() {
    let text = r#"
@string{aw = "Addison-" # "Wesley"}
@comment{ nichts @book{versteckt, title={x}} }
% @book{auskommentiert, title = {x}}

@book{gut1,
  author = "Hans M{\"u}ller",   % Kommentar hinter dem Feld
  title = "Ein {"}Zitat{"} und {Klammern}",
  publisher = aw,
  year = 1999,
}

@book{ohnekomma
  title = {x}
}

@article{offen,
  title = {Nicht geschlossen,
  year = {2000}
}

@article{doppelt, title = {a}, title = {b}, journal = {J}, year = {1}}

@misc{gut2, title = {Zweimal}}
@misc{GUT2, title = {Zweimal, anders geschrieben}}

@book{fehlt = {x}}

@book{M{\"u}ller2020, title = {Umlaut im Schlüssel}}

@book{abk, title = unbekannt}

@book{gut3(x), title = {Schlüssel mit Klammer}}

@online(gut4, title = {Runde Klammern}, url = {https://example.org/a\_b}, urldate = {2026-01-02})

@book{letzter, title = {Ohne Ende}
"#;
    let r = import(text, &[]).unwrap();
    let keys: Vec<&str> = r.added.iter().map(|e| e.key.as_str()).collect();
    assert_eq!(keys, ["gut1", "gut2", "gut4"]);

    let gut1 = &r.added[0];
    assert_eq!(gut1.get(F::Author), "Hans Müller");
    assert_eq!(gut1.get(F::Title), "Ein \"Zitat\" und {Klammern}");
    assert_eq!(gut1.get(F::Publisher), "Addison-Wesley");
    assert_eq!(gut1.get(F::Year), "1999");

    let gut4 = &r.added[2];
    assert_eq!(gut4.source_type, SourceType::Website);
    assert_eq!(gut4.get(F::Url), "https://example.org/a_b");
    assert_eq!(gut4.get(F::Accessed), "02.01.2026");

    assert_eq!(
        messages(&r.invalid),
        [
            "ohnekomma@13: Nach dem Schlüssel „ohnekomma“ fehlt ein Komma, gefunden: „t“.",
            "offen@18: Eintrag „offen“ ist nicht mit „}“ abgeschlossen, bevor der nächste Eintrag beginnt (Zeile 22). Vermutlich ist im Feld „title“ eine Klammer nicht geschlossen.",
            "doppelt@22: Feld „title“ steht doppelt im Eintrag (zuerst in Zeile 22).",
            "@27: @book-Eintrag ohne Zitierschlüssel („fehlt“ ist ein Feldname).",
            "M@29: Zitierschlüssel „M…“ enthält „{“; Schlüssel dürfen keine Klammern, Anführungszeichen, # oder % enthalten.",
            "abk@31: Feld „title“: „unbekannt“ ist keine bekannte Abkürzung (@string). Fehlen Klammern um den Wert?",
            "gut3@33: Zitierschlüssel „gut3…“ enthält „(“; Schlüssel dürfen keine Klammern, Anführungszeichen, # oder % enthalten.",
            "letzter@37: Eintrag „letzter“ ist nicht mit „}“ abgeschlossen.",
        ]
    );
    assert_eq!(
        messages(&r.skipped),
        ["GUT2@25: Schlüssel kommt in der Datei schon in Zeile 24 vor; nur der erste Eintrag wird übernommen."]
    );
}

#[test]
fn rejects_files_without_entries() {
    assert!(import("Das ist keine Literaturdatenbank.\n", &[]).is_err());
    assert!(import("% nur ein Kommentar\n@comment{x}\n@string{a = {b}}", &[]).is_err());
    assert!(decode(b"\x89PNG\r\n\x1a\n\0\0\0").is_err());
}

#[test]
fn keys_texlinr_does_not_allow_are_reported() {
    let r = import("@book{smith/2020, title = {x}}", &[]).unwrap();
    assert!(r.added.is_empty());
    assert_eq!(r.invalid.len(), 1);
    assert!(r.invalid[0]
        .message
        .starts_with("Zitierschlüssel „smith/2020“ ist in TeXlinr nicht erlaubt"));
}

#[test]
fn unclosed_brace_before_next_entry_is_found() {
    let text = "@article{a,\n  title = {Offen,\n  year = 2000\n\n@book{b, title = {Gut}}\n";
    let r = import(text, &[]).unwrap();
    assert_eq!(r.added.len(), 1);
    assert_eq!(r.added[0].key, "b");
    assert_eq!(
        messages(&r.invalid),
        ["a@2: Feld „title“: Klammer wird nicht geschlossen (der nächste Eintrag beginnt in Zeile 5)."]
    );
}
