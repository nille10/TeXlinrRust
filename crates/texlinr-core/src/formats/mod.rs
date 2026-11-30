//! Dateiformate: die Formate der Java-Version (XML, JSON, Zwischenablage, Properties) und das
//! neue Projektformat `projekt.texlinr` (ADR-001).

pub mod clipboard;
pub mod legacy_json;
pub mod legacy_xml;
pub mod properties;
pub mod texlinr;
mod xml_writer;

/// Hinweise, die beim Einlesen alter Dateien entstehen (z. B. unbekannter Spaltentyp).
pub type ImportWarnings = Vec<String>;
