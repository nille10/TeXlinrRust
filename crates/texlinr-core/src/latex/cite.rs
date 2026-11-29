//! Auflösen von `\cite:schlüssel` (Java: `CitationExpander`).

use std::collections::HashSet;

use crate::java;
use crate::model::SourceEntry;

const PREFIX: &str = "\\cite:";

pub struct CitationExpander {
    known_keys: HashSet<String>,
}

impl CitationExpander {
    pub fn new(sources: &[&SourceEntry]) -> Self {
        CitationExpander {
            known_keys: sources.iter().map(|e| e.key.to_lowercase()).collect(),
        }
    }

    pub fn expand(&self, text: &str) -> String {
        if !text.contains(PREFIX) {
            return text.to_string();
        }
        let chars: Vec<char> = text.chars().collect();
        let prefix: Vec<char> = PREFIX.chars().collect();
        let mut out = String::with_capacity(text.len() + 32);
        let mut i = 0;
        while i < chars.len() {
            if chars[i..].starts_with(&prefix) && !(i > 0 && chars[i - 1] == '\\') {
                let end = i + prefix.len();
                let keys_end = read_keys(&chars, end);
                if keys_end > end {
                    let list: String = chars[end..keys_end].iter().collect();
                    self.append_citation(&mut out, &list);
                    i = keys_end;
                    continue;
                }
            }
            out.push(chars[i]);
            i += 1;
        }
        out
    }

    fn append_citation(&self, out: &mut String, key_list: &str) {
        let mut known = String::new();
        // Java: split(",") verwirft leere Teile am Ende; readKeys liefert nie ein Komma am Ende.
        for key in key_list.split(',') {
            if self.known_keys.contains(&key.to_lowercase()) {
                if !known.is_empty() {
                    known.push(',');
                }
                known.push_str(key);
            } else {
                out.push_str("\\textbf{[Quelle ");
                out.push_str(&key.replace('_', "\\_"));
                out.push_str(" nicht gefunden]}");
            }
        }
        if !known.is_empty() {
            out.push_str("\\cite{");
            out.push_str(&known);
            out.push('}');
        }
    }
}

fn read_keys(text: &[char], start: usize) -> usize {
    let mut pos = start;
    loop {
        let key_end = read_key(text, pos);
        if key_end == pos {
            // ein hängendes Komma gehört nicht dazu
            return if pos == start { start } else { pos - 1 };
        }
        pos = key_end;
        if pos < text.len() && text[pos] == ',' {
            pos += 1;
        } else {
            return pos;
        }
    }
}

fn read_key(text: &[char], start: usize) -> usize {
    let mut end = start;
    while end < text.len() {
        let c = text[end];
        let letter = java::is_letter_or_digit(c);
        let inner = matches!(c, '_' | ':' | '-' | '.');
        // Sonderzeichen nur mitten im Schlüssel, nie am Ende (Satzzeichen)
        let inner_ok =
            inner && end > start && end + 1 < text.len() && java::is_letter_or_digit(text[end + 1]);
        if !(letter || inner_ok) {
            break;
        }
        end += 1;
    }
    end
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::SourceType;

    fn src(key: &str) -> SourceEntry {
        let mut e = SourceEntry::new(SourceType::Misc);
        e.key = key.into();
        e
    }

    #[test]
    fn expands_known_and_unknown() {
        let a = src("Knuth1984");
        let b = src("Web");
        let x = CitationExpander::new(&[&a, &b]);
        assert_eq!(
            x.expand("siehe \\cite:knuth1984."),
            "siehe \\cite{knuth1984}."
        );
        assert_eq!(
            x.expand("\\cite:Web,No_pe,Knuth1984, Ende"),
            "\\textbf{[Quelle No\\_pe nicht gefunden]}\\cite{Web,Knuth1984}, Ende"
        );
        assert_eq!(x.expand("\\\\cite:Web"), "\\\\cite:Web");
        assert_eq!(x.expand("\\cite: x"), "\\cite: x");
    }
}
