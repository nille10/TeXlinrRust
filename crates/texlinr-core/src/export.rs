//! Schreiben eines kompletten LaTeX-Dokuments in einen Ordner (Java: `LATEXParser.exportTo`).
//!
//! Neben die `.tex`-Datei kommen `references.bib` (wenn es brauchbare Quellen gibt) und der
//! Ordner `img/` mit allen Bildern des Projekts. Die Java-Version hat dabei ungefragt
//! überschrieben; [`conflicts`] liefert deshalb vorher die Dateien, die ersetzt würden, damit
//! die Oberfläche nachfragen kann (ADR-003).

use std::fs;
use std::path::{Path, PathBuf};

use crate::error::{CoreError, CoreResult};
use crate::filesystem::write_atomic;
use crate::images::{self, ImageEntry, FOLDER_NAME};
use crate::latex::generator::{generate, BIB_FILE};
use crate::latex::SourceMap;
use crate::model::{ImageMeta, Project};

/// Bilder, die beim Export verwendet werden (in der Reihenfolge der Bibliothek).
fn metas(entries: &[ImageEntry]) -> Vec<ImageMeta> {
    entries.iter().map(|e| e.meta.clone()).collect()
}

fn bib_path(dir: &Path) -> PathBuf {
    dir.join(format!("{BIB_FILE}.bib"))
}

/// Dateien, die ein Export nach `tex_file` überschreiben würde: die `.tex`-Datei selbst,
/// `references.bib` und Bilder in `img/`, deren Inhalt sich unterscheidet (gleiche Größe und
/// Änderungszeit gelten wie beim Kopieren als unverändert).
pub fn conflicts(project: &Project, entries: &[ImageEntry], tex_file: &Path) -> Vec<PathBuf> {
    let mut result = Vec::new();
    if tex_file.exists() {
        result.push(tex_file.to_path_buf());
    }
    let Some(dir) = tex_file.parent() else {
        return result;
    };
    let doc = generate(project, &metas(entries));
    let bib = bib_path(dir);
    if doc.bib.is_some() && bib.exists() {
        result.push(bib);
    }
    let img = dir.join(FOLDER_NAME);
    for e in entries {
        let target = img.join(&e.meta.file_name);
        if let Ok(md) = fs::metadata(&target) {
            if !images::is_unchanged_copy(&md, e) {
                result.push(target);
            }
        }
    }
    result
}

/// Schreibt `.tex`, `.bib` und die Bilder und liefert, welche Zeilen zu welchem Eintrag gehören. `entries` stammen aus einem frischen
/// [`images::refresh`] des Bilderordners `image_dir`.
pub fn write_document(
    project: &Project,
    entries: &[ImageEntry],
    image_dir: &Path,
    tex_file: &Path,
) -> CoreResult<SourceMap> {
    let dir = tex_file
        .parent()
        .ok_or_else(|| CoreError::InvalidData("Ungültiger Zielpfad.".into()))?;
    fs::create_dir_all(dir).map_err(|e| CoreError::io(dir, e))?;
    images::copy_images_to(entries, image_dir, dir)?;
    let doc = generate(project, &metas(entries));
    if let Some(bib) = &doc.bib {
        write_atomic(&bib_path(dir), bib.as_bytes())?;
    }
    write_atomic(tex_file, doc.tex.as_bytes())?;
    Ok(doc.map)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::{OutlineNode, SourceEntry, SourceField, SourceType};

    fn project() -> Project {
        let mut p = Project::new("Arbeit");
        let mut a = OutlineNode::new(1, "Einleitung");
        a.content = "Siehe \\fig:bild und \\cite:knuth".into();
        p.root.children.push(a);
        let mut s = SourceEntry::new(SourceType::Book);
        s.set_key("knuth");
        s.set(SourceField::Author, "Knuth, Donald");
        s.set(SourceField::Title, "The TeXbook");
        s.set(SourceField::Year, "1984");
        s.set(SourceField::Publisher, "Addison-Wesley");
        p.sources.push(s);
        p
    }

    #[test]
    fn writes_tex_bib_and_images_and_reports_conflicts() {
        let dir = tempfile::tempdir().unwrap();
        let img = dir.path().join("projekt").join("img");
        fs::create_dir_all(&img).unwrap();
        fs::write(img.join("bild.png"), b"png").unwrap();
        let mut p = project();
        let entries = images::refresh(&mut p, &img).unwrap();
        assert_eq!(entries[0].meta.label, "fig:bild");

        let out = dir.path().join("export").join("arbeit.tex");
        assert!(conflicts(&p, &entries, &out).is_empty());
        write_document(&p, &entries, &img, &out).unwrap();
        let tex = fs::read_to_string(&out).unwrap();
        assert!(tex.contains("\\includegraphics[width=1\\textwidth]{img/bild.png}"));
        assert!(tex.contains("\\cite{knuth}"));
        assert!(out.with_file_name("references.bib").exists());
        assert_eq!(
            fs::read(out.with_file_name("img").join("bild.png")).unwrap(),
            b"png"
        );

        // Zweiter Export: .tex und .bib würden ersetzt, das unveränderte Bild nicht.
        let c = conflicts(&p, &entries, &out);
        assert_eq!(c, vec![out.clone(), out.with_file_name("references.bib")]);

        // Ein fremdes Bild gleichen Namens wird gemeldet.
        fs::write(out.with_file_name("img").join("bild.png"), b"anders").unwrap();
        assert_eq!(conflicts(&p, &entries, &out).len(), 3);
    }
}
