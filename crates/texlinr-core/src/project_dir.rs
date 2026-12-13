//! Projektordner (ADR-001): anlegen, öffnen, speichern mit Sicherung, alte Projekte importieren.
//!
//! ```text
//! <Projekt>/
//! ├── projekt.texlinr
//! ├── img/
//! └── .texlinr/{build,backup}/
//! ```

use std::fs;
use std::path::{Path, PathBuf};

use crate::error::{CoreError, CoreResult};
use crate::filesystem::write_atomic;
use crate::formats::texlinr::PROJECT_FILE;
use crate::formats::{legacy_json, legacy_xml, properties, texlinr, ImportWarnings};
use crate::images::{self, FOLDER_NAME};
use crate::model::{OutlineNode, Project};

/// Verwaltungsordner der App im Projekt.
pub const APP_DIR: &str = ".texlinr";
/// Anzahl der aufbewahrten Sicherungen.
pub const MAX_BACKUPS: usize = 5;

/// Pfade eines Projektordners.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ProjectPaths {
    pub root: PathBuf,
}

impl ProjectPaths {
    pub fn new(root: impl Into<PathBuf>) -> Self {
        ProjectPaths { root: root.into() }
    }

    pub fn project_file(&self) -> PathBuf {
        self.root.join(PROJECT_FILE)
    }

    pub fn image_dir(&self) -> PathBuf {
        self.root.join(FOLDER_NAME)
    }

    pub fn build_dir(&self) -> PathBuf {
        self.root.join(APP_DIR).join("build")
    }

    pub fn backup_dir(&self) -> PathBuf {
        self.root.join(APP_DIR).join("backup")
    }

    /// Findet den Projektordner zu einem gewählten Ordner oder einer `projekt.texlinr`.
    pub fn locate(path: &Path) -> CoreResult<Self> {
        let root = if path.is_file() {
            if path.file_name().and_then(|n| n.to_str()) != Some(PROJECT_FILE)
                && path.extension().and_then(|e| e.to_str()) != Some("texlinr")
            {
                return Err(CoreError::InvalidData(
                    "Bitte einen Projektordner oder eine Datei „projekt.texlinr“ wählen.".into(),
                ));
            }
            path.parent().map(Path::to_path_buf).unwrap_or_default()
        } else {
            path.to_path_buf()
        };
        let paths = ProjectPaths::new(root);
        if !paths.project_file().is_file() {
            return Err(CoreError::InvalidData(format!(
                "Im Ordner „{}“ liegt keine Projektdatei „{PROJECT_FILE}“.",
                paths.root.display()
            )));
        }
        Ok(paths)
    }
}

/// Legt einen neuen Projektordner `<parent>/<name>` an.
pub fn create(
    parent: &Path,
    name: &str,
    project: &Project,
    generator: &str,
) -> CoreResult<ProjectPaths> {
    let name = crate::java::trim(name);
    if name.is_empty() || !images::is_plain_file_name(name) {
        return Err(CoreError::InvalidData(
            "Bitte einen gültigen Projektnamen ohne / \\ : angeben.".into(),
        ));
    }
    let root = parent.join(name);
    if root.exists()
        && fs::read_dir(&root)
            .map(|mut d| d.next().is_some())
            .unwrap_or(true)
    {
        return Err(CoreError::AlreadyExists { path: root });
    }
    let paths = ProjectPaths::new(root);
    fs::create_dir_all(paths.image_dir()).map_err(|e| CoreError::io(paths.image_dir(), e))?;
    save(&paths, project, generator)?;
    Ok(paths)
}

/// „Speichern unter“: legt `<parent>/<name>` an, schreibt den aktuellen Stand hinein und
/// kopiert die Bilder mit. Build- und Sicherungsordner werden nicht kopiert.
pub fn save_as(
    paths: &ProjectPaths,
    project: &Project,
    parent: &Path,
    name: &str,
    generator: &str,
) -> CoreResult<ProjectPaths> {
    let target = create(parent, name, project, generator)?;
    let source = paths.image_dir();
    if source.is_dir() {
        let dest = target.image_dir();
        for entry in fs::read_dir(&source).map_err(|e| CoreError::io(&source, e))? {
            let entry = entry.map_err(|e| CoreError::io(&source, e))?;
            let path = entry.path();
            if path.is_file() {
                let to = dest.join(entry.file_name());
                fs::copy(&path, &to).map_err(|e| CoreError::io(&to, e))?;
                images::copy_mtime(&path, &to);
            }
        }
    }
    Ok(target)
}

