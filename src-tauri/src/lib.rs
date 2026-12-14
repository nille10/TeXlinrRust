//! Einstieg der Tauri-App (ersetzt `Main` und den Aufbau in `view.MainWindow`).

mod commands;
mod dialogs;
mod error;
#[cfg(feature = "ki-chat")]
mod ki;
mod logging;
mod menu;
mod session;
mod settings;
mod state;

use tauri::{DragDropEvent, Emitter, Manager, WindowEvent};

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
            app.manage(AppState::new(config_dir, log_dir, loaded));
            #[cfg(feature = "ki-chat")]
            app.manage(ki::KiState::default());

            let menu = menu::build(app.handle())?;
            app.set_menu(menu)?;
            app.on_menu_event(|app, event| menu::handle(app, event.id().as_ref()));
            Ok(())
        })
        .on_window_event(|window, event| match event {
            // Schließen erst nach der Rückfrage zu ungespeicherten Änderungen (Frontend
            // speichert offene Eingaben und ruft dann `app_quit`).
            WindowEvent::CloseRequested { api, .. } => {
                api.prevent_close();
                if let Err(e) = window.emit("app://close-requested", ()) {
                    tracing::warn!("Schließen-Ereignis: {e}");
                    window.app_handle().exit(0);
                }
            }
            // Ins Fenster gezogene Dateien merkt sich Rust selbst; die Oberfläche fragt nur
            // `images_import_dropped` an.
            WindowEvent::DragDrop(DragDropEvent::Drop { paths, .. }) => {
                let state = window.state::<AppState>();
                *state.dropped.lock().unwrap_or_else(|e| e.into_inner()) = paths.clone();
            }
            WindowEvent::Focused(true) => {
                let _ = window.emit("app://focused", ());
            }
            _ => {}
        })
        .invoke_handler(tauri::generate_handler![
            commands::app::app_info,
            commands::app::app_features,
            #[cfg(feature = "ki-chat")]
            ki::ki_config_get,
            #[cfg(feature = "ki-chat")]
            ki::ki_config_set,
            #[cfg(feature = "ki-chat")]
            ki::ki_token_status,
            #[cfg(feature = "ki-chat")]
            ki::ki_token_set,
            #[cfg(feature = "ki-chat")]
            ki::ki_token_delete,
            #[cfg(feature = "ki-chat")]
            ki::ki_models,
            #[cfg(feature = "ki-chat")]
            ki::ki_chat,
            #[cfg(feature = "ki-chat")]
            ki::ki_cancel,
            commands::app::open_manual,
            commands::app::log_message,
            commands::app::ui_schema,
            commands::settings::settings_get,
            commands::settings::settings_set,
            commands::project::project_state,
            commands::project::project_restore_last,
            commands::project::project_new,
            commands::project::project_open,
            commands::project::project_open_recent,
            commands::project::project_forget_recent,
            commands::project::project_import,
            commands::project::project_import_tex,
            commands::project::project_save,
            commands::project::project_save_as,
            commands::project::project_close,
            commands::project::project_export_legacy,
            commands::project::app_quit,
            commands::outline::outline_add_root,
            commands::outline::outline_add_sibling,
            commands::outline::outline_add_child,
            commands::outline::outline_delete,
            commands::outline::outline_promote,
            commands::outline::outline_demote,
            commands::outline::outline_move,
            commands::outline::outline_abilities,
            commands::outline::outline_copy,
            commands::outline::outline_cut,
            commands::outline::outline_paste,
            commands::outline::outline_search,
            commands::outline::history_undo,
            commands::outline::history_redo,
            commands::outline::node_set_title,
            commands::outline::node_set_content,
            commands::outline::document_set_title,
            commands::outline::column_add,
            commands::outline::column_rename,
            commands::outline::column_remove,
            commands::outline::column_set_value,
            commands::outline::completion_items,
            commands::content::formalities_get,
            commands::content::formalities_set,
            commands::content::sources_get,
            commands::content::sources_apply,
            commands::content::sources_copy_bib,
            commands::content::sources_save_bib,
            commands::content::sources_import_bib_check,
            commands::content::sources_import_bib_apply,
            commands::content::images_refresh,
            commands::content::images_import_dialog,
            commands::content::images_import_dropped,
            commands::content::image_update,
            commands::content::image_suggest_label,
            commands::content::image_rename,
            commands::content::image_delete,
            commands::content::image_thumbnail,
            commands::content::image_copy_latex,
            commands::content::images_open_folder,
            commands::content::copy_text,
            commands::build::build_start,
            commands::build::build_cancel,
            commands::build::preview_pdf,
            commands::build::synctex_edit,
            commands::build::synctex_view,
            commands::build::export_tex,
            commands::build::export_pdf,
            commands::build::tex_status,
            commands::build::tex_redetect,
            commands::build::tex_choose_directory,
        ])
        .run(tauri::generate_context!())
        .unwrap_or_else(|e| {
            eprintln!("TeXlinr konnte nicht gestartet werden: {e}");
            std::process::exit(1);
        });
}
