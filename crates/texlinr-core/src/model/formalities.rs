//! Formalitäten des LaTeX-Dokuments (Java: `LatexSettings`, `LatexMetadata`,
//! `LatexExportMode`, `PageBreakMode`).

use serde::{Deserialize, Serialize};

use crate::java;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum LatexExportMode {
    #[default]
    Standard,
    Expert,
}

impl LatexExportMode {
    pub fn name(self) -> &'static str {
        match self {
            LatexExportMode::Standard => "STANDARD",
            LatexExportMode::Expert => "EXPERT",
        }
    }

    /// Java: `LatexSettings.modeFromName` (unbekannt, `null` und `CANCELLED` → STANDARD).
    pub fn from_name(name: Option<&str>) -> Self {
        match name.map(java::trim) {
            Some("EXPERT") => LatexExportMode::Expert,
            _ => LatexExportMode::Standard,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum PageBreakMode {
    #[default]
    Automatic,
    BeforeEachSection,
    Manual,
}

impl PageBreakMode {
    pub fn name(self) -> &'static str {
        match self {
            PageBreakMode::Automatic => "AUTOMATIC",
            PageBreakMode::BeforeEachSection => "BEFORE_EACH_SECTION",
            PageBreakMode::Manual => "MANUAL",
        }
    }

    /// Beschriftung wie `toString()` in Java.
    pub fn label(self) -> &'static str {
        match self {
            PageBreakMode::Automatic => "Automatisch",
            PageBreakMode::BeforeEachSection => "Vor jedem Haupteintrag",
            PageBreakMode::Manual => "Manuell",
        }
    }

    /// Java: `PageBreakMode.fromName(name, fallback)`.
    pub fn from_name(name: Option<&str>, fallback: Self) -> Self {
        match name.map(java::trim) {
            Some("AUTOMATIC") => PageBreakMode::Automatic,
            Some("BEFORE_EACH_SECTION") => PageBreakMode::BeforeEachSection,
            Some("MANUAL") => PageBreakMode::Manual,
            _ => fallback,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct LatexMetadata {
    pub fachbereich: String,
    pub abteilung: String,
    pub titel: String,
    pub art_der_arbeit: String,
    pub autoren: Vec<String>,
    pub ort: String,
    pub betreuer: Vec<String>,
    /// Datum auf der Titelseite; leer heißt „heute“ (`\today`). Neu gegenüber Java.
    #[serde(default)]
    pub datum: String,
}

impl Default for LatexMetadata {
    fn default() -> Self {
        LatexMetadata {
            fachbereich: "Technik".into(),
            abteilung: "Elektrotechnik und Informatik".into(),
            titel: String::new(),
            art_der_arbeit: "Bericht".into(),
            autoren: Vec::new(),
            ort: "Deine Stadt".into(),
            betreuer: Vec::new(),
            datum: String::new(),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct LatexSettings {
    pub mode: LatexExportMode,
    pub cover_page: bool,
    pub metadata: LatexMetadata,
    pub page_width: i32,
    pub page_unit: String,
    pub page_break_mode: PageBreakMode,
    pub show_page_numbers: bool,
    pub logo_label: String,
    /// Eigene Zeilen für die Präambel (Pakete, Befehle), direkt vor `\begin{document}`.
    /// Neu gegenüber Java.
    #[serde(default)]
    pub preamble: String,
    /// Abbildungsverzeichnis (`\listoffigures`) einfügen. Neu gegenüber Java, aus.
    #[serde(default)]
    pub list_of_figures: bool,
}

impl Default for LatexSettings {
    fn default() -> Self {
        LatexSettings {
            mode: LatexExportMode::Standard,
            cover_page: true,
            metadata: LatexMetadata::default(),
            page_width: 210,
            page_unit: "mm".into(),
            page_break_mode: PageBreakMode::Automatic,
            show_page_numbers: true,
            logo_label: String::new(),
            preamble: String::new(),
            list_of_figures: false,
        }
    }
}

impl LatexSettings {
    /// Wendet die Regeln des Java-Konstruktors an (Breite ≤ 0 → 210, leere Einheit → mm,
    /// Logo-Label bereinigt).
    pub fn normalized(mut self) -> Self {
        if self.page_width <= 0 {
            self.page_width = 210;
        }
        if java::is_blank(&self.page_unit) {
            self.page_unit = "mm".into();
        }
        self.logo_label = normalize_logo_label(&self.logo_label);
        self
    }

    /// Seitenbreite in Millimetern (Java: `LATEXParser.pageWidthMm`).
    pub fn page_width_mm(&self) -> f64 {
        let w = self.page_width as f64;
        match self.page_unit.to_lowercase().as_str() {
            "cm" => w * 10.0,
            "inch" | "in" => w * 25.4,
            _ => w,
        }
    }

    /// `true`, wenn die Seitenbreite DIN A4 (210 mm) entspricht.
    pub fn is_a4(&self) -> bool {
        (self.page_width_mm() - 210.0).abs() < 0.5
    }

    /// Optionen für das geometry-Paket (Java: `paperOptions`).
    pub fn paper_options(&self) -> String {
        if self.is_a4() {
            return "a4paper".into();
        }
        let width = self.page_width_mm();
        let height = width * 2f64.sqrt();
        format!(
            "paperwidth={}mm, paperheight={}mm",
            java::format_one_decimal(width),
            java::format_one_decimal(height)
        )
    }
}

/// Java: `LatexSettings.normalizeLogoLabel` (Rand-Leerzeichen und führende Backslashes weg).
pub fn normalize_logo_label(input: &str) -> String {
    let mut label = java::trim(input);
    while let Some(rest) = label.strip_prefix('\\') {
        label = java::trim(rest);
    }
    label.to_string()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn normalizes_like_java_constructor() {
        let s = LatexSettings {
            page_width: 0,
            page_unit: "  ".into(),
            logo_label: " \\\\ fig:logo ".into(),
            ..Default::default()
        }
        .normalized();
        assert_eq!(s.page_width, 210);
        assert_eq!(s.page_unit, "mm");
        assert_eq!(s.logo_label, "fig:logo");
    }

    #[test]
    fn paper_options() {
        let mut s = LatexSettings {
            page_width: 148,
            ..Default::default()
        };
        assert_eq!(s.paper_options(), "paperwidth=148.0mm, paperheight=209.3mm");
        s.page_width = 21;
        s.page_unit = "CM".into();
        assert_eq!(s.paper_options(), "a4paper");
        s.page_width = 8;
        s.page_unit = "inch".into();
        assert_eq!(s.paper_options(), "paperwidth=203.2mm, paperheight=287.4mm");
    }
}