pub fn open(paths: &ProjectPaths) -> CoreResult<Project> {
    let file = paths.project_file();
    let text = fs::read_to_string(&file).map_err(|e| CoreError::io(&file, e))?;
    texlinr::read(&text)
}

/// Speichert atomar; die bisherige Datei wandert vorher nach `.texlinr/backup/`.
pub fn save(paths: &ProjectPaths, project: &Project, generator: &str) -> CoreResult<()> {
    let text = texlinr::write(project, generator)?;
    let file = paths.project_file();
    if file.is_file() {
        if let Err(e) = backup(paths) {
            tracing::warn!(error = %e, "Sicherung der Projektdatei fehlgeschlagen");
        }
    }
    write_atomic(&file, text.as_bytes())
}

fn backup(paths: &ProjectPaths) -> CoreResult<()> {
    let dir = paths.backup_dir();
    fs::create_dir_all(&dir).map_err(|e| CoreError::io(&dir, e))?;
    let stamp = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_millis())
        .unwrap_or(0);
    let target = dir.join(format!("projekt-{stamp}.texlinr"));
    fs::copy(paths.project_file(), &target).map_err(|e| CoreError::io(&target, e))?;
    let mut backups: Vec<PathBuf> = fs::read_dir(&dir)
        .map_err(|e| CoreError::io(&dir, e))?
        .flatten()
        .map(|e| e.path())
        .filter(|p| p.extension().and_then(|e| e.to_str()) == Some("texlinr"))
        .collect();
    backups.sort();
    while backups.len() > MAX_BACKUPS {
        let _ = fs::remove_file(backups.remove(0));
    }
    Ok(())
}

/// Liest eine alte `.xml`- oder `.json`-Datei. Eine `.json` im neuen Format (mit
/// `schemaVersion`, wie in `projekt.texlinr`) wird mit dem Leser des neuen Formats gelesen.
pub fn read_legacy(file: &Path) -> CoreResult<(Project, ImportWarnings)> {
    let text = fs::read_to_string(file).map_err(|e| CoreError::io(file, e))?;
    match file
        .extension()
        .and_then(|e| e.to_str())
        .map(str::to_lowercase)
        .as_deref()
    {
        Some("json") if is_new_format(&text) => Ok((texlinr::read(&text)?, Vec::new())),
        Some("json") => legacy_json::read(&text),
        Some("xml") => legacy_xml::read(&text),
        _ => Err(CoreError::InvalidData(
            "Bitte eine .xml- oder .json-Datei wählen.".into(),
        )),
    }
}

/// Ob der Text ein JSON-Objekt mit dem Feld `schemaVersion` auf oberster Ebene ist.
fn is_new_format(text: &str) -> bool {
    serde_json::from_str::<serde_json::Map<String, serde_json::Value>>(
        text.trim_start_matches('\u{feff}'),
    )
    .is_ok_and(|m| m.contains_key("schemaVersion"))
}

/// Ergebnis eines Imports.
#[derive(Debug)]
pub struct ImportResult {
    pub paths: ProjectPaths,
    pub project: Project,
    pub warnings: ImportWarnings,
    pub copied_images: Vec<String>,
}

