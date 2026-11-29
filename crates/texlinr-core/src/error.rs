//! Gemeinsame Fehlertypen des Kerns.

use std::path::PathBuf;

/// Ergebnis-Typ des Kerns.
pub type CoreResult<T> = Result<T, CoreError>;

/// Fehler, die im Kern auftreten können. Jede Variante trägt einen stabilen Code
/// (siehe [`CoreError::code`]), den das Frontend für Übersetzungen und Tests nutzt.
#[derive(Debug, thiserror::Error)]
pub enum CoreError {
    #[error("Datei konnte nicht gelesen oder geschrieben werden: {path}")]
    Io {
        path: PathBuf,
        #[source]
        source: std::io::Error,
    },

    #[error("Pfad liegt außerhalb des erlaubten Ordners: {path}")]
    PathOutsideRoot { path: PathBuf },

    #[error("Ungültige Daten: {0}")]
    InvalidData(String),
}

impl CoreError {
    /// Stabiler, maschinenlesbarer Fehlercode.
    pub fn code(&self) -> &'static str {
        match self {
            CoreError::Io { .. } => "io",
            CoreError::PathOutsideRoot { .. } => "path_outside_root",
            CoreError::InvalidData(_) => "invalid_data",
        }
    }

    pub(crate) fn io(path: impl Into<PathBuf>, source: std::io::Error) -> Self {
        CoreError::Io {
            path: path.into(),
            source,
        }
    }
}
