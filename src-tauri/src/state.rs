//! Gemeinsamer App-Zustand, der in allen Tauri-Kommandos verfügbar ist.
//!
//! In Phase D kommt hier die `Session` mit dem geöffneten Projekt hinzu
//! (siehe `docs/architecture/ARCHITECTURE.md`, Abschnitt 5).

use std::path::PathBuf;
use std::sync::Mutex;

use crate::settings::AppSettings;

pub struct AppState {
    pub config_dir: PathBuf,
    pub log_dir: PathBuf,
    pub settings: Mutex<AppSettings>,
}
