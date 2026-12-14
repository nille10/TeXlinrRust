//! Formalitäten, Quellen und Bilder (Java: `FormalitiesPanel`, `SourcePanel`,
//! `ImageManagementPanel` samt `ImageLibrary`).

use serde::{Deserialize, Serialize};
use tauri::ipc::Response;
use tauri::{AppHandle, State};
use tauri_plugin_clipboard_manager::ClipboardExt;
use tauri_plugin_opener::OpenerExt;
use texlinr_core::images::{self, ImageEntry};
use texlinr_core::latex::bib_import::{self, ImportIssue};
use texlinr_core::latex::bibtex;
use texlinr_core::model::{ImagePlacement, LatexSettings, SourceEntry};
use texlinr_core::sources_ops::{self, SourceEdit, SourceIssues};

use crate::commands::project::refresh_title;
use crate::dialogs;
use crate::error::{AppError, AppResult};
use crate::session::Session;
use crate::state::AppState;

// ── Formalitäten ────────────────────────────────────────────────────────────

#[tauri::command]
pub fn formalities_get(state: State<'_, AppState>) -> AppResult<LatexSettings> {
    state.with_session(|s| Ok(s.project.formalities.clone()))
}

/// Übernimmt die Formalitäten (Java: `FormalitiesPanel.getSettings`, Werte normalisiert).
#[tauri::command]
pub fn formalities_set(
    app: AppHandle,
    state: State<'_, AppState>,
    settings: LatexSettings,
) -> AppResult<LatexSettings> {
    let result = state.with_session(|s| {
        let normalized = settings.normalized();
        if s.project.formalities != normalized {
            s.project.formalities = normalized;
            s.dirty = true;
        }
        Ok(s.project.formalities.clone())
    });
    refresh_title(&app, &state);
    result
}

// ── Quellen ─────────────────────────────────────────────────────────────────

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SourceRow {
    pub entry: SourceEntry,
    pub issues: SourceIssues,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SourcesState {
    pub rows: Vec<SourceRow>,
    /// Gewählte Quelle nach der Änderung.
    pub selected: Option<usize>,
    /// Inhalt der `.bib`-Datei (alle Quellen, wie die Vorschau in Java).
    pub preview: String,
    pub dirty: bool,
}

fn sources_state(s: &Session, selected: Option<usize>) -> SourcesState {
    let entries = &s.project.sources;
    SourcesState {
        rows: (0..entries.len())
            .map(|i| SourceRow {
                entry: entries[i].clone(),
                issues: sources_ops::issues(entries, i),
            })
            .collect(),
        selected: selected.filter(|i| *i < entries.len()),
        preview: bibtex::write_all(entries),
        dirty: s.dirty,
    }
}

#[tauri::command]
pub fn sources_get(state: State<'_, AppState>) -> AppResult<SourcesState> {
    state.with_session(|s| {
        Ok(sources_state(
            s,
            if s.project.sources.is_empty() {
                None
            } else {
                Some(0)
            },
        ))
    })
}

/// Was mit der Quellenliste geschehen soll. `today` ist das lokale Datum `TT.MM.JJJJ` für das
/// Abrufdatum.
#[derive(Debug, Deserialize)]
#[serde(tag = "action", rename_all = "camelCase")]
pub enum SourcesAction {
    Add { current: Option<usize> },
    Duplicate { index: usize },
    Delete { index: usize },
    Edit { index: usize, change: SourceEdit },
}

#[tauri::command]
pub fn sources_apply(
    app: AppHandle,
    state: State<'_, AppState>,
    action: SourcesAction,
    today: String,
) -> AppResult<SourcesState> {
    if today.len() > 20 {
        return Err(AppError::Invalid("Ungültiges Datum.".into()));
    }
    let result = state.with_session(|s| {
        let list = &mut s.project.sources;
        let selected = match action {
            SourcesAction::Add { current } => Some(sources_ops::add(list, current, &today)),
            SourcesAction::Duplicate { index } => sources_ops::duplicate(list, index),
            SourcesAction::Delete { index } => sources_ops::delete(list, index),
            SourcesAction::Edit { index, change } => {
                sources_ops::edit(list, index, change, &today);
                Some(index)
            }
        };
        s.dirty = true;
        Ok(sources_state(s, selected))
    });
    refresh_title(&app, &state);
    result
}

/// „Kopieren“ der `.bib`-Vorschau.
#[tauri::command]
pub fn sources_copy_bib(app: AppHandle, state: State<'_, AppState>) -> AppResult<()> {
    let text = state.with_session(|s| Ok(bibtex::write_all(&s.project.sources)))?;
    app.clipboard()
        .write_text(text)
        .map_err(|e| AppError::Internal(e.to_string()))
}

/// „Als .bib speichern …“ (Java-Vorschlag „literatur.bib“).
#[tauri::command]
pub async fn sources_save_bib(
    app: AppHandle,
    state: State<'_, AppState>,
) -> AppResult<Option<String>> {
    let (text, dir) = state
        .with_session(|s| Ok((bibtex::write_all(&s.project.sources), s.paths.root.clone())))?;
    let Some(target) = dialogs::save_file(
        &app,
        ".bib-Datei speichern",
        ("BibTeX (*.bib)", &["bib"]),
        "literatur.bib",
        Some(&dir),
    ) else {
        return Ok(None);
    };
    texlinr_core::filesystem::write_atomic(&target, text.as_bytes())?;
    Ok(Some(target.display().to_string()))
}

/// Eine Quelle, die der `.bib`-Import hinzufügen würde.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct BibPreviewEntry {
    pub key: String,
    pub title: String,
    pub type_label: String,
}

