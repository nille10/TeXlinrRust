//! JSON-Format der Java-Version (Java: `JSONParser`). Der Leser ist eine Nachbildung des
//! handgeschriebenen Java-Parsers, damit sich Dateien genauso verhalten wie bisher.

use super::ImportWarnings;
use crate::error::{CoreError, CoreResult};
use crate::java;
use crate::model::{
    ColumnType, LatexExportMode, LatexMetadata, LatexSettings, OutlineNode, PageBreakMode, Project,
    SourceEntry, SourceField, SourceType,
};

// ── Schreiben ────────────────────────────────────────────────────────────────

/// Schreibt das JSON-Format der Java-Version (Java: `JSONParser.toJsonString`).
pub fn write(project: &Project) -> String {
    let mut json = String::from("{\n");
    json.push_str(&format!(
        "  \"header\" : \"{}\",\n",
        escape_json(project.title())
    ));
    json.push_str("  \"headerColumns\" : [\n");
    let n = project.columns.len();
    for (i, c) in project.columns.iter().enumerate() {
        json.push_str(&format!("    \"{}\"", escape_json(&c.title)));
        json.push_str(if i + 1 < n { ",\n" } else { "\n" });
    }
    json.push_str("  ],\n");
    json.push_str(&formalities(&project.formalities));
    json.push_str(&sources(&project.sources));
    json.push_str(&child(project, 0, &project.root));
    json.push_str("\n}");
    json
}

fn formalities(s: &LatexSettings) -> String {
    let m = &s.metadata;
    let mut sb = String::from("  \"formalities\" : {\n");
    sb.push_str(&format!("    \"mode\" : \"{}\",\n", s.mode.name()));
    sb.push_str(&format!("    \"coverPage\" : {},\n", s.cover_page));
    sb.push_str(&format!("    \"pageWidth\" : {},\n", s.page_width));
    sb.push_str(&format!(
        "    \"pageUnit\" : \"{}\",\n",
        escape_json(&s.page_unit)
    ));
    sb.push_str(&format!(
        "    \"pageBreakMode\" : \"{}\",\n",
        s.page_break_mode.name()
    ));
    sb.push_str(&format!(
        "    \"showPageNumbers\" : {},\n",
        s.show_page_numbers
    ));
    sb.push_str(&format!(
        "    \"logo\" : \"{}\",\n",
        escape_json(&s.logo_label)
    ));
    sb.push_str(&format!(
        "    \"fachbereich\" : \"{}\",\n",
        escape_json(&m.fachbereich)
    ));
    sb.push_str(&format!(
        "    \"abteilung\" : \"{}\",\n",
        escape_json(&m.abteilung)
    ));
    sb.push_str(&format!("    \"titel\" : \"{}\",\n", escape_json(&m.titel)));
    sb.push_str(&format!(
        "    \"artDerArbeit\" : \"{}\",\n",
        escape_json(&m.art_der_arbeit)
    ));
    sb.push_str(&format!("    \"ort\" : \"{}\",\n", escape_json(&m.ort)));
    sb.push_str(&format!(
        "    \"autoren\" : {},\n",
        string_array(&m.autoren)
    ));
    // Neu gegenüber Java; nur wenn gesetzt, damit die Datei sonst wie in Java bleibt.
    let mut extra = Vec::new();
    if !m.datum.is_empty() {
        extra.push(format!("    \"datum\" : \"{}\"", escape_json(&m.datum)));
    }
    if s.list_of_figures {
        extra.push("    \"listOfFigures\" : true".to_string());
    }
    if !s.preamble.is_empty() {
        extra.push(format!(
            "    \"preamble\" : \"{}\"",
            escape_json(&s.preamble)
        ));
    }
    sb.push_str(&format!("    \"betreuer\" : {}", string_array(&m.betreuer)));
    for e in &extra {
        sb.push_str(",\n");
        sb.push_str(e);
    }
    sb.push_str("\n  },\n");
    sb
}

