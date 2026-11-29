//! Nachbildungen von Java-Zeichen- und String-Funktionen.
//!
//! Die LaTeX- und BibTeX-Ausgabe muss byte-gleich zur Java-Version bleiben. Deshalb verwenden
//! alle Stellen, die in Java `Character.isLetterOrDigit`, `String.strip`, `String.trim`,
//! `\R` usw. nutzen, diese Funktionen statt der (leicht abweichenden) Rust-Entsprechungen.

use unicode_general_category::{get_general_category, GeneralCategory as G};

/// `Character.isLetterOrDigit(char)`: Kategorien Lu, Ll, Lt, Lm, Lo und Nd.
pub fn is_letter_or_digit(c: char) -> bool {
    // Java arbeitet mit UTF-16-Einheiten; Zeichen außerhalb der BMP sind dort zwei Surrogate,
    // für die isLetterOrDigit(char) immer false liefert.
    if (c as u32) > 0xFFFF {
        return false;
    }
    matches!(
        get_general_category(c),
        G::UppercaseLetter
            | G::LowercaseLetter
            | G::TitlecaseLetter
            | G::ModifierLetter
            | G::OtherLetter
            | G::DecimalNumber
    )
}

/// Regex-Klasse `\p{L}` oder `\p{N}` (Java).
pub fn is_letter_or_number(c: char) -> bool {
    matches!(
        get_general_category(c),
        G::UppercaseLetter
            | G::LowercaseLetter
            | G::TitlecaseLetter
            | G::ModifierLetter
            | G::OtherLetter
            | G::DecimalNumber
            | G::LetterNumber
            | G::OtherNumber
    )
}

/// Regex-Klasse `\p{M}` (Java).
pub fn is_mark(c: char) -> bool {
    matches!(
        get_general_category(c),
        G::NonspacingMark | G::SpacingMark | G::EnclosingMark
    )
}

/// `Character.isWhitespace(int)`.
pub fn is_whitespace(c: char) -> bool {
    match c {
        '\t' | '\n' | '\u{0B}' | '\u{0C}' | '\r' | '\u{1C}' | '\u{1D}' | '\u{1E}' | '\u{1F}' => {
            true
        }
        '\u{00A0}' | '\u{2007}' | '\u{202F}' => false,
        _ => matches!(
            get_general_category(c),
            G::SpaceSeparator | G::LineSeparator | G::ParagraphSeparator
        ),
    }
}

/// `String.strip()`.
pub fn strip(s: &str) -> &str {
    s.trim_matches(is_whitespace)
}

/// `String.isBlank()`.
pub fn is_blank(s: &str) -> bool {
    s.chars().all(is_whitespace)
}

/// `String.trim()`: entfernt alle Zeichen bis einschließlich U+0020 an beiden Enden.
pub fn trim(s: &str) -> &str {
    s.trim_matches(|c: char| c <= ' ')
}

/// Teilt wie `split("\\R")` in Java (inklusive des Verhaltens, leere Teile am Ende zu verwerfen).
pub fn split_linebreaks(s: &str) -> Vec<&str> {
    let mut parts = Vec::new();
    let bytes = s.as_bytes();
    let mut start = 0;
    let mut i = 0;
    while i < s.len() {
        let c = s[i..].chars().next().unwrap();
        let len = c.len_utf8();
        let is_break = matches!(
            c,
            '\n' | '\u{0B}' | '\u{0C}' | '\r' | '\u{85}' | '\u{2028}' | '\u{2029}'
        );
        if is_break {
            parts.push(&s[start..i]);
            if c == '\r' && i + 1 < s.len() && bytes[i + 1] == b'\n' {
                i += 2;
            } else {
                i += len;
            }
            start = i;
        } else {
            i += len;
        }
    }
    parts.push(&s[start..]);
    // String.split entfernt leere Teile am Ende.
    while parts.len() > 1 && parts.last().is_some_and(|p| p.is_empty()) {
        parts.pop();
    }
    if parts.len() == 1 && parts[0].is_empty() && !s.is_empty() {
        parts.clear();
    }
    parts
}

/// `String.lines()`: trennt an `\n`, `\r` und `\r\n`, ohne leere letzte Zeile.
pub fn lines(s: &str) -> Vec<&str> {
    let mut out = Vec::new();
    let mut start = 0;
    let b = s.as_bytes();
    let mut i = 0;
    while i < b.len() {
        if b[i] == b'\n' || b[i] == b'\r' {
            out.push(&s[start..i]);
            if b[i] == b'\r' && i + 1 < b.len() && b[i + 1] == b'\n' {
                i += 1;
            }
            start = i + 1;
        }
        i += 1;
    }
    if start < b.len() {
        out.push(&s[start..]);
    }
    out
}

