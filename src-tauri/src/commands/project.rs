//! Projekt anlegen, öffnen, importieren, speichern, schließen (Java: `FileController`).

use std::path::{Path, PathBuf};

use serde::Serialize;
use tauri::{AppHandle, Manager, State};
use texlinr_core::formats::{legacy_json, legacy_xml};
use texlinr_core::model::Project;
use texlinr_core::project_dir::{self, ProjectPaths};

use crate::dialogs::{self, SaveChoice};
use crate::error::{AppError, AppResult};
use crate::session::{suggested_file_base, Session, Snapshot};
use crate::state::AppState;

/// Steht in jeder gespeicherten Projektdatei.
pub const GENERATOR: &str = concat!("TeXlinr ", env!("CARGO_PKG_VERSION"));

const LEGACY_FILTER: (&str, &[&str]) = ("TeXlinr 1.x (*.xml, *.json)", &["xml", "json"]);
const TEX_FILTER: (&str, &[&str]) = ("LaTeX-Dokument (*.tex)", &["tex"]);
const PROJECT_FILTER: (&str, &[&str]) = ("TeXlinr-Projekt (projekt.texlinr)", &["texlinr"]);

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RecentProject {
    pub path: String,
    pub name: String,
    pub exists: bool,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ProjectState {
    pub snapshot: Option<Snapshot>,
    pub recent: Vec<RecentProject>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ImportReport {
    pub snapshot: Snapshot,
    pub warnings: Vec<String>,
    pub copied_images: Vec<String>,
}

/// Fenstertitel wie in Java mit „* “ für ungespeicherte Änderungen, ergänzt um den
/// Projektnamen.
pub fn update_window_title(app: &AppHandle, session: Option<&Session>) {
    let title = match session {
        Some(s) => format!("{}TeXlinr – {}", if s.dirty { "* " } else { "" }, s.name()),
        None => "TeXlinr".to_string(),
    };
    if let Some(w) = app.get_webview_window("main") {
        if let Err(e) = w.set_title(&title) {
            tracing::debug!("Fenstertitel: {e}");
        }
    }
}

/// Fenstertitel nach einer Änderung im geöffneten Projekt.
pub fn refresh_title(app: &AppHandle, state: &AppState) {
    let guard = state.session();
    update_window_title(app, guard.as_ref());
}

fn recent(state: &AppState) -> Vec<RecentProject> {
    state
        .settings()
        .recent_projects
        .iter()
        .map(|p| {
            let path = PathBuf::from(p);
            RecentProject {
                name: path
                    .file_name()
                    .map(|n| n.to_string_lossy().into_owned())
                    .unwrap_or_else(|| p.clone()),
                exists: ProjectPaths::new(&path).project_file().is_file(),
                path: p.clone(),
            }
        })
        .collect()
}

fn save_current(state: &AppState) -> AppResult<()> {
    state.with_session(|s| {
        project_dir::save(&s.paths, &s.project, GENERATOR)?;
        s.dirty = false;
        Ok(())
    })
}

/// Fragt bei ungespeicherten Änderungen nach (Java: `checkSavedStatus`). `false` = Abbruch.
pub fn ensure_saved(app: &AppHandle, state: &AppState) -> AppResult<bool> {
    let name = {
        let guard = state.session();
        match guard.as_ref() {
            Some(s) if s.dirty => s.name(),
            _ => return Ok(true),
        }
    };
    match dialogs::ask_save(app, &name) {
        SaveChoice::Save => match save_current(state) {
            Ok(()) => Ok(true),
            Err(e) => {
                dialogs::error(app, "Speichern fehlgeschlagen", &e.to_string());
                Ok(false)
            }
        },
        SaveChoice::Discard => Ok(true),
        SaveChoice::Cancel => Ok(false),
    }
}

/// Macht `project` zum geöffneten Projekt.
fn install(app: &AppHandle, state: &AppState, paths: ProjectPaths, project: Project) -> Snapshot {
    let mut session = Session::new(paths, project);
    if let Err(e) = session.refresh_images() {
        tracing::warn!("Bilderordner konnte nicht gelesen werden: {e}");
    }
    let path = session.paths.root.display().to_string();
    state.update_settings(|s| s.remember_project(&path));
    let snapshot = session.snapshot();
    update_window_title(app, Some(&session));
    *state.session() = Some(session);
    snapshot
}

fn open_paths(app: &AppHandle, state: &AppState, paths: ProjectPaths) -> AppResult<Snapshot> {
    let project = project_dir::open(&paths)?;
    Ok(install(app, state, paths, project))
}

fn parent_hint(state: &AppState) -> Option<PathBuf> {
    let guard = state.session();
    guard
        .as_ref()
        .and_then(|s| s.paths.root.parent().map(Path::to_path_buf))
        .or_else(|| {
            state
                .settings()
                .recent_projects
                .first()
                .and_then(|p| Path::new(p).parent().map(Path::to_path_buf))
        })
}

#[tauri::command]
pub fn project_state(state: State<'_, AppState>) -> ProjectState {
    let snapshot = state.session().as_ref().map(Session::snapshot);
    ProjectState {
        snapshot,
        recent: recent(&state),
    }
}

/// Beim Start: das zuletzt geöffnete Projekt wieder öffnen (Java: `tryImportLastEditedFile`).
/// Fehler werden wie in Java still übergangen, die Startseite erscheint.
#[tauri::command]
pub async fn project_restore_last(
    app: AppHandle,
    state: State<'_, AppState>,
) -> AppResult<Option<Snapshot>> {
    if state.session().is_some() {
        return Ok(state.session().as_ref().map(Session::snapshot));
    }
    let last = state.settings().recent_projects.first().cloned();
    let Some(last) = last else { return Ok(None) };
    match ProjectPaths::locate(Path::new(&last)).and_then(|p| {
        let project = project_dir::open(&p)?;
        Ok((p, project))
    }) {
        Ok((paths, project)) => Ok(Some(install(&app, &state, paths, project))),
        Err(e) => {
            tracing::info!("Letztes Projekt nicht geöffnet: {e}");
            Ok(None)
        }
    }
}

/// Neues Projekt: Name kommt aus der Oberfläche, der übergeordnete Ordner aus dem Dialog.
#[tauri::command]
pub async fn project_new(
    app: AppHandle,
    state: State<'_, AppState>,
    name: String,
) -> AppResult<Option<Snapshot>> {
    if !ensure_saved(&app, &state)? {
        return Ok(None);
    }
    let start = parent_hint(&state);
    let Some(parent) = dialogs::pick_folder(
        &app,
        &format!("Ordner wählen, in dem „{}“ angelegt wird", name.trim()),
        start.as_deref(),
    ) else {
        return Ok(None);
    };
    let project = Project::default();
    let paths = project_dir::create(&parent, &name, &project, GENERATOR)?;
    Ok(Some(install(&app, &state, paths, project)))
}

#[tauri::command]
pub async fn project_open(
    app: AppHandle,
    state: State<'_, AppState>,
) -> AppResult<Option<Snapshot>> {
    if !ensure_saved(&app, &state)? {
        return Ok(None);
    }
    let start = parent_hint(&state);
    let Some(file) =
        dialogs::pick_file(&app, "Projekt öffnen", &[PROJECT_FILTER], start.as_deref())
    else {
        return Ok(None);
    };
    let paths = ProjectPaths::locate(&file)?;
    open_paths(&app, &state, paths).map(Some)
}

/// Öffnet ein Projekt aus der Liste „Zuletzt geöffnet“. Andere Pfade werden abgelehnt.
#[tauri::command]
pub async fn project_open_recent(
    app: AppHandle,
    state: State<'_, AppState>,
    path: String,
) -> AppResult<Option<Snapshot>> {
    if !state.settings().recent_projects.contains(&path) {
        return Err(AppError::Invalid(
            "Dieses Projekt steht nicht in der Liste.".into(),
        ));
    }
    if !ensure_saved(&app, &state)? {
        return Ok(None);
    }
    let paths = ProjectPaths::locate(Path::new(&path))?;
    open_paths(&app, &state, paths).map(Some)
}

/// Entfernt einen Eintrag aus „Zuletzt geöffnet“.
#[tauri::command]
pub fn project_forget_recent(state: State<'_, AppState>, path: String) -> Vec<RecentProject> {
    state.update_settings(|s| s.recent_projects.retain(|p| p != &path));
    recent(&state)
}

/// Importiert eine `.xml`/`.json` der Java-Version in einen neuen Projektordner.
#[tauri::command]
pub async fn project_import(
    app: AppHandle,
    state: State<'_, AppState>,
) -> AppResult<Option<ImportReport>> {
    if !ensure_saved(&app, &state)? {
        return Ok(None);
    }
    let Some(file) =
        dialogs::pick_file(&app, "Datei aus TeXlinr 1.x wählen", &[LEGACY_FILTER], None)
    else {
        return Ok(None);
    };
    // Vorher lesen, damit ein Fehler in der Datei vor allen weiteren Fragen gemeldet wird.
    project_dir::read_legacy(&file)?;

    let image_dir = match project_dir::suggest_legacy_image_dir(&file) {
        Some(dir) => Some(dir),
        None => {
            if dialogs::confirm(
                &app,
                "Bilder übernehmen",
                "Neben der Datei liegt kein Ordner „img“. Die Java-Version hat die Bilder in \
                 einem Ordner „img“ neben dem Programm abgelegt.\n\nMöchtest du einen \
                 Bilderordner wählen? Übernommen werden nur Bilder, die im Text oder als \
                 Logo verwendet werden.",
                "Ordner wählen …",
            ) {
                dialogs::pick_folder(&app, "Alten Bilderordner wählen", file.parent())
            } else {
                None
            }
        }
    };

    let name = file
        .file_stem()
        .map(|s| s.to_string_lossy().into_owned())
        .unwrap_or_else(|| "Projekt".into());
    let Some(parent) = dialogs::pick_folder(
        &app,
        &format!("Ordner wählen, in dem das Projekt „{name}“ angelegt wird"),
        file.parent(),
    ) else {
        return Ok(None);
    };
    let result =
        project_dir::import_legacy(&file, image_dir.as_deref(), &parent, &name, GENERATOR)?;
    let snapshot = install(&app, &state, result.paths, result.project);
    Ok(Some(ImportReport {
        snapshot,
        warnings: result.warnings,
        copied_images: result.copied_images,
    }))
}

/// Legt aus einer `.tex`-Datei ein neues Projekt an (Gegenstück zum LaTeX-Export).
#[tauri::command]
pub async fn project_import_tex(
    app: AppHandle,
    state: State<'_, AppState>,
) -> AppResult<Option<ImportReport>> {
    if !ensure_saved(&app, &state)? {
        return Ok(None);
    }
    let Some(file) = dialogs::pick_file(&app, "LaTeX-Datei wählen", &[TEX_FILTER], None) else {
        return Ok(None);
    };
    let name = file
        .file_stem()
        .map(|s| s.to_string_lossy().into_owned())
        .unwrap_or_else(|| "Projekt".into());
    let Some(parent) = dialogs::pick_folder(
        &app,
        &format!("Ordner wählen, in dem das Projekt „{name}“ angelegt wird"),
        file.parent(),
    ) else {
        return Ok(None);
    };
    let result = project_dir::import_tex(&file, &parent, &name, GENERATOR)?;
    let snapshot = install(&app, &state, result.paths, result.project);
    Ok(Some(ImportReport {
        snapshot,
        warnings: result.warnings,
        copied_images: result.copied_images,
    }))
}

#[tauri::command]
pub async fn project_save(app: AppHandle, state: State<'_, AppState>) -> AppResult<Snapshot> {
    save_current(&state)?;
    let guard = state.session();
    let session = guard.as_ref().ok_or(AppError::NoProject)?;
    update_window_title(&app, Some(session));
    Ok(session.snapshot())
}

/// „Speichern unter“: Kopie des Projektordners unter neuem Namen, die Kopie ist danach offen.
#[tauri::command]
pub async fn project_save_as(
    app: AppHandle,
    state: State<'_, AppState>,
    name: String,
) -> AppResult<Option<Snapshot>> {
    let start = parent_hint(&state);
    let Some(parent) = dialogs::pick_folder(
        &app,
        &format!("Ordner wählen, in dem „{}“ angelegt wird", name.trim()),
        start.as_deref(),
    ) else {
        return Ok(None);
    };
    let (paths, project) = state.with_session(|s| {
        let paths = project_dir::save_as(&s.paths, &s.project, &parent, &name, GENERATOR)?;
        Ok((paths, s.project.clone()))
    })?;
    Ok(Some(install(&app, &state, paths, project)))
}

/// Schließt das Projekt (zurück zur Startseite). `false`, wenn abgebrochen wurde.
#[tauri::command]
pub async fn project_close(app: AppHandle, state: State<'_, AppState>) -> AppResult<bool> {
    if !ensure_saved(&app, &state)? {
        return Ok(false);
    }
    *state.session() = None;
    update_window_title(&app, None);
    Ok(true)
}

/// Export im Format der Java-Version (`xml` oder `json`). Liefert den Pfad.
#[tauri::command]
pub async fn project_export_legacy(
    app: AppHandle,
    state: State<'_, AppState>,
    format: String,
) -> AppResult<Option<String>> {
    let (text, base, dir) = state.with_session(|s| {
        let text = match format.as_str() {
            "xml" => legacy_xml::write(&s.project),
            "json" => legacy_json::write(&s.project),
            _ => return Err(AppError::Invalid("Unbekanntes Format.".into())),
        };
        Ok((
            text,
            suggested_file_base(s.project.title()),
            s.paths.root.parent().map(Path::to_path_buf),
        ))
    })?;
    let filter: (&str, &[&str]) = if format == "xml" {
        ("XML-Dateien (*.xml)", &["xml"])
    } else {
        ("JSON-Dateien (*.json)", &["json"])
    };
    let Some(target) = dialogs::save_file(
        &app,
        "Für TeXlinr 1.x exportieren",
        filter,
        &format!("{base}.{format}"),
        dir.as_deref(),
    ) else {
        return Ok(None);
    };
    texlinr_core::filesystem::write_atomic(&target, text.as_bytes())?;
    Ok(Some(target.display().to_string()))
}

/// Beenden mit Rückfrage bei ungespeicherten Änderungen (Fenster schließen, Menü, Cmd+Q).
#[tauri::command]
pub async fn app_quit(app: AppHandle, state: State<'_, AppState>) -> AppResult<bool> {
    if !ensure_saved(&app, &state)? {
        return Ok(false);
    }
    if let Some(flag) = state.build.lock().ok().and_then(|b| b.cancel.clone()) {
        flag.store(true, std::sync::atomic::Ordering::SeqCst);
    }
    tracing::info!("TeXlinr wird beendet");
    app.exit(0);
    Ok(true)
}