fn sources(sources: &[SourceEntry]) -> String {
    let mut sb = String::from("  \"sources\" : [");
    for (i, e) in sources.iter().enumerate() {
        sb.push_str(if i == 0 { "\n" } else { ",\n" });
        sb.push_str("    {\n");
        sb.push_str(&format!("      \"key\" : \"{}\",\n", escape_json(&e.key)));
        sb.push_str(&format!("      \"type\" : \"{}\",\n", e.source_type.name()));
        sb.push_str(&format!("      \"corporate\" : {},\n", e.corporate_author));
        sb.push_str("      \"fields\" : {");
        let mut first = true;
        for f in SourceField::ALL {
            let v = e.get(f);
            if v.is_empty() {
                continue;
            }
            sb.push_str(if first { "\n" } else { ",\n" });
            sb.push_str(&format!(
                "        \"{}\" : \"{}\"",
                f.name(),
                escape_json(v)
            ));
            first = false;
        }
        sb.push_str(if first { "}\n" } else { "\n      }\n" });
        sb.push_str("    }");
    }
    sb.push_str(if sources.is_empty() {
        "],\n"
    } else {
        "\n  ],\n"
    });
    sb
}

fn string_array(values: &[String]) -> String {
    let items: Vec<String> = values
        .iter()
        .map(|v| format!("\"{}\"", escape_json(v)))
        .collect();
    format!("[{}]", items.join(", "))
}

fn child(project: &Project, amount_parents: usize, node: &OutlineNode) -> String {
    let spaces = "  ".repeat(1 + amount_parents);
    let mut sb = String::new();
    sb.push_str(&format!(
        "{spaces}\"title\" : \"{}\",\n",
        escape_json(&node.title)
    ));
    sb.push_str(&format!(
        "{spaces}\"content\" : \"{}\",\n",
        escape_json(&node.content)
    ));
    sb.push_str(&format!("{spaces}\"columns\" : ["));
    let n = project.columns.len();
    for (i, c) in project.columns.iter().enumerate() {
        sb.push_str(" {\n");
        sb.push_str(&format!(
            "{spaces}  \"columnTitle\" : \"{}\",\n",
            escape_json(&c.title)
        ));
        // Java schreibt hier String.valueOf(type), also den Anzeigenamen.
        sb.push_str(&format!(
            "{spaces}  \"columnType\" : \"{}\",\n",
            escape_json(c.column_type.display_name())
        ));
        sb.push_str(&format!(
            "{spaces}  \"columnValue\" : \"{}\"\n",
            escape_json(&project.column_value(node, c).to_java_string())
        ));
        if n == 1 || n - 1 == i {
            sb.push_str(&format!("{spaces}}} "));
        } else {
            sb.push_str(&format!("{spaces}}},"));
        }
    }
    sb.push_str("],\n");
    sb.push_str(&format!("{spaces}\"children\" : [ "));
    let count = node.children.len();
    if count == 0 {
        sb.push(']');
        return sb;
    }
    for (i, c) in node.children.iter().enumerate() {
        sb.push_str("{\n");
        sb.push_str(&child(project, amount_parents + 1, c));
        if i + 1 == count {
            sb.push_str(&format!("\n{spaces}}} ]"));
        } else {
            sb.push_str(&format!("\n{spaces}}}, "));
        }
    }
    sb
}

fn escape_json(input: &str) -> String {
    let mut sb = String::with_capacity(input.len() + 8);
    for c in input.chars() {
        match c {
            '\\' => sb.push_str("\\\\"),
            '"' => sb.push_str("\\\""),
            '\n' => sb.push_str("\\n"),
            '\r' => sb.push_str("\\r"),
            '\t' => sb.push_str("\\t"),
            c if (c as u32) < 0x20 => sb.push_str(&format!("\\u{:04x}", c as u32)),
            c => sb.push(c),
        }
    }
    sb
}