/// Länge in UTF-16-Einheiten, wie `String.length()`.
pub fn utf16_len(s: &str) -> usize {
    s.chars().map(char::len_utf16).sum()
}

/// `s.substring(0, n)` auf UTF-16-Basis; ein angeschnittenes Surrogatpaar wird ganz weggelassen.
pub fn utf16_prefix(s: &str, n: usize) -> &str {
    let mut units = 0;
    for (i, c) in s.char_indices() {
        if units + c.len_utf16() > n {
            return &s[..i];
        }
        units += c.len_utf16();
    }
    s
}

/// `Boolean.parseBoolean`.
pub fn parse_boolean(s: &str) -> bool {
    s.eq_ignore_ascii_case("true")
}

/// `Integer.parseInt` (ohne trim, wie in Java).
pub fn parse_int(s: &str) -> Option<i32> {
    let digits = s.strip_prefix('+').unwrap_or(s);
    if digits.is_empty() || digits.starts_with('+') {
        return None;
    }
    s.parse::<i32>().ok().filter(|_| {
        let body = s.trim_start_matches(['+', '-']);
        !body.is_empty() && body.chars().all(|c| c.is_ascii_digit())
    })
}

/// `String.format(Locale.ROOT, "%.1f", value)`.
///
/// Java rundet die kürzeste Dezimaldarstellung des double kaufmännisch (HALF_UP);
/// Rust würde den exakten Binärwert runden. Deshalb wird hier die kürzeste Darstellung
/// (die Rust und Java gleich liefern) als Text gerundet.
pub fn format_one_decimal(value: f64) -> String {
    let negative = value < 0.0;
    let text = format!("{}", value.abs());
    let (int_part, frac_part) = match text.split_once('.') {
        Some((i, f)) => (i.to_string(), f.to_string()),
        None => (text.clone(), String::new()),
    };
    let mut digits: Vec<u8> = int_part.bytes().map(|b| b - b'0').collect();
    let first = frac_part.bytes().next().map(|b| b - b'0').unwrap_or(0);
    let round_up = frac_part.as_bytes().get(1).map(|b| b - b'0').unwrap_or(0) >= 5;
    digits.push(first);
    if round_up {
        let mut i = digits.len();
        loop {
            if i == 0 {
                digits.insert(0, 1);
                break;
            }
            i -= 1;
            if digits[i] == 9 {
                digits[i] = 0;
            } else {
                digits[i] += 1;
                break;
            }
        }
    }
    let frac = digits.pop().unwrap();
    let int: String = digits.iter().map(|d| (d + b'0') as char).collect();
    let int = if int.is_empty() { "0".to_string() } else { int };
    format!("{}{}.{}", if negative { "-" } else { "" }, int, frac)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn letter_or_digit_like_java() {
        assert!(is_letter_or_digit('ä'));
        assert!(is_letter_or_digit('7'));
        assert!(!is_letter_or_digit('_'));
        assert!(!is_letter_or_digit('²')); // No, nicht Nd
        assert!(!is_letter_or_digit('😀'));
    }

    #[test]
    fn whitespace_like_java() {
        assert!(is_whitespace(' '));
        assert!(is_whitespace('\u{2003}'));
        assert!(!is_whitespace('\u{00A0}'));
        assert_eq!(strip("\u{2003} a \t"), "a");
        assert_eq!(trim("\u{0001} a \u{2003}"), "a \u{2003}");
    }

    #[test]
    fn split_like_java() {
        assert_eq!(split_linebreaks("a\r\nb\nc\n\n"), vec!["a", "b", "c"]);
        assert_eq!(split_linebreaks("\na"), vec!["", "a"]);
        assert!(split_linebreaks("\n\n").is_empty());
        assert_eq!(split_linebreaks(""), vec![""]);
        assert_eq!(lines("a\r\n\nb\r"), vec!["a", "", "b"]);
    }

    #[test]
    fn one_decimal_like_java() {
        assert_eq!(format_one_decimal(148.0), "148.0");
        assert_eq!(format_one_decimal(148.0 * 2f64.sqrt()), "209.3");
        assert_eq!(format_one_decimal(8.0 * 25.4 * 2f64.sqrt()), "287.4");
        assert_eq!(format_one_decimal(76.19999999999999), "76.2");
        assert_eq!(format_one_decimal(0.25), "0.3");
        assert_eq!(format_one_decimal(9.96), "10.0");
    }

    #[test]
    fn parse_int_like_java() {
        assert_eq!(parse_int("210"), Some(210));
        assert_eq!(parse_int("-3"), Some(-3));
        assert_eq!(parse_int("+4"), Some(4));
        assert_eq!(parse_int(" 4"), None);
        assert_eq!(parse_int("4.0"), None);
        assert_eq!(parse_int(""), None);
    }
}
