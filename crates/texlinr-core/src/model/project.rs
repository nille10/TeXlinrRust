//! Der gesamte Inhalt einer Arbeit.

use serde::{Deserialize, Serialize};

use super::columns::{Column, ColumnId, ColumnType, ColumnValue};
use super::formalities::LatexSettings;
use super::images::ImageMeta;
use super::outline::{NodeId, OutlineNode};
use super::sources::SourceEntry;

/// Ein Projekt. Die Wurzel der Gliederung trägt den Titel des Dokuments (ADR-005: in Java
/// gab es dafür zwei Felder, den sichtbaren Kopf-Titel und den unsichtbaren Wurzeltitel).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Project {
    pub root: OutlineNode,
    pub columns: Vec<Column>,
    pub formalities: LatexSettings,
    pub sources: Vec<SourceEntry>,
    /// Angaben zu den Bildern im Ordner `img/` des Projekts, nach Dateiname.
    pub images: Vec<ImageMeta>,
}

/// Titel eines neuen Projekts wie in Java nach „Neu“.
pub const DEFAULT_TITLE: &str = "Outliner";

impl Default for Project {
    fn default() -> Self {
        Project::new(DEFAULT_TITLE)
    }
}

impl Project {
    pub fn new(title: &str) -> Self {
        Project {
            root: OutlineNode::new(0, title),
            columns: Vec::new(),
            formalities: LatexSettings::default(),
            sources: Vec::new(),
            images: Vec::new(),
        }
    }

    pub fn title(&self) -> &str {
        &self.root.title
    }

    /// Vergibt allen Knoten neue fortlaufende Kennungen (nach dem Laden).
    pub fn renumber(&mut self) -> NodeId {
        let mut next = 0;
        self.root.assign_ids(&mut next);
        next
    }

    pub fn next_node_id(&self) -> NodeId {
        self.root.max_id() + 1
    }

    pub fn next_column_id(&self) -> ColumnId {
        self.columns.iter().map(|c| c.id + 1).max().unwrap_or(1)
    }

    pub fn column(&self, id: ColumnId) -> Option<&Column> {
        self.columns.iter().find(|c| c.id == id)
    }

    pub fn column_by_title(&self, title: &str) -> Option<&Column> {
        self.columns.iter().find(|c| c.title == title)
    }

    /// Hängt eine Spalte an und liefert ihre Kennung (Java: `addColumn`).
    pub fn add_column(&mut self, title: &str, column_type: ColumnType) -> ColumnId {
        let id = self.next_column_id();
        self.columns.push(Column::new(id, title, column_type));
        id
    }

    pub fn remove_column(&mut self, id: ColumnId) -> Option<Column> {
        let index = self.columns.iter().position(|c| c.id == id)?;
        self.root.remove_column_values(id);
        Some(self.columns.remove(index))
    }

    /// Wert einer Spalte für einen Knoten, sonst der Standardwert (Java: `Column.getValue`).
    pub fn column_value(&self, node: &OutlineNode, column: &Column) -> ColumnValue {
        node.values
            .get(&column.id)
            .cloned()
            .unwrap_or_else(|| column.column_type.default_value())
    }

    pub fn image(&self, file_name: &str) -> Option<&ImageMeta> {
        self.images.iter().find(|i| i.file_name == file_name)
    }
}
