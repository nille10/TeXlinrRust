//! XML-Format der Java-Version (Java: `XMLParser`).

use roxmltree::{Document, Node};

use super::xml_writer::{to_indented_document, Element};
use super::ImportWarnings;
use crate::error::{CoreError, CoreResult};
use crate::java;
use crate::model::{
    ColumnType, LatexExportMode, LatexMetadata, LatexSettings, OutlineNode, PageBreakMode, Project,
    SourceEntry, SourceField, SourceType,
};

/// Liest eine XML-Datei der Java-Version.
///
/// Der Dokumenttitel ist der Titel des Wurzelknotens (ADR-005); der Kopf-Titel aus `<head>`
/// wird nur übernommen, wenn kein Wurzelknoten-Titel vorhanden ist.
pub fn read(text: &str) -> CoreResult<(Project, ImportWarnings)> {
    let doc = Document::parse_with_options(
        text,
        roxmltree::ParsingOptions {
            allow_dtd: true,
            ..Default::default()
        },
    )
    .map_err(|e| CoreError::InvalidData(format!("Die XML-Datei ist fehlerhaft: {e}")))?;
    let root_element = doc.root_element();
    let mut warnings = Vec::new();

    let head = first_descendant(root_element, "head");
    let Some(root_node) = first_descendant(root_element, "node") else {
        return Err(CoreError::InvalidData("Keine Root-Node gefunden".into()));
    };

    let mut project = Project {
        formalities: parse_formalities(root_element),
        sources: parse_sources(root_element),
        ..Default::default()
    };

    let mut header_title = None;
    if let Some(head) = head {
        header_title = Some(head.attribute("title").unwrap_or("").to_string());
        for header in descendants(head, "ColumnHeader") {
            let title = text_content(header);
            let type_attr = header.attribute("type").unwrap_or("");
            // Java: leer → Textfeld, sonst ColumnType.valueOf (exakter Name).
            let column_type = match type_attr {
                "" | "TEXTFIELD" => ColumnType::Textfield,
                "CHECKBOX" => ColumnType::Checkbox,
                _ => {
                    // Behebung ADR-003: Java brach hier das Laden ab.
                    warnings.push(format!(
                        "Die Spalte „{title}“ hat den unbekannten Typ „{type_attr}“ und wurde als Textfeld übernommen."
                    ));
                    ColumnType::Textfield
                }
            };
            project.add_column(&title, column_type);
        }
    }

    project.root = parse_node(root_node, &project);
    if project.root.title.is_empty() {
        if let Some(h) = header_title.filter(|h| !h.is_empty()) {
            project.root.title = h;
        }
    }
    project.renumber();
    Ok((project, warnings))
}

/// Schreibt das XML-Format der Java-Version (Java: `XMLParser.toXMLString`).
pub fn write(project: &Project) -> String {
    let mut outline = Element::new("outline");

    let mut head = Element::new("head").attr("title", project.title());
    for c in &project.columns {
        head.push(
            Element::new("ColumnHeader")
                .attr("type", c.column_type.name())
                .text(c.title.clone()),
        );
    }
    outline.push(head);

    let s = &project.formalities;
    let m = &s.metadata;
    let mut formalities = Element::new("formalities")
        .attr("mode", s.mode.name())
        .attr("coverPage", s.cover_page.to_string())
        .attr("pageWidth", s.page_width.to_string())
        .attr("pageUnit", s.page_unit.clone())
        .attr("pageBreakMode", s.page_break_mode.name())
        .attr("showPageNumbers", s.show_page_numbers.to_string())
        .attr("logo", s.logo_label.clone())
        .child(Element::new("fachbereich").text(m.fachbereich.clone()))
        .child(Element::new("abteilung").text(m.abteilung.clone()))
        .child(Element::new("titel").text(m.titel.clone()))
        .child(Element::new("artDerArbeit").text(m.art_der_arbeit.clone()))
        .child(Element::new("ort").text(m.ort.clone()));
    for a in &m.autoren {
        formalities.push(Element::new("autor").text(a.clone()));
    }
    for b in &m.betreuer {
        formalities.push(Element::new("betreuer").text(b.clone()));
    }
    // Neu gegenüber Java; nur wenn gesetzt, damit die Datei sonst wie in Java bleibt.
    if s.list_of_figures {
        formalities = formalities.attr("listOfFigures", "true");
    }
    if !m.datum.is_empty() {
        formalities.push(Element::new("datum").text(m.datum.clone()));
    }
    if !s.preamble.is_empty() {
        formalities.push(Element::new("preamble").text(s.preamble.clone()));
    }
    outline.push(formalities);

    let mut sources = Element::new("sources");
    for e in &project.sources {
        let mut source = Element::new("source")
            .attr("key", e.key.clone())
            .attr("type", e.source_type.name())
            .attr("corporate", e.corporate_author.to_string());
        for f in SourceField::ALL {
            let v = e.get(f);
            if !v.is_empty() {
                source.push(Element::new("field").attr("name", f.name()).text(v));
            }
        }
        sources.push(source);
    }
    outline.push(sources);

    outline.push(node_element(&project.root, project));
    to_indented_document(&outline)
}

