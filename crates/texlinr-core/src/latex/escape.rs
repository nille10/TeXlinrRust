//! Maskieren von Sonderzeichen (Java: `LATEXParser.escapeLatex`).

/// Ersetzt jedes Sonderzeichen genau einmal.
pub fn escape_latex(input: &str) -> String {
    let mut sb = String::with_capacity(input.len() + 8);
    for c in input.chars() {
        match c {
            '\\' => sb.push_str("\\textbackslash{}"),
            '&' => sb.push_str("\\&"),
            '%' => sb.push_str("\\%"),
            '$' => sb.push_str("\\$"),
            '#' => sb.push_str("\\#"),
            '_' => sb.push_str("\\_"),
            '{' => sb.push_str("\\{"),
            '}' => sb.push_str("\\}"),
            '~' => sb.push_str("\\textasciitilde{}"),
            '^' => sb.push_str("\\textasciicircum{}"),
            _ => sb.push(c),
        }
    }
    sb
}

/// Zeichen, die in Abschnittstiteln nicht maskiert werden und deshalb in der Oberfläche
/// eine Warnung auslösen (ADR-003).
pub const UNESCAPED_TITLE_CHARS: [char; 9] = ['&', '%', '$', '#', '_', '{', '}', '~', '^'];

/// `true`, wenn ein Gliederungstitel Zeichen enthält, die LaTeX stören.
pub fn title_needs_warning(title: &str) -> bool {
    title.chars().any(|c| UNESCAPED_TITLE_CHARS.contains(&c))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn escapes_each_char_once() {
        assert_eq!(escape_latex("a\\b{c}"), "a\\textbackslash{}b\\{c\\}");
        assert_eq!(
            escape_latex("100% & $5 #1 a_b ~ ^"),
            "100\\% \\& \\$5 \\#1 a\\_b \\textasciitilde{} \\textasciicircum{}"
        );
    }
}
