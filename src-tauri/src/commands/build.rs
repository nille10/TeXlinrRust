//! PDF bauen, LaTeX/PDF exportieren, TeX-Installation (Java: `BuildAction`,
//! `LatexCompiler`, `LATEXParser.exportAsLatex`, `FileController.exportAsPdf`; ADR-002).

use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;

use serde::Serialize;
use tauri::ipc::Response;
use tauri::{AppHandle, Emitter, State};
use texlinr_core::export;
use texlinr_core::latex::SourcePosition;
use texlinr_core::model::NodeId;
use texlinr_core::pdf::{self, PdfLocation, SyncTex, TexInstallation};

use crate::commands::project::refresh_title;
use crate::dialogs;
use crate::error::{AppError, AppResult};
use crate::session::{suggested_file_base, Synced};
use crate::state::AppState;

const MAIN_TEX: &str = "main.tex";
/// So viele Zeilen des Logs zeigt der Fehlerdialog (Java: `tail(log, 400)`).
const LOG_TAIL_LINES: usize = 400;
pub const EVENT_FINISHED: &str = "build://finished";
pub const EVENT_STARTED: &str = "build://started";

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct BuildReport {
    pub success: bool,
    pub errors: Vec<String>,
    pub log: String,
    pub no_tex: bool,
    pub cancelled: bool,
}

fn tail(text: &str, max_lines: usize) -> String {
    let lines: Vec<&str> = text.lines().collect();
    if lines.len() <= max_lines {
        return text.to_string();
    }
    lines[lines.len() - max_lines..].join("\n")
}

/// Gefundene TeX-Installation (einmal suchen, dann merken).
fn installation(state: &AppState) -> TexInstallation {
    if let Some(t) = state.tex.lock().unwrap_or_else(|e| e.into_inner()).clone() {
        return t;
    }
    let user_dir = state.settings().tex_directory.clone().map(PathBuf::from);
    let found = pdf::detect(user_dir.as_deref());
    tracing::info!(
        found = found.found(),
        distribution = %found.distribution,
        source = %found.source,
        "TeX-Suche"
    );
    *state.tex.lock().unwrap_or_else(|e| e.into_inner()) = Some(found.clone());
    found
}

/// Exportiert in den Build-Ordner und kompiliert. Liefert den Bericht und das PDF.
fn run_build(app: &AppHandle, state: &AppState) -> AppResult<(BuildReport, Option<PathBuf>)> {
    let cancel = {
        let mut b = state.build.lock().unwrap_or_else(|e| e.into_inner());
        if b.running {
            return Err(AppError::Invalid("Es läuft bereits ein Build.".into()));
        }
        b.running = true;
        let flag = Arc::new(AtomicBool::new(false));
        b.cancel = Some(flag.clone());
        flag
    };
    let _ = app.emit(EVENT_STARTED, ());
    let result = (|| -> AppResult<(BuildReport, Option<PathBuf>)> {
        let (tex_file, map) = state.with_session(|s| {
            s.refresh_images()?;
            let file = s.paths.build_dir().join(MAIN_TEX);
            let map = export::write_document(&s.project, &s.images, &s.paths.image_dir(), &file)
                .map_err(|e| AppError::Invalid(format!("Export fehlgeschlagen: {e}")))?;
            Ok((file, map))
        })?;
        refresh_title(app, state);
        let tex = installation(state);
        let result = pdf::compile(&tex_file, &tex, Some(cancel.clone()));
        let cancelled = cancel.load(Ordering::SeqCst);
        if let Some(pdf) = result.pdf.as_ref().filter(|_| result.success) {
            // Ohne SyncTeX-Datei funktioniert nur das Springen nicht; der Build gilt trotzdem.
            let synctex = match SyncTex::load_for(pdf) {
                Ok(s) => Some(Synced { map, synctex: s }),
                Err(e) => {
                    tracing::warn!(error = %e, "SyncTeX-Datei nicht lesbar");
                    None
                }
            };
            let _ = state.with_session(|s| {
                s.synctex = synctex;
                Ok(())
            });
        }
        Ok((
            BuildReport {
                success: result.success,
                errors: if cancelled && !result.success {
                    vec!["Der Build wurde abgebrochen.".into()]
                } else {
                    result.errors
                },
                log: tail(&result.log, LOG_TAIL_LINES),
                no_tex: result.no_tex,
                cancelled,
            },
            result.pdf,
        ))
    })();
    {
        let mut b = state.build.lock().unwrap_or_else(|e| e.into_inner());
        b.running = false;
        b.cancel = None;
    }
    match &result {
        Ok((report, _)) => {
            let _ = app.emit(EVENT_FINISHED, report);
        }
        Err(e) => {
            let _ = app.emit(
                EVENT_FINISHED,
                BuildReport {
                    success: false,
                    errors: vec![e.to_string()],
                    log: String::new(),
                    no_tex: false,
                    cancelled: false,
                },
            );
        }
    }
    result
}

