//! Angaben zu einer Abbildung (Java: `model.image.ImageEntry`, `ImagePlacement`).

use serde::{Deserialize, Serialize};

use crate::java;

/// Ordner, in dem die Bilder beim Build neben `main.tex` liegen.
pub const LATEX_FOLDER: &str = "img";

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum ImagePlacement {
    #[default]
    Auto,
    Here,
    Top,
    Bottom,
    FloatPage,
    Exact,
}

impl ImagePlacement {
    pub const ALL: [ImagePlacement; 6] = [
        ImagePlacement::Auto,
        ImagePlacement::Here,
        ImagePlacement::Top,
        ImagePlacement::Bottom,
        ImagePlacement::FloatPage,
        ImagePlacement::Exact,
    ];

    pub fn code(self) -> &'static str {
        match self {
            ImagePlacement::Auto => "htbp",
            ImagePlacement::Here => "h!",
            ImagePlacement::Top => "t",
            ImagePlacement::Bottom => "b",
            ImagePlacement::FloatPage => "p",
            ImagePlacement::Exact => "H",
        }
    }

    pub fn name(self) -> &'static str {
        match self {
            ImagePlacement::Auto => "AUTO",
            ImagePlacement::Here => "HERE",
            ImagePlacement::Top => "TOP",
            ImagePlacement::Bottom => "BOTTOM",
            ImagePlacement::FloatPage => "FLOAT_PAGE",
            ImagePlacement::Exact => "EXACT",
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            ImagePlacement::Auto => "Automatisch (htbp)",
            ImagePlacement::Here => "Möglichst hier (h!)",
            ImagePlacement::Top => "Seitenanfang (t)",
            ImagePlacement::Bottom => "Seitenende (b)",
            ImagePlacement::FloatPage => "Eigene Seite (p)",
            ImagePlacement::Exact => "Exakt hier (H, Paket float)",
        }
    }

    pub fn from_name(name: Option<&str>, fallback: Self) -> Self {
        let Some(name) = name else { return fallback };
        let name = java::trim(name);
        Self::ALL
            .into_iter()
            .find(|p| p.name() == name)
            .unwrap_or(fallback)
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ImageMeta {
    pub file_name: String,
    #[serde(default)]
    pub placement: ImagePlacement,
    #[serde(default = "default_width")]
    pub width_percent: i32,
    #[serde(default)]
    pub caption: String,
    #[serde(default)]
    pub label: String,
}

fn default_width() -> i32 {
    100
}

impl ImageMeta {
    pub fn new(file_name: &str) -> Self {
        ImageMeta {
            file_name: file_name.to_string(),
            placement: ImagePlacement::Auto,
            width_percent: 100,
            caption: String::new(),
            label: String::new(),
        }
    }

    /// Java: `setWidthPercent` begrenzt auf 5 bis 100.
    pub fn set_width_percent(&mut self, width: i32) {
        self.width_percent = width.clamp(5, 100);
    }

    /// Java: `setLabel` entfernt Rand-Leerzeichen.
    pub fn set_label(&mut self, label: &str) {
        self.label = java::trim(label).to_string();
    }

    pub fn extension(&self) -> String {
        extension_of(&self.file_name)
    }

    pub fn is_pdf(&self) -> bool {
        self.extension() == "pdf"
    }

    pub fn latex_path(&self) -> String {
        format!("{LATEX_FOLDER}/{}", self.file_name)
    }

    /// Die `figure`-Umgebung (Java: `ImageEntry.toLatex`).
    pub fn to_latex(&self) -> String {
        let mut sb = String::new();
        sb.push_str(&format!("\\begin{{figure}}[{}]\n", self.placement.code()));
        sb.push_str("    \\centering\n");
        sb.push_str(&format!(
            "    \\includegraphics[width={}\\textwidth]{{{}}}\n",
            width_factor(self.width_percent),
            self.latex_path()
        ));
        if !java::is_blank(&self.caption) {
            sb.push_str(&format!(
                "    \\caption{{{}}}\n",
                collapse_line_breaks(java::trim(&self.caption))
            ));
        }
        if !java::is_blank(&self.label) {
            sb.push_str(&format!("    \\label{{{}}}\n", self.label));
        }
        sb.push_str("\\end{figure}\n");
        sb
    }
}

/// `BigDecimal.valueOf(p).movePointLeft(2).stripTrailingZeros().toPlainString()`.
pub fn width_factor(percent: i32) -> String {
    let negative = percent < 0;
    let p = percent.unsigned_abs();
    let int = p / 100;
    let frac = p % 100;
    let mut s = if frac == 0 {
        int.to_string()
    } else if frac.is_multiple_of(10) {
        format!("{int}.{}", frac / 10)
    } else {
        format!("{int}.{frac:02}")
    };
    if negative {
        s.insert(0, '-');
    }
    s
}

/// `replaceAll("\\s*\\R\\s*", " ")`; `\s` meint in Java nur ASCII-Leerraum.
fn collapse_line_breaks(text: &str) -> String {
    let is_space = |c: char| matches!(c, ' ' | '\t' | '\n' | '\u{0B}' | '\u{0C}' | '\r');
    let is_break = |c: char| {
        matches!(
            c,
            '\n' | '\u{0B}' | '\u{0C}' | '\r' | '\u{85}' | '\u{2028}' | '\u{2029}'
        )
    };
    let chars: Vec<char> = text.chars().collect();
    let mut out = String::new();
    let mut i = 0;
    while i < chars.len() {
        // Suche ab i: \s* \R \s*  (gierig, mit Rücksetzen wie die Regex-Engine)
        let mut j = i;
        while j < chars.len() && is_space(chars[j]) {
            j += 1;
        }
        // \s* ist gierig und gibt Zeichen zurück, bis \R passt.
        let mut k = j;
        let mut matched = None;
        loop {
            if k < chars.len() && is_break(chars[k]) {
                let mut end = k + 1;
                if chars[k] == '\r' && end < chars.len() && chars[end] == '\n' {
                    end += 1;
                }
                while end < chars.len() && is_space(chars[end]) {
                    end += 1;
                }
                matched = Some(end);
                break;
            }
            if k == i {
                break;
            }
            k -= 1;
        }
        match matched {
            Some(end) => {
                out.push(' ');
                i = end;
            }
            None => {
                out.push(chars[i]);
                i += 1;
            }
        }
    }
    out
}

/// Java: `ImageLibrary.extensionOf` (kleingeschrieben, ohne Punkt).
pub fn extension_of(file_name: &str) -> String {
    match file_name.rfind('.') {
        Some(dot) => file_name[dot + 1..].to_lowercase(),
        None => String::new(),
    }
}

/// Java: `ImageLibrary.stripExtension`.
pub fn strip_extension(file_name: &str) -> &str {
    match file_name.rfind('.') {
        Some(dot) if dot > 0 => &file_name[..dot],
        _ => file_name,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn width_factor_like_bigdecimal() {
        assert_eq!(width_factor(100), "1");
        assert_eq!(width_factor(80), "0.8");
        assert_eq!(width_factor(55), "0.55");
        assert_eq!(width_factor(5), "0.05");
    }

    #[test]
    fn caption_line_breaks() {
        assert_eq!(collapse_line_breaks("a\n  b"), "a b");
        assert_eq!(collapse_line_breaks("a  \r\n\n b"), "a b");
        assert_eq!(collapse_line_breaks("a  b"), "a  b");
    }
}
