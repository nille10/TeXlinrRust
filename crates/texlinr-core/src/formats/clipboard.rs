//! XML in der Zwischenablage beim Kopieren von Einträgen (Java: `controller.ClipboardXML`).
//! Das Format bleibt gleich, damit zwischen Java- und Rust-Version kopiert werden kann.

use roxmltree::{Document, Node};

use super::xml_writer::{to_compact, Element};
use crate::model::{Column, ColumnId, ColumnType, OutlineNode, Project};

const ROOT_TAG: &str = "clip";

/// Serialisiert die Knoten samt Spaltenwerten.
pub fn serialize(nodes: &[&OutlineNode], project: &Project) -> String {
    let mut root = Element::new(ROOT_TAG);
    let mut head = Element::new("head");
    for c in &project.columns {
        head.push(
            Element::new("ColumnHeader")
                .attr("type", c.column_type.name())
                .text(c.title.clone()),
        );
    }
    root.push(head);
    for n in nodes {
        root.push(node_element(n, project));
    }
    to_compact(&root)
}

fn node_element(node: &OutlineNode, project: &Project) -> Element {
    let mut e = Element::new("node").attr("title", node.title.clone());
    e.push(Element::new("content").text(node.content.clone()));
    for c in &project.columns {
        e.push(
            Element::new("column")
                .attr("columnTitle", c.title.clone())
                .attr("columnType", c.column_type.name())
                .attr(
                    "columnValue",
                    project.column_value(node, c).to_java_string(),
                ),
        );
    }
    for child in &node.children {
        e.push(node_element(child, project));
    }
    e
}

/// Ergebnis des Einlesens: Knoten (Kennungen noch 0) und neu anzulegende Spalten.
#[derive(Debug, Default)]
pub struct Pasted {
    pub nodes: Vec<OutlineNode>,
    pub new_columns: Vec<Column>,
}

/// Liest Knoten aus der Zwischenablage. Spalten werden wie in Java zugeordnet: gleicher Typ
/// und Titel, sonst die erste Spalte gleichen Typs, sonst eine neue Spalte.
pub fn deserialize(xml: &str, project: &Project) -> Pasted {
    if !xml.contains(&format!("<{ROOT_TAG}")) {
        return Pasted::default();
    }
    let Ok(doc) = Document::parse(xml) else {
        return Pasted::default();
    };
    let root = doc.root_element();
    if root.tag_name().name() != ROOT_TAG {
        return Pasted::default();
    }
    let mut columns: Vec<Column> = project.columns.clone();
    let mut next_id = project.next_column_id();
    let mut new_columns = Vec::new();
    let mut by_title: Vec<(String, ColumnId, ColumnType)> = Vec::new();
    if let Some(head) = root
        .children()
        .find(|n| n.is_element() && n.tag_name().name() == "head")
    {
        for header in head
            .descendants()
            .filter(|n| n.is_element() && n.tag_name().name() == "ColumnHeader")
        {
            let title: String = header
                .descendants()
                .filter(Node::is_text)
                .filter_map(|n| n.text())
                .collect();
            let column_type = match header.attribute("type").unwrap_or("") {
                "CHECKBOX" => ColumnType::Checkbox,
                "TEXTFIELD" => ColumnType::Textfield,
                _ => continue,
            };
            let target = columns
                .iter()
                .find(|c| c.column_type == column_type && c.title == title)
                .or_else(|| columns.iter().find(|c| c.column_type == column_type))
                .cloned();
            let target = match target {
                Some(t) => t,
                None => {
                    let c = Column::new(next_id, &title, column_type);
                    next_id += 1;
                    columns.push(c.clone());
                    new_columns.push(c.clone());
                    c
                }
            };
            if let Some(slot) = by_title.iter_mut().find(|(t, _, _)| *t == title) {
                *slot = (title, target.id, target.column_type);
            } else {
                by_title.push((title, target.id, target.column_type));
            }
        }
    }
    let nodes = root
        .children()
        .filter(|n| n.is_element() && n.tag_name().name() == "node")
        .map(|n| parse_node(n, &by_title))
        .collect();
    Pasted { nodes, new_columns }
}

fn parse_node(element: Node, columns: &[(String, ColumnId, ColumnType)]) -> OutlineNode {
    let mut node = OutlineNode::new(0, element.attribute("title").unwrap_or(""));
    for child in element.children().filter(Node::is_element) {
        match child.tag_name().name() {
            "content" => {
                node.content = child
                    .descendants()
                    .filter(Node::is_text)
                    .filter_map(|n| n.text())
                    .collect()
            }
            "column" => {
                let title = child.attribute("columnTitle").unwrap_or("");
                let raw = child.attribute("columnValue").unwrap_or("");
                if let Some((_, id, t)) = columns.iter().find(|(c, _, _)| c == title) {
                    node.values.insert(*id, t.value_from_text(raw));
                }
            }
            "node" => node.children.push(parse_node(child, columns)),
            _ => {}
        }
    }
    node
}
