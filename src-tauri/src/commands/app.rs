use serde::{Deserialize, Serialize};
use tauri::State;
use tauri_plugin_opener::OpenerExt;

use crate::error::{AppError, AppResult};
use crate::state::AppState;

/// Adresse des Benutzerhandbuchs auf der Projekt-Website (Branch `gh-pages`).
pub const MANUAL_URL: &str = "https://texlinr.de/handbuch.html";

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AppInfo {
    pub name: &'static str,
    pub version: &'static str,
    pub platform: &'static str,
    pub log_dir: String,
}

#[tauri::command]
pub fn app_info(state: State<'_, AppState>) -> AppInfo {
    AppInfo {
        name: "TeXlinr",
        version: env!("CARGO_PKG_VERSION"),
        platform: std::env::consts::OS,
        log_dir: state.log_dir.display().to_string(),
    }
}

/// Eingeschaltete Cargo-Features, die die Oberfläche kennen muss.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Features {
    /// Experimenteller KI-Assistent (`--features ki-chat`). Ohne das Feature zeigt die
    /// Oberfläche weder Knopf noch Panel noch Einstellungen dazu.
    pub ki_chat: bool,
}

#[tauri::command]
pub fn app_features() -> Features {
    Features {
        ki_chat: cfg!(feature = "ki-chat"),
    }
}

/// Öffnet das Handbuch im Standardbrowser. Die URL ist fest, das Frontend kann keine
/// beliebigen Adressen öffnen lassen.
#[tauri::command]
pub fn open_manual(app: tauri::AppHandle) -> AppResult<()> {
    app.opener()
        .open_url(MANUAL_URL, None::<&str>)
        .map_err(|e| AppError::Internal(e.to_string()))
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum LogLevel {
    Error,
    Warn,
    Info,
}

/// Leitet Meldungen des Frontends (z. B. abgefangene Fehler) in das App-Log.
#[tauri::command]
pub fn log_message(level: LogLevel, message: String) {
    let message: String = message.chars().take(2000).collect();
    match level {
        LogLevel::Error => tracing::error!(target: "frontend", "{message}"),
        LogLevel::Warn => tracing::warn!(target: "frontend", "{message}"),
        LogLevel::Info => tracing::info!(target: "frontend", "{message}"),
    }
}

// ── Auswahllisten und Beschriftungen aus dem Modell ─────────────────────────

#[derive(Serialize)]
pub struct Choice {
    pub name: &'static str,
    pub label: &'static str,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SourceTypeInfo {
    pub name: &'static str,
    pub label: &'static str,
    pub fields: Vec<&'static str>,
    pub required: Vec<&'static str>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SourceFieldInfo {
    pub name: &'static str,
    pub label: &'static str,
    pub tooltip: Option<&'static str>,
    /// Mehrzeilig (Autor, Herausgeber: eine Person pro Zeile).
    pub multiline: bool,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct UiSchema {
    pub source_types: Vec<SourceTypeInfo>,
    pub source_fields: Vec<SourceFieldInfo>,
    pub placements: Vec<Choice>,
    pub page_breaks: Vec<Choice>,
}

/// Java: `SourcePanel.tooltip`.
fn field_tooltip(f: texlinr_core::model::SourceField) -> Option<&'static str> {
    use texlinr_core::model::SourceField as F;
    match f {
        F::Author | F::Editor => Some("Eine Person pro Zeile, am besten „Nachname, Vorname“"),
        F::Pages => Some("z. B. 12-15"),
        F::Accessed => Some("Datum des Abrufs, z. B. 15.11.2026"),
        F::Url => Some("Vollständiger Link, z. B. https://www.latex-project.org/"),
        F::ThesisKind => Some("z. B. Bachelorarbeit, Masterarbeit oder Dissertation"),
        F::Doi => Some("z. B. 10.1000/xyz123"),
        _ => None,
    }
}

#[tauri::command]
pub fn ui_schema() -> UiSchema {
    use texlinr_core::model::{ImagePlacement, PageBreakMode, SourceField, SourceType};
    UiSchema {
        source_types: SourceType::ALL
            .into_iter()
            .map(|t| SourceTypeInfo {
                name: t.name(),
                label: t.label(),
                fields: t.fields().iter().map(|f| f.name()).collect(),
                required: t.required().iter().map(|f| f.name()).collect(),
            })
            .collect(),
        source_fields: SourceField::ALL
            .into_iter()
            .map(|f| SourceFieldInfo {
                name: f.name(),
                label: f.label(),
                tooltip: field_tooltip(f),
                multiline: matches!(f, SourceField::Author | SourceField::Editor),
            })
            .collect(),
        placements: ImagePlacement::ALL
            .into_iter()
            .map(|p| Choice {
                name: p.name(),
                label: p.label(),
            })
            .collect(),
        page_breaks: [
            PageBreakMode::Automatic,
            PageBreakMode::BeforeEachSection,
            PageBreakMode::Manual,
        ]
        .into_iter()
        .map(|p| Choice {
            name: p.name(),
            label: p.label(),
        })
        .collect(),
    }
}
