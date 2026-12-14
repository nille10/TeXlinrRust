//! Gemeinsamer App-Zustand, der in allen Tauri-Kommandos verfügbar ist.

use std::path::PathBuf;
use std::sync::atomic::AtomicBool;
use std::sync::{Arc, Mutex, MutexGuard};

use texlinr_core::pdf::TexInstallation;

use crate::error::{AppError, AppResult};
use crate::session::Session;
use crate::settings::AppSettings;

pub struct AppState {
    pub config_dir: PathBuf,
    pub log_dir: PathBuf,
    pub settings: Mutex<AppSettings>,
    /// Das geöffnete Projekt (höchstens eines, wie in Java).
    pub session: Mutex<Option<Session>>,
    /// Ergebnis der TeX-Suche; `None` = noch nicht gesucht.
    pub tex: Mutex<Option<TexInstallation>>,
    pub build: Mutex<BuildState>,
    /// Pfade der zuletzt ins Fenster gezogenen Dateien (aus dem Drag-and-drop-Ereignis des
    /// Fensters, nicht aus dem Frontend).
    pub dropped: Mutex<Vec<PathBuf>>,
    /// Zuletzt gewählter Ordner für „Export als PDF“ (Java: `lastPdfDirectory`).
    pub last_pdf_dir: Mutex<Option<PathBuf>>,
    /// Die zuletzt geprüfte `.bib`-Datei, die „Hinzufügen“ übernimmt (der Pfad kommt nie aus
    /// dem Frontend).
    pub pending_bib: Mutex<Option<PathBuf>>,
}

#[derive(Default)]
pub struct BuildState {
    pub running: bool,
    pub cancel: Option<Arc<AtomicBool>>,
}

impl AppState {
    pub fn new(config_dir: PathBuf, log_dir: PathBuf, settings: AppSettings) -> Self {
        AppState {
            config_dir,
            log_dir,
            settings: Mutex::new(settings),
            session: Mutex::new(None),
            tex: Mutex::new(None),
            build: Mutex::new(BuildState::default()),
            dropped: Mutex::new(Vec::new()),
            last_pdf_dir: Mutex::new(None),
            pending_bib: Mutex::new(None),
        }
    }

    pub fn session(&self) -> MutexGuard<'_, Option<Session>> {
        self.session.lock().unwrap_or_else(|e| e.into_inner())
    }

    pub fn settings(&self) -> MutexGuard<'_, AppSettings> {
        self.settings.lock().unwrap_or_else(|e| e.into_inner())
    }

    /// Führt `f` mit dem geöffneten Projekt aus.
    pub fn with_session<T>(&self, f: impl FnOnce(&mut Session) -> AppResult<T>) -> AppResult<T> {
        let mut guard = self.session();
        let session = guard.as_mut().ok_or(AppError::NoProject)?;
        f(session)
    }

    /// Speichert die Einstellungen nach einer Änderung durch Rust.
    pub fn update_settings(&self, f: impl FnOnce(&mut AppSettings)) {
        let mut s = self.settings();
        f(&mut s);
        if let Err(e) = crate::settings::save(&self.config_dir, &s) {
            tracing::warn!("Einstellungen konnten nicht gespeichert werden: {e}");
        }
    }
}
