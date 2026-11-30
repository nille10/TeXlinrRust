//! Native Dialoge, die Rust selbst öffnet. Pfade aus diesen Dialogen sind die einzigen
//! frei gewählten Pfade, mit denen die App arbeitet (siehe ARCHITECTURE, Abschnitt 8).
//!
//! Die `blocking_*`-Aufrufe dürfen nicht im Hauptthread laufen; alle Kommandos, die Dialoge
//! zeigen, sind deshalb `async` und laufen im Thread-Pool.

use std::path::{Path, PathBuf};

use tauri::{AppHandle, Manager};
use tauri_plugin_dialog::{
    DialogExt, FileDialogBuilder, MessageDialogButtons, MessageDialogKind, MessageDialogResult,
};

fn file_dialog(app: &AppHandle, title: &str) -> FileDialogBuilder<tauri::Wry> {
    let mut b = app.dialog().file().set_title(title);
    if let Some(w) = app.get_webview_window("main") {
        b = b.set_parent(&w);
    }
    b
}

fn into_path(p: tauri_plugin_dialog::FilePath) -> Option<PathBuf> {
    p.into_path().ok()
}

pub fn pick_folder(app: &AppHandle, title: &str, start: Option<&Path>) -> Option<PathBuf> {
    let mut b = file_dialog(app, title).set_can_create_directories(true);
    if let Some(dir) = start {
        b = b.set_directory(dir);
    }
    b.blocking_pick_folder().and_then(into_path)
}

pub fn pick_file(
    app: &AppHandle,
    title: &str,
    filters: &[(&str, &[&str])],
    start: Option<&Path>,
) -> Option<PathBuf> {
    let mut b = file_dialog(app, title);
    for (name, ext) in filters {
        b = b.add_filter(*name, ext);
    }
    if let Some(dir) = start {
        b = b.set_directory(dir);
    }
    b.blocking_pick_file().and_then(into_path)
}

pub fn pick_files(app: &AppHandle, title: &str, filters: &[(&str, &[&str])]) -> Vec<PathBuf> {
    let mut b = file_dialog(app, title);
    for (name, ext) in filters {
        b = b.add_filter(*name, ext);
    }
    b.blocking_pick_files()
        .unwrap_or_default()
        .into_iter()
        .filter_map(into_path)
        .collect()
}

/// Speichern-Dialog. Die Endung wird ergänzt, wenn sie fehlt (wie in Java).
pub fn save_file(
    app: &AppHandle,
    title: &str,
    filter: (&str, &[&str]),
    file_name: &str,
    start: Option<&Path>,
) -> Option<PathBuf> {
    let mut b = file_dialog(app, title)
        .add_filter(filter.0, filter.1)
        .set_file_name(file_name)
        .set_can_create_directories(true);
    if let Some(dir) = start {
        b = b.set_directory(dir);
    }
    let path = b.blocking_save_file().and_then(into_path)?;
    let ext = filter.1[0];
    let has_ext = path
        .extension()
        .map(|e| filter.1.iter().any(|x| e.eq_ignore_ascii_case(x)))
        .unwrap_or(false);
    Some(if has_ext {
        path
    } else {
        let mut name = path.file_name().unwrap_or_default().to_os_string();
        name.push(".");
        name.push(ext);
        path.with_file_name(name)
    })
}

pub fn error(app: &AppHandle, title: &str, message: &str) {
    app.dialog()
        .message(message)
        .title(title)
        .kind(MessageDialogKind::Error)
        .blocking_show();
}

/// OK/Abbrechen mit eigenen Beschriftungen. `true` bei OK.
pub fn confirm(app: &AppHandle, title: &str, message: &str, ok: &str) -> bool {
    let result = app
        .dialog()
        .message(message)
        .title(title)
        .kind(MessageDialogKind::Warning)
        .buttons(MessageDialogButtons::OkCancelCustom(
            ok.into(),
            "Abbrechen".into(),
        ))
        .blocking_show_with_result();
    matches!(result, MessageDialogResult::Ok | MessageDialogResult::Yes)
        || matches!(&result, MessageDialogResult::Custom(s) if s == ok)
}

pub enum SaveChoice {
    Save,
    Discard,
    Cancel,
}

/// „Änderungen speichern?“ (Java: `checkSavedStatus`).
pub fn ask_save(app: &AppHandle, project: &str) -> SaveChoice {
    let result = app
        .dialog()
        .message(format!("Änderungen an „{project}“ speichern?"))
        .title("Ungespeicherte Änderungen")
        .kind(MessageDialogKind::Warning)
        .buttons(MessageDialogButtons::YesNoCancelCustom(
            "Speichern".into(),
            "Nicht speichern".into(),
            "Abbrechen".into(),
        ))
        .blocking_show_with_result();
    match result {
        MessageDialogResult::Yes => SaveChoice::Save,
        MessageDialogResult::No => SaveChoice::Discard,
        MessageDialogResult::Custom(s) if s == "Speichern" => SaveChoice::Save,
        MessageDialogResult::Custom(s) if s == "Nicht speichern" => SaveChoice::Discard,
        _ => SaveChoice::Cancel,
    }
}
