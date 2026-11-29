//! Lesen von Java-Properties-Dateien (für `img/figures.properties` beim Import).

use std::collections::HashMap;

/// Liest eine Properties-Datei wie `java.util.Properties.load(Reader)`.
pub fn parse(text: &str) -> HashMap<String, String> {
    let mut map = HashMap::new();
    let mut logical_lines: Vec<String> = Vec::new();
    let mut current = String::new();
    // Nach einer Fortsetzung (ungerade Anzahl Backslashes am Zeilenende) wird der führende
    // Leerraum der nächsten Zeile übersprungen.
    let mut skip_ws = false;
    let mut physical = text.split('\n').peekable();
    while let Some(raw) = physical.next() {
        let line = raw.strip_suffix('\r').unwrap_or(raw);
        for c in line.chars() {
            if skip_ws && matches!(c, ' ' | '\t' | '\u{0C}') {
                continue;
            }
            skip_ws = false;
            current.push(c);
        }
        let trailing = current.chars().rev().take_while(|c| *c == '\\').count();
        if trailing % 2 == 1 && physical.peek().is_some() {
            current.pop();
            skip_ws = true;
        } else {
            logical_lines.push(std::mem::take(&mut current));
            skip_ws = false;
        }
    }

    for line in logical_lines {
        let line = line.trim_start_matches([' ', '\t', '\u{0C}']);
        if line.is_empty() || line.starts_with('#') || line.starts_with('!') {
            continue;
        }
        let chars: Vec<char> = line.chars().collect();
        let mut key_end = 0;
        let mut escaped = false;
        while key_end < chars.len() {
            let c = chars[key_end];
            if escaped {
                escaped = false;
            } else if c == '\\' {
                escaped = true;
            } else if matches!(c, '=' | ':' | ' ' | '\t' | '\u{0C}') {
                break;
            }
            key_end += 1;
        }
        let key: String = chars[..key_end].iter().collect();
        let mut v = key_end;
        while v < chars.len() && matches!(chars[v], ' ' | '\t' | '\u{0C}') {
            v += 1;
        }
        if v < chars.len() && matches!(chars[v], '=' | ':') {
            v += 1;
        }
        while v < chars.len() && matches!(chars[v], ' ' | '\t' | '\u{0C}') {
            v += 1;
        }
        let value: String = chars[v..].iter().collect();
        map.insert(unescape(&key), unescape(&value));
    }
    map
}

fn unescape(s: &str) -> String {
    let chars: Vec<char> = s.chars().collect();
    let mut units: Vec<u16> = Vec::new();
    let mut buf = [0u16; 2];
    let mut i = 0;
    while i < chars.len() {
        let c = chars[i];
        if c == '\\' && i + 1 < chars.len() {
            let e = chars[i + 1];
            i += 2;
            match e {
                't' => units.push('\t' as u16),
                'n' => units.push('\n' as u16),
                'r' => units.push('\r' as u16),
                'f' => units.push(0x0C),
                'u' => {
                    let hex: String = chars[i..(i + 4).min(chars.len())].iter().collect();
                    if let Ok(v) = u16::from_str_radix(&hex, 16) {
                        units.push(v);
                        i += 4;
                    }
                }
                other => units.extend_from_slice(other.encode_utf16(&mut buf)),
            }
        } else {
            units.extend_from_slice(c.encode_utf16(&mut buf));
            i += 1;
        }
    }
    String::from_utf16_lossy(&units)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_java_properties() {
        let p = parse("#c\n! c\na.png.label=fig\\:a\nb = x\\n  y\nc:\\u00e4\\u0025\n  d  wert mit  leer \ne=lang\\\n   fortgesetzt\n");
        assert_eq!(p["a.png.label"], "fig:a");
        assert_eq!(p["b"], "x\n  y");
        assert_eq!(p["c"], "ä%");
        assert_eq!(p["d"], "wert mit  leer ");
        assert_eq!(p["e"], "langfortgesetzt");
    }
}
