//! Gliederungsknoten (Java: `model.OutlineNode` auf Basis von `DefaultMutableTreeNode`).

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use super::columns::{ColumnId, ColumnValue};

/// Höchste erlaubte Ebene unterhalb der Wurzel (Java: `OutlineController.MAX_LEVEL`, Wurzel = 0).
pub const MAX_LEVEL: usize = 3;

/// Stabile Kennung eines Knotens. Wird beim Laden neu vergeben und nicht gespeichert.
pub type NodeId = u64;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct OutlineNode {
    #[serde(skip)]
    pub id: NodeId,
    pub title: String,
    #[serde(default)]
    pub content: String,
    /// Eigene Spaltenwerte; fehlt ein Eintrag, gilt der Standardwert des Spaltentyps.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub values: BTreeMap<ColumnId, ColumnValue>,
    #[serde(default)]
    pub children: Vec<OutlineNode>,
}

impl OutlineNode {
    pub fn new(id: NodeId, title: &str) -> Self {
        OutlineNode {
            id,
            title: title.to_string(),
            content: String::new(),
            values: BTreeMap::new(),
            children: Vec::new(),
        }
    }

    /// Tiefe des Teilbaums unterhalb dieses Knotens (Java: `getRelativeDepth`).
    pub fn relative_depth(&self) -> usize {
        self.children
            .iter()
            .map(|c| 1 + c.relative_depth())
            .max()
            .unwrap_or(0)
    }

    /// Alle Knoten in Vorordnung (Java: `preorderEnumeration`).
    pub fn preorder(&self) -> Vec<&OutlineNode> {
        let mut out = Vec::new();
        fn walk<'a>(n: &'a OutlineNode, out: &mut Vec<&'a OutlineNode>) {
            out.push(n);
            for c in &n.children {
                walk(c, out);
            }
        }
        walk(self, &mut out);
        out
    }

    pub fn find(&self, id: NodeId) -> Option<&OutlineNode> {
        if self.id == id {
            return Some(self);
        }
        self.children.iter().find_map(|c| c.find(id))
    }

    pub fn find_mut(&mut self, id: NodeId) -> Option<&mut OutlineNode> {
        if self.id == id {
            return Some(self);
        }
        self.children.iter_mut().find_map(|c| c.find_mut(id))
    }

    /// Pfad der Indizes von hier bis zum Knoten `id` (leer = dieser Knoten).
    pub fn path_to(&self, id: NodeId) -> Option<Vec<usize>> {
        if self.id == id {
            return Some(Vec::new());
        }
        for (i, c) in self.children.iter().enumerate() {
            if let Some(mut p) = c.path_to(id) {
                p.insert(0, i);
                return Some(p);
            }
        }
        None
    }

    /// Eltern-ID und Index des Knotens `id`.
    pub fn parent_of(&self, id: NodeId) -> Option<(NodeId, usize)> {
        for (i, c) in self.children.iter().enumerate() {
            if c.id == id {
                return Some((self.id, i));
            }
            if let Some(found) = c.parent_of(id) {
                return Some(found);
            }
        }
        None
    }

    /// Ebene des Knotens `id` relativ zu diesem Knoten (Wurzel = 0).
    pub fn level_of(&self, id: NodeId) -> Option<usize> {
        self.path_to(id).map(|p| p.len())
    }

    /// Größte Kennung im Teilbaum.
    pub fn max_id(&self) -> NodeId {
        self.children
            .iter()
            .map(OutlineNode::max_id)
            .fold(self.id, NodeId::max)
    }

    /// Vergibt allen Knoten im Teilbaum neue fortlaufende Kennungen.
    pub fn assign_ids(&mut self, next: &mut NodeId) {
        self.id = *next;
        *next += 1;
        for c in &mut self.children {
            c.assign_ids(next);
        }
    }

    /// Entfernt den Wert einer Spalte aus dem ganzen Teilbaum.
    pub fn remove_column_values(&mut self, column: ColumnId) {
        self.values.remove(&column);
        for c in &mut self.children {
            c.remove_column_values(column);
        }
    }
}