/// F5 / „Build“: baut das PDF für die Vorschau.
#[tauri::command]
pub async fn build_start(app: AppHandle) -> AppResult<BuildReport> {
    let handle = app.clone();
    tauri::async_runtime::spawn_blocking(move || {
        let state = tauri::Manager::state::<AppState>(&handle);
        run_build(&handle, &state).map(|(r, _)| r)
    })
    .await
    .map_err(|e| AppError::Internal(e.to_string()))?
}

#[tauri::command]
pub fn build_cancel(state: State<'_, AppState>) {
    if let Some(flag) = state
        .build
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .cancel
        .clone()
    {
        flag.store(true, Ordering::SeqCst);
    }
}

/// Das zuletzt erfolgreich gebaute PDF für die Vorschau (pdf.js), sonst leer.
#[tauri::command]
pub async fn preview_pdf(state: State<'_, AppState>) -> AppResult<Response> {
    let file = state.with_session(|s| Ok(s.paths.build_dir().join("main.pdf")))?;
    match std::fs::read(&file) {
        Ok(bytes) => Ok(Response::new(bytes)),
        Err(_) => Ok(Response::new(Vec::new())),
    }
}

/// Klick in die Vorschau: welcher Eintrag (und welche Zeile seiner Notiz) steht an Punkt
/// (`x`, `y`) der Seite `page` (ab 1)? Koordinaten in PDF-Punkten ab der linken oberen Ecke.
#[tauri::command]
pub fn synctex_edit(
    state: State<'_, AppState>,
    page: u32,
    x: f64,
    y: f64,
) -> AppResult<Option<SourcePosition>> {
    state.with_session(|s| {
        Ok(s.synctex.as_ref().and_then(|d| {
            let line = d.synctex.edit(MAIN_TEX, page, x, y)?;
            d.map.locate(line)
        }))
    })
}

/// „Im PDF zeigen“: wo steht Zeile `line` der Notiz des Eintrags `node` (ohne Zeile: seine
/// Überschrift) im zuletzt gebauten PDF?
#[tauri::command]
pub fn synctex_view(
    state: State<'_, AppState>,
    node: NodeId,
    line: Option<u32>,
) -> AppResult<Option<PdfLocation>> {
    state.with_session(|s| {
        Ok(s.synctex.as_ref().and_then(|d| {
            let tex_line = d.map.tex_line(node, line)?;
            d.synctex.view(MAIN_TEX, tex_line)
        }))
    })
}

