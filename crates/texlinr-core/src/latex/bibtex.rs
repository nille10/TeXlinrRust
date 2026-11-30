//! Schreiben der `.bib`-Datei (Java: `BibtexWriter`).

use std::collections::HashSet;

use crate::java;
use crate::model::{SourceEntry, SourceField, SourceType};

/// Quellen mit gültigem, eindeutigem Schlüssel (Groß-/Kleinschreibung egal), in Eingabereihenfolge.
pub fn usable(entries: &[SourceEntry]) -> Vec<&SourceEntry> {
    let mut seen = HashSet::new();
    entries
        .iter()
        .filter(|e| SourceEntry::is_valid_key(&e.key))
        .filter(|e| seen.insert(e.key.to_lowercase()))
        .collect()
}

/// Alle brauchbaren Quellen, durch eine Leerzeile getrennt.
pub fn write_all(entries: &[SourceEntry]) -> String {
    write_usable(&usable(entries))
}

pub fn write_usable(entries: &[&SourceEntry]) -> String {
    let mut sb = String::new();
    for e in entries {
        if !sb.is_empty() {
            sb.push('\n');
        }
        sb.push_str(&write_entry(e));
    }
    sb
}

pub fn write_entry(entry: &SourceEntry) -> String {
    let source_type = entry.source_type;
    let kind = java::strip(entry.get(SourceField::ThesisKind)).to_string();
    let doctoral = source_type == SourceType::Thesis && is_doctoral(&kind);
    let bib_type = if source_type == SourceType::Thesis {
        if doctoral {
            "phdthesis"
        } else {
            "mastersthesis"
        }
    } else {
        source_type.bib_type()
    };

    // LinkedHashMap: Reihenfolge des ersten Einfügens, spätere put() überschreiben den Wert.
    let mut out: Vec<(String, String)> = Vec::new();
    let mut put = |key: &str, value: String| {
        if let Some(slot) = out.iter_mut().find(|(k, _)| k == key) {
            slot.1 = value;
        } else {
            out.push((key.to_string(), value));
        }
    };
    let mut note_parts: Vec<String> = Vec::new();

    for f in SourceField::ALL {
        if !source_type.has_field(f) {
            continue;
        }
        let v = java::strip(entry.get(f));
        if v.is_empty() {
            continue;
        }
        match f {
            SourceField::Author => put(
                "author",
                format!("{{{}}}", people(v, entry.corporate_author)),
            ),
            SourceField::Editor => put("editor", format!("{{{}}}", people(v, false))),
            SourceField::Url => {
                let url: String = v.split(is_regex_space).collect();
                if source_type.link_as_howpublished() {
                    put("howpublished", format!("{{\\url{{{url}}}}}"));
                } else {
                    put("url", format!("{{{url}}}"));
                }
            }
            SourceField::Doi => put("doi", format!("{{{}}}", strip_doi_prefix(v))),
            SourceField::Pages => put("pages", format!("{{{}}}", page_ranges(&escape(v)))),
            SourceField::ThesisKind => {
                if !doctoral {
                    put("type", format!("{{{}}}", escape(v)));
                }
            }
            SourceField::Accessed => note_parts.push(format!("Abgerufen am: {}", escape(v))),
            SourceField::Note => note_parts.push(escape(v)),
            _ => put(f.bib_name(), format!("{{{}}}", escape(v))),
        }
    }
    if !note_parts.is_empty() {
        put("note", format!("{{{}}}", note_parts.join("; ")));
    }

    let width = out.iter().map(|(k, _)| k.len()).max().unwrap_or(0);
    let mut sb = format!("@{bib_type}{{{},\n", entry.key);
    let count = out.len();
    for (i, (key, value)) in out.iter().enumerate() {
        sb.push_str("  ");
        sb.push_str(key);
        sb.push_str(&" ".repeat(width - key.len()));
        sb.push_str(" = ");
        sb.push_str(value);
        sb.push_str(if i + 1 < count { ",\n" } else { "\n" });
    }
    sb.push_str("}\n");
    sb
}

