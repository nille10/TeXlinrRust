//! Einstieg der Tauri-App (ersetzt `Main` und den Aufbau in `view.MainWindow`).

mod commands;
mod error;
mod logging;
mod menu;
mod settings;
mod state;

use std::sync::Mutex;

use tauri::Manager;

use crate::state::AppState;

pub fn run() {
    tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_opener::init())
        .plugin(tauri_plugin_clipboard_manager::init())
        .setup(|app| {
            let config_dir = app.path().app_config_dir()?;
            let log_dir = app.path().app_log_dir()?;

            // Der Guard muss bis zum Programmende leben.
            if let Some(guard) = logging::init(&log_dir) {
                app.manage(guard);
            }
            tracing::info!(
                version = env!("CARGO_PKG_VERSION"),
                os = std::env::consts::OS,
                "TeXlinr startet"
            );

            let loaded = settings::load(&config_dir);
            commands::settings::apply_window_settings(app.handle(), &loaded);
            app.manage(AppState {
                config_dir,
                log_dir,
                settings: Mutex::new(loaded),
            });

            let menu = menu::build(app.handle())?;
            app.set_menu(menu)?;
            app.on_menu_event(|app, event| menu::handle(app, event.id().as_ref()));
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            commands::app::app_info,
            commands::app::open_manual,
            commands::app::log_message,
            commands::settings::settings_get,
            commands::settings::settings_set,
        ])
        .run(tauri::generate_context!())
        .unwrap_or_else(|e| {
            eprintln!("TeXlinr konnte nicht gestartet werden: {e}");
            std::process::exit(1);
        });
}
