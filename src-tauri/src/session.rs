//! Das geöffnete Projekt und was die Oberfläche davon zu sehen bekommt.
//!
//! Rust hält den vollständigen Zustand (ADR-004). Die Oberfläche erhält nach jeder
//! strukturellen Änderung einen [`Snapshot`] und rendert daraus Gliederung und Spalten.

use serde::Serialize;
use texlinr_core::images::ImageEntry;
use texlinr_core::latex::escape::title_needs_warning;
use texlinr_core::latex::SourceMap;
use texlinr_core::model::{Column, ColumnValue, NodeId, OutlineNode, Project};
use texlinr_core::outline_ops::{History, Outcome};
use texlinr_core::pdf::SyncTex;
use texlinr_core::project_dir::ProjectPaths;
use texlinr_core::{images, CoreResult};

pub struct Session {
    pub paths: ProjectPaths,
    pub project: Project,
    pub history: History,
    pub dirty: bool,
    /// Bilder, die beim letzten Einlesen im Ordner `img/` lagen.
    pub images: Vec<ImageEntry>,
    /// SyncTeX-Daten des zuletzt erfolgreich gebauten PDFs.
    pub synctex: Option<Synced>,
}

/// Was die Vorschau braucht, um zwischen PDF und Einträgen zu springen.
pub struct Synced {
    pub map: SourceMap,
    pub synctex: SyncTex,
}

/// Ein Knoten, wie ihn die Oberfläche anzeigt. `values` hat dieselbe Reihenfolge wie
/// [`Snapshot::columns`] und enthält auch Standardwerte.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct TreeNode {
    pub id: NodeId,
    pub title: String,
    pub content: String,
    pub values: Vec<ColumnValue>,
    /// Titel enthält Zeichen, die LaTeX als Befehl versteht (ADR-003).
    pub title_warning: bool,
    pub children: Vec<TreeNode>,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Snapshot {
    /// Name des Projektordners.
    pub name: String,
    /// Pfad des Projektordners (nur zur Anzeige).
    pub dir: String,
    /// Titel des Dokuments (= Wurzeltitel, ADR-005).
    pub title: String,
    pub dirty: bool,
    pub can_undo: bool,
    pub can_redo: bool,
    pub columns: Vec<Column>,
    pub root: TreeNode,
}

/// Antwort auf eine Änderung der Gliederung.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct OutlineUpdate {
    pub snapshot: Snapshot,
    pub outcome: Outcome,
}

impl Session {
    pub fn new(paths: ProjectPaths, project: Project) -> Self {
        let history = History::new(&project);
        Session {
            paths,
            project,
            history,
            dirty: false,
            images: Vec::new(),
            synctex: None,
        }
    }

    pub fn name(&self) -> String {
        self.paths
            .root
            .file_name()
            .map(|n| n.to_string_lossy().into_owned())
            .unwrap_or_default()
    }

    pub fn snapshot(&self) -> Snapshot {
        Snapshot {
            name: self.name(),
            dir: self.paths.root.display().to_string(),
            title: self.project.title().to_string(),
            dirty: self.dirty,
            can_undo: self.history.can_undo(),
            can_redo: self.history.can_redo(),
            columns: self.project.columns.clone(),
            root: self.tree_node(&self.project.root),
        }
    }

    fn tree_node(&self, node: &OutlineNode) -> TreeNode {
        TreeNode {
            id: node.id,
            title: node.title.clone(),
            content: node.content.clone(),
            values: self
                .project
                .columns
                .iter()
                .map(|c| self.project.column_value(node, c))
                .collect(),
            title_warning: title_needs_warning(&node.title),
            children: node.children.iter().map(|c| self.tree_node(c)).collect(),
        }
    }

    /// Übernimmt das Ergebnis eines Gliederungsbefehls.
    pub fn apply(&mut self, outcome: Outcome) -> OutlineUpdate {
        if outcome.changed {
            self.dirty = true;
        }
        OutlineUpdate {
            snapshot: self.snapshot(),
            outcome,
        }
    }

    /// Liest den Bilderordner neu ein. Liefert, ob sich die Bildangaben im Projekt geändert
    /// haben (neue Bilder bekommen ein Label vorgeschlagen); dann ist das Projekt ungespeichert.
    pub fn refresh_images(&mut self) -> CoreResult<bool> {
        let before = self.project.images.clone();
        self.images = images::refresh(&mut self.project, &self.paths.image_dir())?;
        let changed = before != self.project.images;
        if changed {
            self.dirty = true;
        }
        Ok(changed)
    }
}

/// Sicherer Dateiname-Vorschlag (Java: `FileController.suggestedPdfName`).
pub fn suggested_file_base(name: &str) -> String {
    let cleaned: String = name
        .chars()
        .map(|c| {
            if matches!(c, '\\' | '/' | ':' | '*' | '?' | '"' | '<' | '>' | '|') {
                '_'
            } else {
                c
            }
        })
        .collect();
    let cleaned = texlinr_core::java::strip(&cleaned).to_string();
    if cleaned.is_empty() {
        "Arbeit".into()
    } else {
        cleaned
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use texlinr_core::model::ColumnType;

    #[test]
    fn snapshot_contains_all_column_values() {
        let mut p = Project::new("Arbeit");
        p.add_column("Erledigt", ColumnType::Checkbox);
        p.add_column("Status", ColumnType::Textfield);
        let mut a = OutlineNode::new(1, "50 % fertig");
        a.values.insert(2, ColumnValue::Text("offen".into()));
        p.root.children.push(a);
        let s = Session::new(ProjectPaths::new("/tmp/Bachelorarbeit"), p);
        let snap = s.snapshot();
        assert_eq!(snap.name, "Bachelorarbeit");
        assert_eq!(snap.title, "Arbeit");
        let node = &snap.root.children[0];
        assert_eq!(
            node.values,
            vec![ColumnValue::Bool(false), ColumnValue::Text("offen".into())]
        );
        assert!(node.title_warning);
        assert!(!snap.can_undo);
    }

    #[test]
    fn file_names_are_sanitized() {
        assert_eq!(suggested_file_base(" A/B: C? "), "A_B_ C_");
        assert_eq!(suggested_file_base("  "), "Arbeit");
    }
}