// ── Lesen ────────────────────────────────────────────────────────────────────

/// Liest eine JSON-Datei der Java-Version (Java: `JSONParser.importJson`).
pub fn read(text: &str) -> CoreResult<(Project, ImportWarnings)> {
    let mut p = Parser {
        s: text.chars().collect(),
        pos: 0,
        project: Project::default(),
        header_columns: Vec::new(),
    };
    let mut header_title: Option<String> = None;
    p.expect('{')?;
    let mut root: Option<OutlineNode> = None;
    while p.pos < p.s.len() {
        p.skip_ws();
        if p.peek() == Some('}') {
            p.pos += 1;
            break;
        }
        let key = p.string()?;
        p.expect(':')?;
        match key.as_str() {
            "header" => header_title = Some(p.string()?),
            "headerColumns" => p.header_columns = p.string_array()?,
            "formalities" => p.project.formalities = p.formalities()?,
            "sources" => p.project.sources = p.sources()?,
            "title" | "content" | "columns" | "children" => {
                root = Some(p.node_fields(Some(key))?);
                break;
            }
            _ => p.skip_value()?,
        }
        p.skip_comma();
    }
    let Some(root) = root else {
        return Err(CoreError::InvalidData("Keine Root-Node gefunden".into()));
    };
    // Spalten, die nur im Kopf stehen (Behebung ADR-003: als Textfeld statt Checkbox).
    for title in std::mem::take(&mut p.header_columns) {
        if p.project.column_by_title(&title).is_none() {
            p.project.add_column(&title, ColumnType::Textfield);
        }
    }
    let mut project = p.project;
    project.root = root;
    if project.root.title.is_empty() {
        if let Some(h) = header_title.filter(|h| !h.is_empty()) {
            project.root.title = h;
        }
    }
    project.renumber();
    Ok((project, Vec::new()))
}

struct Parser {
    s: Vec<char>,
    pos: usize,
    project: Project,
    header_columns: Vec<String>,
}

impl Parser {
    fn peek(&self) -> Option<char> {
        self.s.get(self.pos).copied()
    }

    fn err<T>(&self, msg: &str) -> CoreResult<T> {
        Err(CoreError::InvalidData(format!(
            "{msg} an Position {}",
            self.pos
        )))
    }

    fn skip_ws(&mut self) {
        while self.peek().is_some_and(java::is_whitespace) {
            self.pos += 1;
        }
    }

    fn skip_comma(&mut self) {
        self.skip_ws();
        if self.peek() == Some(',') {
            self.pos += 1;
        }
    }

    fn expect(&mut self, expected: char) -> CoreResult<()> {
        self.skip_ws();
        if self.peek() != Some(expected) {
            return self.err(&format!("Erwartet: '{expected}'"));
        }
        self.pos += 1;
        Ok(())
    }

    fn string(&mut self) -> CoreResult<String> {
        self.expect('"')?;
        let mut units: Vec<u16> = Vec::new();
        let mut buf = [0u16; 2];
        while self.pos < self.s.len() {
            let c = self.s[self.pos];
            self.pos += 1;
            if c == '"' {
                return Ok(String::from_utf16_lossy(&units));
            } else if c == '\\' && self.pos < self.s.len() {
                let e = self.s[self.pos];
                self.pos += 1;
                match e {
                    'n' => units.push('\n' as u16),
                    'r' => units.push('\r' as u16),
                    't' => units.push('\t' as u16),
                    'u' => {
                        if self.pos + 4 > self.s.len() {
                            return self.err("Ungültige Unicode-Sequenz");
                        }
                        let hex: String = self.s[self.pos..self.pos + 4].iter().collect();
                        let Ok(v) = u16::from_str_radix(&hex, 16) else {
                            return self.err("Ungültige Unicode-Sequenz");
                        };
                        units.push(v);
                        self.pos += 4;
                    }
                    other => units.extend_from_slice(other.encode_utf16(&mut buf)),
                }
            } else {
                units.extend_from_slice(c.encode_utf16(&mut buf));
            }
        }
        self.err("Unvollständiger String")
    }

