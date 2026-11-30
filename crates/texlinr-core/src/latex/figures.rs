//! Auflösen von `\fig:label` (Java: `FigureReferenceExpander`).

use crate::model::ImageMeta;

const UNKNOWN_PREFIX: &str = "fig:";

pub struct FigureReferenceExpander<'a> {
    /// Bilder mit `:` im Label, längstes Label zuerst (stabil sortiert wie in Java).
    candidates: Vec<&'a ImageMeta>,
}

impl<'a> FigureReferenceExpander<'a> {
    /// `images` in der Reihenfolge der Bibliothek (Dateiname, ohne Groß-/Kleinschreibung).
    pub fn new(images: &'a [ImageMeta]) -> Self {
        let mut candidates: Vec<&ImageMeta> =
            images.iter().filter(|e| e.label.contains(':')).collect();
        candidates.sort_by_key(|e| std::cmp::Reverse(crate::java::utf16_len(&e.label)));
        FigureReferenceExpander { candidates }
    }

    pub fn expand(&self, text: &str) -> String {
        if !text.contains('\\') {
            return text.to_string();
        }
        let chars: Vec<char> = text.chars().collect();
        let mut out = String::with_capacity(text.len() + 128);
        let mut i = 0;
        while i < chars.len() {
            let c = chars[i];
            if c != '\\' {
                out.push(c);
                i += 1;
                continue;
            }
            // "\\" ist ein Zeilenumbruch und nie der Anfang eines Kürzels
            if i + 1 < chars.len() && chars[i + 1] == '\\' {
                out.push_str("\\\\");
                i += 2;
                continue;
            }
            if let Some(entry) = self.find_entry_at(&chars, i + 1) {
                append_block(&mut out, &entry.to_latex());
                i += 1 + entry.label.chars().count();
                continue;
            }
            if let Some(unknown) = find_unknown_reference_at(&chars, i + 1) {
                append_block(
                    &mut out,
                    &format!(
                        "\\textbf{{[Abbildung {} nicht gefunden]}}\n",
                        unknown.replace('_', "\\_")
                    ),
                );
                i += 1 + unknown.chars().count();
                continue;
            }
            out.push(c);
            i += 1;
        }
        out
    }

    fn find_entry_at(&self, text: &[char], start: usize) -> Option<&'a ImageMeta> {
        self.candidates.iter().copied().find(|entry| {
            let label: Vec<char> = entry.label.chars().collect();
            text[start.min(text.len())..].starts_with(&label) && {
                let end = start + label.len();
                end >= text.len() || !is_label_character(text[end])
            }
        })
    }
}

fn find_unknown_reference_at(text: &[char], start: usize) -> Option<String> {
    let prefix: Vec<char> = UNKNOWN_PREFIX.chars().collect();
    if !text[start.min(text.len())..].starts_with(&prefix) {
        return None;
    }
    let mut end = start + prefix.len();
    while end < text.len() && is_label_character(text[end]) {
        end += 1;
    }
    (end > start + prefix.len()).then(|| text[start..end].iter().collect())
}

fn is_label_character(c: char) -> bool {
    c.is_ascii_alphanumeric() || matches!(c, ':' | '_' | '-')
}

fn append_block(out: &mut String, block: &str) {
    if !out.is_empty() && !out.ends_with('\n') {
        out.push('\n');
    }
    out.push_str(block);
}