/// Importiert eine Datei der Java-Version in einen neuen Projektordner. Aus dem alten
/// Bilderordner werden nur die Bilder übernommen, die im Text (`\fig:`) oder als Logo
/// verwendet werden, samt ihren Angaben aus `figures.properties`.
pub fn import_legacy(
    file: &Path,
    old_image_dir: Option<&Path>,
    parent: &Path,
    name: &str,
    generator: &str,
) -> CoreResult<ImportResult> {
    let (mut project, mut warnings) = read_legacy(file)?;
    let mut used = Vec::new();
    if let Some(dir) = old_image_dir.filter(|d| d.is_dir()) {
        let props = fs::read_to_string(dir.join("figures.properties"))
            .map(|t| properties::parse(&t))
            .unwrap_or_default();
        let mut scratch = Project::default();
        let entries = images::refresh_with_readonly(&mut scratch, dir, Some(&props))?;
        for e in entries {
            if is_label_used(&project, &e.meta.label) {
                used.push(e);
            }
        }
    }
    let paths = create(parent, name, &project, generator)?;
    let mut copied = Vec::new();
    for e in &used {
        let source = old_image_dir.unwrap().join(&e.meta.file_name);
        let target = paths.image_dir().join(&e.meta.file_name);
        match fs::copy(&source, &target) {
            Ok(_) => {
                project.images.push(e.meta.clone());
                copied.push(e.meta.file_name.clone());
            }
            Err(err) => warnings.push(format!(
                "Das Bild „{}“ konnte nicht kopiert werden: {err}",
                e.meta.file_name
            )),
        }
    }
    save(&paths, &project, generator)?;
    Ok(ImportResult {
        paths,
        project,
        warnings,
        copied_images: copied,
    })
}

fn is_label_used(project: &Project, label: &str) -> bool {
    if label.is_empty() {
        return false;
    }
    if project.formalities.logo_label == label {
        return true;
    }
    fn walk(n: &OutlineNode, needle: &str) -> bool {
        contains_reference(&n.content, needle) || n.children.iter().any(|c| walk(c, needle))
    }
    walk(&project.root, label)
}

/// `\label` im Text, gefolgt von einem Zeichen, das nicht zum Label gehört.
fn contains_reference(text: &str, label: &str) -> bool {
    let needle = format!("\\{label}");
    let mut from = 0;
    while let Some(pos) = text[from..].find(&needle) {
        let start = from + pos;
        let end = start + needle.len();
        let before_ok =
            start == 0 || !text[..start].ends_with('\\') || text[..start].ends_with("\\\\\\");
        let after_ok = text[end..]
            .chars()
            .next()
            .is_none_or(|c| !(c.is_ascii_alphanumeric() || matches!(c, ':' | '_' | '-')));
        if before_ok && after_ok {
            return true;
        }
        from = start + 1;
    }
    false
}

/// Ordner `img/` neben einer alten Projektdatei, falls vorhanden.
pub fn suggest_legacy_image_dir(file: &Path) -> Option<PathBuf> {
    let dir = file.parent()?.join(FOLDER_NAME);
    dir.is_dir().then_some(dir)
}