/// Prüfbericht vor dem Import einer `.bib`-Datei.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct BibImportPreview {
    pub file_name: String,
    pub added: Vec<BibPreviewEntry>,
    pub skipped: Vec<ImportIssue>,
    pub invalid: Vec<ImportIssue>,
    pub notes: Vec<ImportIssue>,
    pub file_notes: Vec<String>,
}

fn read_bib(file: &std::path::Path, existing: &[SourceEntry]) -> AppResult<bib_import::BibImport> {
    let bytes = std::fs::read(file).map_err(|e| texlinr_core::CoreError::io(file, e))?;
    let (text, note) = bib_import::decode(&bytes).map_err(|e| AppError::Invalid(e.0))?;
    let mut report = bib_import::import(&text, existing).map_err(|e| AppError::Invalid(e.0))?;
    report.file_notes.extend(note);
    Ok(report)
}

/// „Aus .bib importieren …“, Schritt 1: Datei wählen und prüfen, ohne etwas zu ändern.
#[tauri::command]
pub async fn sources_import_bib_check(
    app: AppHandle,
    state: State<'_, AppState>,
) -> AppResult<Option<BibImportPreview>> {
    let dir = state.with_session(|s| Ok(s.paths.root.clone()))?;
    let Some(file) = dialogs::pick_file(
        &app,
        ".bib-Datei importieren",
        &[("BibTeX (*.bib)", &["bib"])],
        Some(&dir),
    ) else {
        return Ok(None);
    };
    let report = state.with_session(|s| read_bib(&file, &s.project.sources))?;
    *state.pending_bib.lock().unwrap_or_else(|e| e.into_inner()) = Some(file.clone());
    Ok(Some(BibImportPreview {
        file_name: file
            .file_name()
            .unwrap_or_default()
            .to_string_lossy()
            .into_owned(),
        added: report
            .added
            .iter()
            .map(|e| BibPreviewEntry {
                key: e.key.clone(),
                title: e.get(texlinr_core::model::SourceField::Title).to_string(),
                type_label: e.source_type.label().to_string(),
            })
            .collect(),
        skipped: report.skipped,
        invalid: report.invalid,
        notes: report.notes,
        file_notes: report.file_notes,
    }))
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct BibImported {
    pub state: SourcesState,
    pub added: usize,
}

/// Schritt 2: die geprüfte Datei übernehmen. Sie wird neu gelesen und gegen die aktuelle Liste
/// geprüft; vorhandene Quellen werden nie geändert, nur neue angehängt.
#[tauri::command]
pub fn sources_import_bib_apply(
    app: AppHandle,
    state: State<'_, AppState>,
) -> AppResult<BibImported> {
    let file = state
        .pending_bib
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .take()
        .ok_or_else(|| AppError::Invalid("Keine geprüfte .bib-Datei.".into()))?;
    let result = state.with_session(|s| {
        let report = read_bib(&file, &s.project.sources)?;
        let before = s.project.sources.len();
        let first = bib_import::append(&mut s.project.sources, report);
        let added = s.project.sources.len() - before;
        if added > 0 {
            s.dirty = true;
        }
        Ok(BibImported {
            state: sources_state(s, first),
            added,
        })
    });
    refresh_title(&app, &state);
    result
}

// ── Bilder ──────────────────────────────────────────────────────────────────

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ImageRow {
    #[serde(flatten)]
    pub entry: ImageEntry,
    /// „PNG · 640 × 480 px · 12 KB“
    pub info: String,
    pub latex: String,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ImagesState {
    pub dir: String,
    pub images: Vec<ImageRow>,
    pub dirty: bool,
}

fn images_state(s: &Session) -> ImagesState {
    let dir = s.paths.image_dir();
    ImagesState {
        dir: dir.display().to_string(),
        images: s
            .images
            .iter()
            .map(|e| ImageRow {
                info: images::describe(&dir, e),
                latex: e.meta.to_latex(),
                entry: e.clone(),
            })
            .collect(),
        dirty: s.dirty,
    }
}

/// Liest den Ordner `img/` neu ein (beim Anzeigen und wenn das Fenster aktiv wird, wie Java).
#[tauri::command]
pub fn images_refresh(app: AppHandle, state: State<'_, AppState>) -> AppResult<ImagesState> {
    let result = state.with_session(|s| {
        s.refresh_images()?;
        Ok(images_state(s))
    });
    refresh_title(&app, &state);
    result
}

fn import_all(
    app: &AppHandle,
    state: &AppState,
    files: Vec<std::path::PathBuf>,
) -> AppResult<ImportedImages> {
    let dir = state.with_session(|s| Ok(s.paths.image_dir()))?;
    // Ordner aufklappen: enthaltene, importierbare Dateien (wie Java `expand`).
    let mut sources = Vec::new();
    for f in files {
        if f.is_dir() {
            let mut children: Vec<_> = std::fs::read_dir(&f)
                .map(|d| {
                    d.flatten()
                        .map(|e| e.path())
                        .filter(|p| p.is_file())
                        .collect()
                })
                .unwrap_or_default();
            children.sort();
            sources.extend(children.into_iter().filter(|p| {
                p.file_name()
                    .and_then(|n| n.to_str())
                    .is_some_and(images::can_import)
            }));
        } else {
            sources.push(f);
        }
    }
    let mut imported = Vec::new();
    let mut problems = Vec::new();
    for source in &sources {
        match images::import_file(&dir, source) {
            Ok(name) => imported.push(name),
            Err(e) => problems.push(format!(
                "{}: {e}",
                source.file_name().unwrap_or_default().to_string_lossy()
            )),
        }
    }
    let result = state.with_session(|s| {
        s.refresh_images()?;
        Ok(ImportedImages {
            state: images_state(s),
            last: imported.last().cloned(),
            problems,
        })
    });
    refresh_title(app, state);
    result
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ImportedImages {
    pub state: ImagesState,
    /// Zuletzt übernommene Datei (wird danach ausgewählt).
    pub last: Option<String>,
    pub problems: Vec<String>,
}

/// „Bilder hinzufügen …“
#[tauri::command]
pub async fn images_import_dialog(
    app: AppHandle,
    state: State<'_, AppState>,
) -> AppResult<Option<ImportedImages>> {
    let files = dialogs::pick_files(
        &app,
        "Bilder hinzufügen",
        &[(
            "Bilder (png, jpg, pdf, gif, bmp)",
            &["png", "jpg", "jpeg", "pdf", "gif", "bmp"],
        )],
    );
    if files.is_empty() {
        return Ok(None);
    }
    import_all(&app, &state, files).map(Some)
}

/// Übernimmt die zuletzt ins Fenster gezogenen Dateien. Die Pfade stammen aus dem
/// Drag-and-drop-Ereignis des Fensters, nicht aus der Oberfläche.
#[tauri::command]
pub async fn images_import_dropped(
    app: AppHandle,
    state: State<'_, AppState>,
) -> AppResult<Option<ImportedImages>> {
    let files = std::mem::take(&mut *state.dropped.lock().unwrap_or_else(|e| e.into_inner()));
    if files.is_empty() {
        return Ok(None);
    }
    import_all(&app, &state, files).map(Some)
}

/// Angaben eines Bildes aus der Oberfläche.
#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ImageUpdate {
    pub file_name: String,
    pub placement: ImagePlacement,
    pub width_percent: i32,
    pub caption: String,
    pub label: String,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ImageUpdated {
    pub state: ImagesState,
    /// Fehler beim Label; das Label wurde dann nicht übernommen (Java: `applyLabel`).
    pub label_error: Option<String>,
}

#[tauri::command]
pub fn image_update(
    app: AppHandle,
    state: State<'_, AppState>,
    update: ImageUpdate,
) -> AppResult<ImageUpdated> {
    if update.caption.len() > 100_000 || update.label.len() > 1000 {
        return Err(AppError::Invalid("Der Text ist zu lang.".into()));
    }
    let result = state.with_session(|s| {
        let label = texlinr_core::java::trim(&update.label).to_string();
        // Wie Java: nur Bilder im Ordner, Groß-/Kleinschreibung zählt.
        let taken = !label.is_empty()
            && s.images
                .iter()
                .any(|e| e.meta.file_name != update.file_name && e.meta.label == label);
        let label_error = if !images::is_valid_label(&label) {
            Some("Nur Buchstaben, Ziffern und : _ - . erlaubt".to_string())
        } else if taken {
            Some("Dieses Label wird schon von einem anderen Bild verwendet".to_string())
        } else {
            None
        };
        let meta = s
            .project
            .images
            .iter_mut()
            .find(|m| m.file_name == update.file_name)
            .ok_or_else(|| AppError::Invalid("Bild nicht gefunden.".into()))?;
        let before = meta.clone();
        meta.placement = update.placement;
        meta.set_width_percent(update.width_percent);
        meta.caption = update.caption;
        if label_error.is_none() {
            meta.set_label(&label);
        }
        let after = meta.clone();
        if before != after {
            s.dirty = true;
            if let Some(e) = s
                .images
                .iter_mut()
                .find(|e| e.meta.file_name == after.file_name)
            {
                e.meta = after;
            }
        }
        Ok(ImageUpdated {
            state: images_state(s),
            label_error,
        })
    });
    refresh_title(&app, &state);
    result
}

/// Label-Vorschlag aus dem Dateinamen („Neu“).
#[tauri::command]
pub fn image_suggest_label(state: State<'_, AppState>, file_name: String) -> AppResult<String> {
    state.with_session(|s| {
        let taken = |l: &str| {
            s.images
                .iter()
                .any(|e| e.meta.file_name != file_name && e.meta.label == l)
        };
        Ok(images::suggest_label(&file_name, taken))
    })
}

#[tauri::command]
pub fn image_rename(
    app: AppHandle,
    state: State<'_, AppState>,
    file_name: String,
    new_base: String,
) -> AppResult<(ImagesState, String)> {
    let result = state.with_session(|s| {
        let dir = s.paths.image_dir();
        let new_name = images::rename(&mut s.project, &dir, &file_name, &new_base)?;
        s.dirty = true;
        s.refresh_images()?;
        Ok((images_state(s), new_name))
    });
    refresh_title(&app, &state);
    result
}

/// Entfernen mit Rückfrage; die Datei kommt in den Papierkorb.
#[tauri::command]
pub async fn image_delete(
    app: AppHandle,
    state: State<'_, AppState>,
    file_name: String,
) -> AppResult<Option<ImagesState>> {
    let ok = dialogs::confirm(
        &app,
        "Bild entfernen",
        &format!(
            "„{file_name}“ aus dem Bilderordner entfernen?\nDie Datei kommt in den Papierkorb \
             (sofern vom System unterstützt).\nVerweise im Text laufen danach ins Leere."
        ),
        "Entfernen",
    );
    if !ok {
        return Ok(None);
    }
    let result = state.with_session(|s| {
        let dir = s.paths.image_dir();
        images::delete(&mut s.project, &dir, &file_name)?;
        s.dirty = true;
        s.refresh_images()?;
        Ok(Some(images_state(s)))
    });
    refresh_title(&app, &state);
    result
}

/// Vorschaubild (PNG, höchstens `max` Pixel). PDFs werden unverändert geliefert, die
/// Oberfläche zeichnet die erste Seite mit pdf.js.
#[tauri::command]
pub async fn image_thumbnail(
    state: State<'_, AppState>,
    file_name: String,
    max: u32,
) -> AppResult<Response> {
    if !images::is_plain_file_name(&file_name) {
        return Err(AppError::Invalid("Ungültiger Dateiname.".into()));
    }
    let dir = state.with_session(|s| {
        if !s.images.iter().any(|e| e.meta.file_name == file_name) {
            return Err(AppError::Invalid("Bild nicht gefunden.".into()));
        }
        Ok(s.paths.image_dir())
    })?;
    let max = max.clamp(16, 1600);
    let bytes = if file_name.to_lowercase().ends_with(".pdf") {
        std::fs::read(dir.join(&file_name)).map_err(|e| texlinr_core::CoreError::io(&dir, e))?
    } else {
        images::thumbnail_png(&dir, &file_name, max)?
    };
    Ok(Response::new(bytes))
}

#[tauri::command]
pub fn image_copy_latex(
    app: AppHandle,
    state: State<'_, AppState>,
    file_name: String,
) -> AppResult<()> {
    let text = state.with_session(|s| {
        s.project
            .image(&file_name)
            .map(|m| m.to_latex())
            .ok_or_else(|| AppError::Invalid("Bild nicht gefunden.".into()))
    })?;
    app.clipboard()
        .write_text(text)
        .map_err(|e| AppError::Internal(e.to_string()))
}

/// „Ordner öffnen“ im Dateimanager (nur der Bilderordner des Projekts).
#[tauri::command]
pub fn images_open_folder(app: AppHandle, state: State<'_, AppState>) -> AppResult<()> {
    let dir = state.with_session(|s| {
        let dir = s.paths.image_dir();
        std::fs::create_dir_all(&dir).map_err(|e| texlinr_core::CoreError::io(&dir, e))?;
        Ok(dir)
    })?;
    app.opener()
        .open_path(dir.display().to_string(), None::<&str>)
        .map_err(|e| AppError::Internal(format!("Der Ordner konnte nicht geöffnet werden: {e}")))
}

/// Text in die Zwischenablage (z. B. „Im Text zitieren mit …“).
#[tauri::command]
pub fn copy_text(app: AppHandle, text: String) -> AppResult<()> {
    if text.len() > 1_000_000 {
        return Err(AppError::Invalid("Der Text ist zu lang.".into()));
    }
    app.clipboard()
        .write_text(text)
        .map_err(|e| AppError::Internal(e.to_string()))
}