fn node_element(node: &OutlineNode, project: &Project) -> Element {
    let mut e = Element::new("node").attr("title", node.title.clone());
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
    e.push(Element::new("content").text(node.content.clone()));
    for child in &node.children {
        e.push(node_element(child, project));
    }
    e
}

// ── Lesen ────────────────────────────────────────────────────────────────────

fn parse_node(element: Node, project: &Project) -> OutlineNode {
    let mut node = OutlineNode::new(0, element.attribute("title").unwrap_or(""));
    for child in element.children().filter(Node::is_element) {
        match child.tag_name().name() {
            "content" => node.content = text_content(child),
            "column" => {
                let title = child.attribute("columnTitle").unwrap_or("");
                let raw = child.attribute("columnValue").unwrap_or("");
                if let Some(column) = project.column_by_title(title) {
                    node.values
                        .insert(column.id, column.column_type.value_from_text(raw));
                }
            }
            "node" => node.children.push(parse_node(child, project)),
            _ => {}
        }
    }
    node
}

fn parse_formalities(root: Node) -> LatexSettings {
    let Some(f) = first_descendant(root, "formalities") else {
        return LatexSettings::default();
    };
    let defaults = LatexSettings::default();
    let dm = &defaults.metadata;
    let metadata = LatexMetadata {
        fachbereich: child_text(f, "fachbereich", &dm.fachbereich),
        abteilung: child_text(f, "abteilung", &dm.abteilung),
        titel: child_text(f, "titel", &dm.titel),
        art_der_arbeit: child_text(f, "artDerArbeit", &dm.art_der_arbeit),
        autoren: descendants(f, "autor").map(text_content).collect(),
        ort: child_text(f, "ort", &dm.ort),
        betreuer: descendants(f, "betreuer").map(text_content).collect(),
        datum: child_text(f, "datum", ""),
    };
    LatexSettings {
        mode: LatexExportMode::from_name(f.attribute("mode")),
        cover_page: f
            .attribute("coverPage")
            .map(java::parse_boolean)
            .unwrap_or(defaults.cover_page),
        metadata,
        page_width: f
            .attribute("pageWidth")
            .map(|v| java::parse_int(java::trim(v)).unwrap_or(defaults.page_width))
            .unwrap_or(defaults.page_width),
        page_unit: f
            .attribute("pageUnit")
            .map(str::to_string)
            .unwrap_or(defaults.page_unit.clone()),
        page_break_mode: PageBreakMode::from_name(
            f.attribute("pageBreakMode"),
            defaults.page_break_mode,
        ),
        show_page_numbers: f
            .attribute("showPageNumbers")
            .map(java::parse_boolean)
            .unwrap_or(defaults.show_page_numbers),
        logo_label: f.attribute("logo").unwrap_or("").to_string(),
        preamble: child_text(f, "preamble", ""),
        list_of_figures: f
            .attribute("listOfFigures")
            .is_some_and(java::parse_boolean),
    }
    .normalized()
}

fn parse_sources(root: Node) -> Vec<SourceEntry> {
    let Some(sources) = first_descendant(root, "sources") else {
        return Vec::new();
    };
    descendants(sources, "source")
        .map(|s| {
            let mut e =
                SourceEntry::new(SourceType::from_name(s.attribute("type"), SourceType::Misc));
            e.set_key(s.attribute("key").unwrap_or(""));
            e.corporate_author = java::parse_boolean(s.attribute("corporate").unwrap_or(""));
            for field in descendants(s, "field") {
                if let Some(f) = SourceField::from_name(field.attribute("name").unwrap_or("")) {
                    e.set(f, &text_content(field));
                }
            }
            e
        })
        .collect()
}

// ── DOM-Hilfen mit Java-Semantik ─────────────────────────────────────────────

/// `getElementsByTagName(name)`: alle Nachfahren (ohne das Element selbst) in Dokumentreihenfolge.
fn descendants<'a, 'input: 'a>(
    e: Node<'a, 'input>,
    name: &'a str,
) -> impl Iterator<Item = Node<'a, 'input>> + 'a {
    e.descendants()
        .skip(1)
        .filter(move |n| n.is_element() && n.tag_name().name() == name)
}

fn first_descendant<'a, 'input>(e: Node<'a, 'input>, name: &str) -> Option<Node<'a, 'input>> {
    e.descendants()
        .skip(1)
        .find(|n| n.is_element() && n.tag_name().name() == name)
}

/// `getTextContent()`: aller Text der Nachfahren.
fn text_content(e: Node) -> String {
    e.descendants()
        .filter(Node::is_text)
        .filter_map(|n| n.text())
        .collect()
}

fn child_text(parent: Node, name: &str, fallback: &str) -> String {
    first_descendant(parent, name)
        .map(text_content)
        .unwrap_or_else(|| fallback.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn unknown_column_type_becomes_textfield() {
        let xml = r#"<outline><head title="X"><ColumnHeader type="RADIO">R</ColumnHeader></head><node title="T"><column columnTitle="R" columnValue="v"/><content/></node></outline>"#;
        let (p, w) = read(xml).unwrap();
        assert_eq!(p.columns[0].column_type, ColumnType::Textfield);
        assert_eq!(w.len(), 1);
        assert_eq!(p.title(), "T");
    }

    #[test]
    fn missing_root_node_is_an_error() {
        assert!(read("<outline><head title=\"x\"/></outline>").is_err());
    }
}
