//! Kleiner DOM-Serialisierer, der die Ausgabe des JDK-Transformers nachbildet
//! (Attribute alphabetisch, 4 Leerzeichen Einrückung, gleiche Maskierung).

pub struct Element {
    pub name: &'static str,
    pub attributes: Vec<(&'static str, String)>,
    pub children: Vec<Element>,
    pub text: Option<String>,
}

impl Element {
    pub fn new(name: &'static str) -> Self {
        Element {
            name,
            attributes: Vec::new(),
            children: Vec::new(),
            text: None,
        }
    }

    pub fn attr(mut self, name: &'static str, value: impl Into<String>) -> Self {
        self.attributes.push((name, value.into()));
        self
    }

    pub fn text(mut self, text: impl Into<String>) -> Self {
        self.text = Some(text.into());
        self
    }

    pub fn child(mut self, child: Element) -> Self {
        self.children.push(child);
        self
    }

    pub fn push(&mut self, child: Element) {
        self.children.push(child);
    }
}

/// Mit XML-Deklaration und Einrückung (Java: `OutputKeys.INDENT = yes`).
pub fn to_indented_document(root: &Element) -> String {
    let mut out = String::from("<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"no\"?>\n");
    write_indented(root, 0, &mut out);
    out
}

/// Ohne Deklaration und ohne Einrückung (Java-Zwischenablage).
pub fn to_compact(root: &Element) -> String {
    let mut out = String::new();
    write_compact(root, &mut out);
    out
}

fn start_tag(e: &Element, out: &mut String) {
    out.push('<');
    out.push_str(e.name);
    let mut attrs: Vec<&(&str, String)> = e.attributes.iter().collect();
    attrs.sort_by(|a, b| a.0.cmp(b.0));
    for (name, value) in attrs {
        out.push(' ');
        out.push_str(name);
        out.push_str("=\"");
        escape_attribute(value, out);
        out.push('"');
    }
}

fn has_text(e: &Element) -> bool {
    e.text.as_deref().is_some_and(|t| !t.is_empty())
}

fn write_indented(e: &Element, level: usize, out: &mut String) {
    let indent = "    ".repeat(level);
    out.push_str(&indent);
    start_tag(e, out);
    if has_text(e) {
        out.push('>');
        escape_text(e.text.as_deref().unwrap_or(""), out);
        out.push_str("</");
        out.push_str(e.name);
        out.push_str(">\n");
    } else if e.children.is_empty() {
        out.push_str("/>\n");
    } else {
        out.push_str(">\n");
        for c in &e.children {
            write_indented(c, level + 1, out);
        }
        out.push_str(&indent);
        out.push_str("</");
        out.push_str(e.name);
        out.push_str(">\n");
    }
}

fn write_compact(e: &Element, out: &mut String) {
    start_tag(e, out);
    if !has_text(e) && e.children.is_empty() {
        out.push_str("/>");
        return;
    }
    out.push('>');
    if let Some(t) = &e.text {
        escape_text(t, out);
    }
    for c in &e.children {
        write_compact(c, out);
    }
    out.push_str("</");
    out.push_str(e.name);
    out.push('>');
}

/// In XML 1.0 nicht erlaubte Steuerzeichen; Java bricht dort ab, wir lassen sie weg.
fn is_invalid(c: char) -> bool {
    (c < ' ' && !matches!(c, '\t' | '\n' | '\r')) || matches!(c, '\u{FFFE}' | '\u{FFFF}')
}

fn push_char_ref_or_raw(c: char, out: &mut String) {
    let code = c as u32;
    if (0x7F..=0x9F).contains(&code) || code > 0xFFFF {
        out.push_str(&format!("&#{code};"));
    } else {
        out.push(c);
    }
}

fn escape_text(text: &str, out: &mut String) {
    for c in text.chars() {
        match c {
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '&' => out.push_str("&amp;"),
            '\r' => out.push_str("&#13;"),
            c if is_invalid(c) => {}
            c => push_char_ref_or_raw(c, out),
        }
    }
}

fn escape_attribute(text: &str, out: &mut String) {
    for c in text.chars() {
        match c {
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '&' => out.push_str("&amp;"),
            '"' => out.push_str("&quot;"),
            '\t' => out.push_str("&#9;"),
            '\n' => out.push_str("&#10;"),
            '\r' => out.push_str("&#13;"),
            c if is_invalid(c) => {}
            c => push_char_ref_or_raw(c, out),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn escapes_like_jdk() {
        let e = Element::new("outline").child(
            Element::new("node")
                .attr("zeta", "1")
                .attr("title", "a<b>c&d\"e'f\tg\nh\ri]]> \u{1F600} \u{2028}")
                .child(
                    Element::new("content")
                        .text("x<y>z&\"'\t\n\r\n]]> \u{1F600} \u{2028} \u{85} \u{7f}"),
                )
                .child(Element::new("content").text("   "))
                .child(Element::new("content").text("")),
        );
        let expected = "<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"no\"?>\n<outline>\n    <node title=\"a&lt;b&gt;c&amp;d&quot;e'f&#9;g&#10;h&#13;i]]&gt; &#128512; \u{2028}\" zeta=\"1\">\n        <content>x&lt;y&gt;z&amp;\"'\t\n&#13;\n]]&gt; &#128512; \u{2028} &#133; &#127;</content>\n        <content>   </content>\n        <content/>\n    </node>\n</outline>\n";
        assert_eq!(to_indented_document(&e), expected);
    }
}
