use tauri::{Manager, State, Theme};

use crate::error::AppResult;
use crate::settings::{self, AppSettings};
use crate::state::AppState;

#[tauri::command]
pub fn settings_get(state: State<'_, AppState>) -> AppSettings {
    state.settings.lock().expect("settings lock").clone()
}

/// Übernimmt neue Einstellungen, speichert sie und wendet Fensteroptionen sofort an
/// (wie in der Java-Version gibt es keinen „Übernehmen“-Knopf).
#[tauri::command]
pub fn settings_set(
    app: tauri::AppHandle,
    state: State<'_, AppState>,
    settings: AppSettings,
) -> AppResult<AppSettings> {
    let settings = state
        .settings
        .lock()
        .expect("settings lock")
        .merge_from_frontend(settings);
    settings.validate()?;
    settings::save(&state.config_dir, &settings)?;
    apply_window_settings(&app, &settings);
    *state.settings.lock().expect("settings lock") = settings.clone();
    Ok(settings)
}

/// Dark Mode (native Fensterleiste) und Vollbild (= maximiert, wie `JFrame.MAXIMIZED_BOTH`).
pub fn apply_window_settings(app: &tauri::AppHandle, settings: &AppSettings) {
    if let Some(window) = app.get_webview_window("main") {
        let theme = if settings.dark_mode {
            Theme::Dark
        } else {
            Theme::Light
        };
        if let Err(e) = window.set_theme(Some(theme)) {
            tracing::debug!("Theme konnte nicht gesetzt werden: {e}");
        }
        let result = if settings.fullscreen {
            window.maximize()
        } else {
            window.unmaximize()
        };
        if let Err(e) = result {
            tracing::warn!("Fensterzustand konnte nicht gesetzt werden: {e}");
        }
    }
}
