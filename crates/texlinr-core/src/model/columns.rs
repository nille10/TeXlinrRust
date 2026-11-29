//! Zusatzspalten neben der Gliederung (Java: `model.columns`).

use serde::{Deserialize, Serialize};

use crate::java;

/// Maximale Länge eines Spaltentitels (Java: `Column.MAX_TITLE_CHARS`).
pub const MAX_TITLE_CHARS: usize = 20;

/// Stabile Kennung einer Spalte innerhalb eines Projekts.
pub type ColumnId = u32;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum ColumnType {
    Checkbox,
    Textfield,
}

impl ColumnType {
    /// Name wie `ColumnType.name()` in Java.
    pub fn name(self) -> &'static str {
        match self {
            ColumnType::Checkbox => "CHECKBOX",
            ColumnType::Textfield => "TEXTFIELD",
        }
    }

    /// Anzeigename wie `ColumnType.toString()` in Java (steht so in alten JSON-Dateien).
    pub fn display_name(self) -> &'static str {
        match self {
            ColumnType::Checkbox => "Checkbox",
            ColumnType::Textfield => "Textfeld",
        }
    }

    /// Liest `name()` oder (Behebung ADR-003) den Anzeigenamen aus alten JSON-Dateien.
    pub fn parse(text: &str) -> Option<Self> {
        match java::trim(text) {
            "CHECKBOX" | "Checkbox" => Some(ColumnType::Checkbox),
            "TEXTFIELD" | "Textfeld" => Some(ColumnType::Textfield),
            _ => None,
        }
    }

    pub fn default_value(self) -> ColumnValue {
        match self {
            ColumnType::Checkbox => ColumnValue::Bool(false),
            ColumnType::Textfield => ColumnValue::Text(String::new()),
        }
    }

    /// Wandelt einen gespeicherten Text in einen Wert dieses Typs (Java: `Boolean.parseBoolean` bzw. Text).
    pub fn value_from_text(self, raw: &str) -> ColumnValue {
        match self {
            ColumnType::Checkbox => ColumnValue::Bool(java::parse_boolean(raw)),
            ColumnType::Textfield => ColumnValue::Text(raw.to_string()),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(untagged)]
pub enum ColumnValue {
    Bool(bool),
    Text(String),
}

impl ColumnValue {
    /// Text wie `String.valueOf(value)` in Java.
    pub fn to_java_string(&self) -> String {
        match self {
            ColumnValue::Bool(b) => b.to_string(),
            ColumnValue::Text(t) => t.clone(),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Column {
    pub id: ColumnId,
    pub title: String,
    #[serde(rename = "type")]
    pub column_type: ColumnType,
}

impl Column {
    pub fn new(id: ColumnId, title: &str, column_type: ColumnType) -> Self {
        Column {
            id,
            title: cap_title(title).to_string(),
            column_type,
        }
    }
}

/// Kürzt einen Titel auf [`MAX_TITLE_CHARS`] UTF-16-Einheiten (Java: `Column.cap`).
pub fn cap_title(title: &str) -> &str {
    java::utf16_prefix(title, MAX_TITLE_CHARS)
}