    fn literal(&mut self) -> String {
        self.skip_ws();
        let start = self.pos;
        while self.peek().is_some_and(|c| !",}] \t\r\n".contains(c)) {
            self.pos += 1;
        }
        self.s[start..self.pos].iter().collect()
    }

    fn skip_value(&mut self) -> CoreResult<()> {
        self.skip_ws();
        let Some(c) = self.peek() else { return Ok(()) };
        if c == '"' {
            self.string()?;
        } else if c == '{' || c == '[' {
            let close = if c == '{' { '}' } else { ']' };
            let mut depth = 1;
            self.pos += 1;
            while self.pos < self.s.len() && depth > 0 {
                let ch = self.s[self.pos];
                if ch == '"' {
                    self.string()?;
                    continue;
                }
                if ch == c {
                    depth += 1;
                } else if ch == close {
                    depth -= 1;
                }
                self.pos += 1;
            }
        } else {
            self.literal();
        }
        Ok(())
    }

    /// Schleife über `{ "key" : … , … }` bzw. `[ …, … ]` wie in allen Java-Methoden.
    fn object<F: FnMut(&mut Self, String) -> CoreResult<()>>(
        &mut self,
        mut f: F,
    ) -> CoreResult<()> {
        self.expect('{')?;
        while self.pos < self.s.len() {
            self.skip_ws();
            if self.peek() == Some('}') {
                self.pos += 1;
                break;
            }
            let key = self.string()?;
            self.expect(':')?;
            f(self, key)?;
            self.skip_comma();
        }
        Ok(())
    }

    fn array<F: FnMut(&mut Self) -> CoreResult<()>>(&mut self, mut f: F) -> CoreResult<()> {
        self.expect('[')?;
        while self.pos < self.s.len() {
            self.skip_ws();
            if self.peek() == Some(']') {
                self.pos += 1;
                break;
            }
            f(self)?;
            self.skip_comma();
        }
        Ok(())
    }

    fn string_array(&mut self) -> CoreResult<Vec<String>> {
        let mut values = Vec::new();
        self.array(|p| {
            values.push(p.string()?);
            Ok(())
        })?;
        Ok(values)
    }

    fn formalities(&mut self) -> CoreResult<LatexSettings> {
        let mut s = LatexSettings::default();
        let mut m = LatexMetadata::default();
        self.object(|p, key| {
            match key.as_str() {
                "mode" => s.mode = LatexExportMode::from_name(Some(&p.string()?)),
                "coverPage" => s.cover_page = java::parse_boolean(&p.literal()),
                "pageWidth" => {
                    if let Some(w) = java::parse_int(java::trim(&p.literal())) {
                        s.page_width = w;
                    }
                }
                "pageUnit" => s.page_unit = p.string()?,
                "pageBreakMode" => {
                    s.page_break_mode =
                        PageBreakMode::from_name(Some(&p.string()?), s.page_break_mode)
                }
                "showPageNumbers" => s.show_page_numbers = java::parse_boolean(&p.literal()),
                "logo" => s.logo_label = p.string()?,
                "fachbereich" => m.fachbereich = p.string()?,
                "abteilung" => m.abteilung = p.string()?,
                "titel" => m.titel = p.string()?,
                "artDerArbeit" => m.art_der_arbeit = p.string()?,
                "ort" => m.ort = p.string()?,
                "autoren" => m.autoren = p.string_array()?,
                "betreuer" => m.betreuer = p.string_array()?,
                "datum" => m.datum = p.string()?,
                "listOfFigures" => s.list_of_figures = java::parse_boolean(&p.literal()),
                "preamble" => s.preamble = p.string()?,
                _ => p.skip_value()?,
            }
            Ok(())
        })?;
        s.metadata = m;
        Ok(s.normalized())
    }

