use serde::{Deserialize, Serialize};
use tauri::State;
use tauri_plugin_opener::OpenerExt;

use crate::error::{AppError, AppResult};
use crate::state::AppState;

/// Adresse des Benutzerhandbuchs (wie `Menubar.showAbout` in der Java-Version).
pub const MANUAL_URL: &str = "https://github.com/nille10/TeXlinr/blob/main/Handbuch.md";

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