/// Liest die Bildangaben des Projekts ein (Ordner `img/`).
pub fn refresh_images(
    paths: &ProjectPaths,
    project: &mut Project,
) -> CoreResult<Vec<images::ImageEntry>> {
    images::refresh(project, &paths.image_dir())
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Eine `.json` im neuen Format (z. B. von Hand oder von einer KI erzeugt) wurde früher
    /// mit dem Java-Leser gelesen: Der hielt das Feld `columns` für den Anfang der Wurzel
    /// und lieferte ein leeres Projekt.
    #[test]
    fn imports_json_in_new_format() {
        use crate::model::{ColumnType, ColumnValue, LatexExportMode};
        let dir = tempfile::tempdir().unwrap();
        let file = dir.path().join("lernzettel.json");
        fs::write(
            &file,
            r#"{
  "schemaVersion": 1,
  "generator": "TeXlinr 0.1.0",
  "outline": {
    "title": "Lernzettel Risikomanagement",
    "content": "",
    "values": { "1": false, "2": "" },
    "children": [
      {
        "title": "Begriff Risiko",
        "content": "\\textbf{Risiko}",
        "values": { "1": true, "2": "hoch" },
        "children": [ { "title": "Unterpunkt", "children": [] } ]
      },
      { "title": "Risikobewertung", "values": { "1": false, "2": "mittel" }, "children": [] }
    ]
  },
  "columns": [
    { "id": 1, "title": "Gelernt", "type": "CHECKBOX" },
    { "id": 2, "title": "Priorität", "type": "TEXTFIELD" }
  ],
  "formalities": {
    "mode": "EXPERT",
    "coverPage": true,
    "metadata": {
      "fachbereich": "", "abteilung": "", "titel": "Lernzettel", "artDerArbeit": "Lernzettel",
      "autoren": [], "ort": "HS Emden/Leer", "betreuer": ["Prof. X"]
    },
    "pageWidth": 210,
    "pageUnit": "mm",
    "pageBreakMode": "AUTOMATIC",
    "showPageNumbers": true,
    "logoLabel": ""
  },
  "sources": [],
  "images": []
}"#,
        )
        .unwrap();
        let (p, warnings) = read_legacy(&file).unwrap();
        assert!(warnings.is_empty());
        assert_eq!(p.title(), "Lernzettel Risikomanagement");
        assert_eq!(p.root.children.len(), 2);
        assert_eq!(p.root.children[0].title, "Begriff Risiko");
        assert_eq!(p.root.children[0].content, "\\textbf{Risiko}");
        assert_eq!(p.root.children[0].children.len(), 1);
        assert_eq!(p.columns.len(), 2);
        assert_eq!(p.columns[1].column_type, ColumnType::Textfield);
        assert_eq!(
            p.root.children[0].values.get(&2),
            Some(&ColumnValue::Text("hoch".into()))
        );
        assert_eq!(p.formalities.mode, LatexExportMode::Expert);
        assert_eq!(p.formalities.metadata.ort, "HS Emden/Leer");

        let result = import_legacy(&file, None, dir.path(), "Lernzettel", "test").unwrap();
        assert_eq!(open(&result.paths).unwrap(), p);
    }

    #[test]
    fn save_as_copies_images_but_not_build_files() {
        let dir = tempfile::tempdir().unwrap();
        let p = Project::new("Arbeit");
        let paths = create(dir.path(), "Alt", &p, "test").unwrap();
        fs::write(paths.image_dir().join("a.png"), b"x").unwrap();
        fs::create_dir_all(paths.build_dir()).unwrap();
        fs::write(paths.build_dir().join("main.pdf"), b"pdf").unwrap();
        let copy = save_as(&paths, &p, dir.path(), "Neu", "test").unwrap();
        assert!(copy.image_dir().join("a.png").is_file());
        assert!(!copy.build_dir().exists());
        assert_eq!(open(&copy).unwrap(), open(&paths).unwrap());
        assert!(matches!(
            save_as(&paths, &p, dir.path(), "Neu", "test"),
            Err(CoreError::AlreadyExists { .. })
        ));
    }

    #[test]
    fn create_save_open_with_backups() {
        let dir = tempfile::tempdir().unwrap();
        let p = Project::new("Arbeit");
        let paths = create(dir.path(), "Bachelorarbeit", &p, "test").unwrap();
        assert!(paths.image_dir().is_dir());
        for _ in 0..7 {
            save(&paths, &p, "test").unwrap();
            std::thread::sleep(std::time::Duration::from_millis(2));
        }
        assert_eq!(
            fs::read_dir(paths.backup_dir()).unwrap().count(),
            MAX_BACKUPS
        );
        assert_eq!(
            open(&ProjectPaths::locate(&paths.project_file()).unwrap()).unwrap(),
            {
                let mut q = p.clone();
                q.renumber();
                q
            }
        );
        assert!(matches!(
            create(dir.path(), "Bachelorarbeit", &p, "t"),
            Err(CoreError::AlreadyExists { .. })
        ));
        assert!(create(dir.path(), "../x", &p, "t").is_err());
    }

    #[test]
    fn imports_only_used_images() {
        let reference = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../reference");
        let dir = tempfile::tempdir().unwrap();
        let result = import_legacy(
            &reference.join("inputs/Beispielprojekt.xml"),
            Some(&reference.join("img")),
            dir.path(),
            "Beispiel",
            "test",
        )
        .unwrap();
        let mut copied = result.copied_images.clone();
        copied.sort();
        assert_eq!(
            copied,
            vec![
                "architektur.png",
                "ergebnis.png",
                "logo.png",
                "messaufbau.png"
            ]
        );
        assert_eq!(
            result
                .project
                .image("architektur.png")
                .unwrap()
                .width_percent,
            80
        );
        let reopened = open(&result.paths).unwrap();
        assert_eq!(reopened.images.len(), 4);
    }

    #[test]
    fn reference_detection() {
        assert!(contains_reference("a \\fig:x.", "fig:x"));
        assert!(!contains_reference("a \\fig:xy", "fig:x"));
        assert!(!contains_reference("a \\\\fig:x", "fig:x"));
    }
}