    fn sources(&mut self) -> CoreResult<Vec<SourceEntry>> {
        let mut result = Vec::new();
        self.array(|p| {
            let mut e = SourceEntry::new(SourceType::Misc);
            p.object(|p, key| {
                match key.as_str() {
                    "key" => e.set_key(&p.string()?),
                    "type" => {
                        e.source_type = SourceType::from_name(Some(&p.string()?), SourceType::Misc)
                    }
                    "corporate" => e.corporate_author = java::parse_boolean(&p.literal()),
                    "fields" => p.object(|p, name| {
                        let value = p.string()?;
                        if let Some(f) = SourceField::from_name(&name) {
                            e.set(f, &value);
                        }
                        Ok(())
                    })?,
                    _ => p.skip_value()?,
                }
                Ok(())
            })?;
            result.push(e);
            Ok(())
        })?;
        Ok(result)
    }

    fn node(&mut self) -> CoreResult<OutlineNode> {
        self.expect('{')?;
        self.node_fields(None)
    }

    fn node_fields(&mut self, first_key: Option<String>) -> CoreResult<OutlineNode> {
        let mut node = OutlineNode::new(0, "");
        let mut first_key = first_key;
        while self.pos < self.s.len() {
            self.skip_ws();
            if self.peek() == Some('}') {
                self.pos += 1;
                break;
            }
            let key = match first_key.take() {
                Some(k) => k,
                None => {
                    let k = self.string()?;
                    self.expect(':')?;
                    k
                }
            };
            match key.as_str() {
                "title" => node.title = self.string()?,
                "content" => node.content = self.string()?,
                "columns" => self.columns(&mut node)?,
                "children" => {
                    let mut children = Vec::new();
                    self.array(|p| {
                        children.push(p.node()?);
                        Ok(())
                    })?;
                    node.children.extend(children);
                }
                _ => self.skip_value()?,
            }
            self.skip_comma();
        }
        Ok(node)
    }

    fn columns(&mut self, node: &mut OutlineNode) -> CoreResult<()> {
        self.array(|p| {
            let (mut title, mut column_type, mut raw) =
                (String::new(), String::new(), String::new());
            p.object(|p, key| {
                match key.as_str() {
                    "columnTitle" => title = p.string()?,
                    "columnType" => column_type = p.string()?,
                    "columnValue" => raw = p.string()?,
                    _ => p.skip_value()?,
                }
                Ok(())
            })?;
            let id = match p.project.column_by_title(&title) {
                Some(c) => c.id,
                // Behebung ADR-003: Java las hier den Anzeigenamen nicht und machte jede Spalte zur Checkbox.
                None => p.project.add_column(
                    &title,
                    ColumnType::parse(&column_type).unwrap_or(ColumnType::Checkbox),
                ),
            };
            // add_column kürzt den Titel; die Suche danach läuft in Java ebenfalls über den gekürzten Titel.
            if let Some(c) = p.project.column(id).cloned() {
                if c.title == title || p.project.column_by_title(&title).is_some() {
                    node.values
                        .insert(c.id, c.column_type.value_from_text(&raw));
                }
            }
            Ok(())
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn textfield_columns_survive_json() {
        let mut p = Project::new("T");
        let id = p.add_column("Status", ColumnType::Textfield);
        p.root
            .values
            .insert(id, crate::model::ColumnValue::Text("offen".into()));
        let json = write(&p);
        assert!(json.contains("\"columnType\" : \"Textfeld\""));
        let (back, _) = read(&json).unwrap();
        assert_eq!(back.columns[0].column_type, ColumnType::Textfield);
        assert_eq!(
            back.root.values.get(&back.columns[0].id),
            Some(&crate::model::ColumnValue::Text("offen".into()))
        );
    }
}