/// „Export als LaTeX“: `.tex` wählen; vor dem Überschreiben von `references.bib` und Bildern
/// in `img/` wird gefragt (die `.tex`-Datei selbst bestätigt bereits der Speichern-Dialog).
#[tauri::command]
pub async fn export_tex(app: AppHandle, state: State<'_, AppState>) -> AppResult<Option<String>> {
    let (base, dir) = state.with_session(|s| {
        Ok((
            suggested_file_base(s.project.title()),
            s.paths.root.parent().map(Path::to_path_buf),
        ))
    })?;
    let Some(target) = dialogs::save_file(
        &app,
        "Export als LaTeX",
        ("LaTeX-Dateien (*.tex)", &["tex"]),
        &format!("{base}.tex"),
        dir.as_deref(),
    ) else {
        return Ok(None);
    };
    let conflicts = state.with_session(|s| {
        s.refresh_images()?;
        Ok(export::conflicts(&s.project, &s.images, &target))
    })?;
    refresh_title(&app, &state);
    let others: Vec<&PathBuf> = conflicts.iter().filter(|p| **p != target).collect();
    if !others.is_empty() {
        let list: Vec<String> = others
            .iter()
            .take(12)
            .map(|p| format!("• {}", p.display()))
            .collect();
        let more = if others.len() > 12 {
            format!("\n… und {} weitere", others.len() - 12)
        } else {
            String::new()
        };
        if !dialogs::confirm(
            &app,
            "Export als LaTeX",
            &format!(
                "Diese Dateien gibt es schon, sie werden ersetzt:\n\n{}{more}\n\nFortfahren?",
                list.join("\n")
            ),
            "Ersetzen",
        ) {
            return Ok(None);
        }
    }
    state.with_session(|s| {
        export::write_document(&s.project, &s.images, &s.paths.image_dir(), &target)
            .map_err(AppError::from)
    })?;
    Ok(Some(target.display().to_string()))
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PdfExport {
    pub report: BuildReport,
    pub saved: Option<String>,
}

/// „Export als PDF“: Ziel zuerst wählen, dann neu bauen und kopieren (Java: `exportAsPdf`).
#[tauri::command]
pub async fn export_pdf(
    app: AppHandle,
    state: State<'_, AppState>,
) -> AppResult<Option<PdfExport>> {
    let (base, project_parent) = state.with_session(|s| {
        Ok((
            suggested_file_base(s.project.title()),
            s.paths.root.parent().map(Path::to_path_buf),
        ))
    })?;
    let start = state
        .last_pdf_dir
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .clone()
        .or(project_parent);
    let Some(target) = dialogs::save_file(
        &app,
        "Als PDF exportieren",
        ("PDF-Dokument (*.pdf)", &["pdf"]),
        &format!("{base}.pdf"),
        start.as_deref(),
    ) else {
        return Ok(None);
    };
    *state.last_pdf_dir.lock().unwrap_or_else(|e| e.into_inner()) =
        target.parent().map(Path::to_path_buf);

    let handle = app.clone();
    let (report, pdf) = tauri::async_runtime::spawn_blocking(move || {
        let state = tauri::Manager::state::<AppState>(&handle);
        run_build(&handle, &state)
    })
    .await
    .map_err(|e| AppError::Internal(e.to_string()))??;
    let saved = match (report.success, pdf) {
        (true, Some(pdf)) => match std::fs::copy(&pdf, &target) {
            Ok(_) => Some(target.display().to_string()),
            Err(e) => {
                dialogs::error(
                    &app,
                    "Als PDF exportieren",
                    &format!(
                        "Das PDF konnte nicht gespeichert werden:\n{e}\n\nIst die Datei \
                         vielleicht in einem PDF-Programm geöffnet?"
                    ),
                );
                None
            }
        },
        _ => None,
    };
    Ok(Some(PdfExport { report, saved }))
}

// ── TeX-Installation (ADR-002) ──────────────────────────────────────────────

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct TexStatus {
    pub installation: TexInstallation,
    /// Vom Nutzer gewählter Ordner (Einstellungen), falls gesetzt.
    pub user_directory: Option<String>,
}

fn status(state: &AppState) -> TexStatus {
    TexStatus {
        installation: installation(state),
        user_directory: state.settings().tex_directory.clone(),
    }
}

#[tauri::command]
pub async fn tex_status(app: AppHandle) -> AppResult<TexStatus> {
    tauri::async_runtime::spawn_blocking(move || {
        let state = tauri::Manager::state::<AppState>(&app);
        status(&state)
    })
    .await
    .map_err(|e| AppError::Internal(e.to_string()))
}

/// Erneut suchen (z. B. nach einer Installation).
#[tauri::command]
pub async fn tex_redetect(app: AppHandle) -> AppResult<TexStatus> {
    tauri::async_runtime::spawn_blocking(move || {
        let state = tauri::Manager::state::<AppState>(&app);
        *state.tex.lock().unwrap_or_else(|e| e.into_inner()) = None;
        status(&state)
    })
    .await
    .map_err(|e| AppError::Internal(e.to_string()))
}

/// Ordner mit `pdflatex` selbst wählen. Nur übernommen, wenn dort ein lauffähiges pdflatex
/// liegt. `reset = true` entfernt die Auswahl wieder.
#[tauri::command]
pub async fn tex_choose_directory(app: AppHandle, reset: bool) -> AppResult<Option<TexStatus>> {
    let dir = if reset {
        None
    } else {
        match dialogs::pick_folder(&app, "Ordner mit pdflatex wählen", None) {
            Some(d) => Some(d),
            None => return Ok(None),
        }
    };
    tauri::async_runtime::spawn_blocking(move || {
        let state = tauri::Manager::state::<AppState>(&app);
        if let Some(dir) = &dir {
            let probe = pdf::detect(Some(dir));
            if !(probe.found() && probe.directory.as_deref() == Some(dir.as_path())) {
                return Err(AppError::Invalid(format!(
                    "In „{}“ wurde kein lauffähiges pdflatex gefunden.",
                    dir.display()
                )));
            }
        }
        state.update_settings(|s| s.tex_directory = dir.map(|d| d.display().to_string()));
        *state.tex.lock().unwrap_or_else(|e| e.into_inner()) = None;
        Ok(Some(status(&state)))
    })
    .await
    .map_err(|e| AppError::Internal(e.to_string()))?
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn log_tail_keeps_last_lines() {
        let log: String = (1..=500).map(|i| format!("Zeile {i}\n")).collect();
        let t = tail(&log, 400);
        assert!(t.starts_with("Zeile 101"));
        assert!(t.ends_with("Zeile 500"));
        assert_eq!(tail("a\nb", 400), "a\nb");
    }
}