fn is_regex_space(c: char) -> bool {
    matches!(c, ' ' | '\t' | '\n' | '\u{0B}' | '\u{0C}' | '\r')
}

fn is_doctoral(kind: &str) -> bool {
    let k = kind.to_lowercase();
    k.contains("diss") || k.contains("phd") || k.contains("promotion")
}

/// `replaceFirst("(?i)^https?://(dx\\.)?doi\\.org/", "")`
fn strip_doi_prefix(v: &str) -> &str {
    let lower = v.to_ascii_lowercase();
    for prefix in [
        "https://dx.doi.org/",
        "http://dx.doi.org/",
        "https://doi.org/",
        "http://doi.org/",
    ] {
        if lower.starts_with(prefix) && v.is_char_boundary(prefix.len()) {
            return &v[prefix.len()..];
        }
    }
    v
}

/// `replaceAll("(?<=\\d)\\s*[-–—]+\\s*(?=\\d)", "--")`
fn page_ranges(text: &str) -> String {
    let chars: Vec<char> = text.chars().collect();
    let mut out = String::new();
    let mut i = 0;
    while i < chars.len() {
        if i > 0 && chars[i - 1].is_ascii_digit() {
            let mut j = i;
            while j < chars.len() && is_regex_space(chars[j]) {
                j += 1;
            }
            let dash_start = j;
            while j < chars.len() && matches!(chars[j], '-' | '–' | '—') {
                j += 1;
            }
            if j > dash_start {
                while j < chars.len() && is_regex_space(chars[j]) {
                    j += 1;
                }
                if j < chars.len() && chars[j].is_ascii_digit() {
                    out.push_str("--");
                    i = j;
                    continue;
                }
            }
        }
        out.push(chars[i]);
        i += 1;
    }
    out
}

fn people(text: &str, corporate: bool) -> String {
    let mut parts = Vec::new();
    for line in java::split_linebreaks(text) {
        let t = java::strip(line);
        if t.is_empty() {
            continue;
        }
        if corporate {
            parts.push(format!("{{{}}}", escape(t)));
        } else if t.starts_with('{') && t.ends_with('}') {
            parts.push(t.to_string());
        } else {
            parts.push(escape(&surname_first(t)));
        }
    }
    parts.join(" and ")
}

fn surname_first(name: &str) -> String {
    if name.contains(',') {
        return name.to_string();
    }
    match name.rfind(' ') {
        None => name.to_string(),
        Some(space) => format!("{}, {}", &name[space + 1..], java::strip(&name[..space])),
    }
}

/// Java: `BibtexWriter.escape` (Klammern bleiben, wenn sie ausgeglichen sind).
pub fn escape(input: &str) -> String {
    let balanced = braces_balanced(input);
    let mut sb = String::with_capacity(input.len() + 8);
    for c in input.chars() {
        match c {
            '\\' => sb.push_str("\\textbackslash{}"),
            '&' => sb.push_str("\\&"),
            '%' => sb.push_str("\\%"),
            '$' => sb.push_str("\\$"),
            '#' => sb.push_str("\\#"),
            '_' => sb.push_str("\\_"),
            '{' => sb.push_str(if balanced { "{" } else { "\\{" }),
            '}' => sb.push_str(if balanced { "}" } else { "\\}" }),
            '\n' | '\r' => sb.push(' '),
            _ => sb.push(c),
        }
    }
    sb
}

fn braces_balanced(s: &str) -> bool {
    let mut depth = 0i32;
    for c in s.chars() {
        if c == '{' {
            depth += 1;
        } else if c == '}' {
            depth -= 1;
            if depth < 0 {
                return false;
            }
        }
    }
    depth == 0
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn page_ranges_like_java() {
        assert_eq!(page_ranges("12 - 34, 56–78"), "12--34, 56--78");
        assert_eq!(page_ranges("12-"), "12-");
        assert_eq!(page_ranges("a-1"), "a-1");
        assert_eq!(page_ranges("1 -- 2"), "1--2");
    }
}
