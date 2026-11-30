//! Fehlertyp der App-Schicht. Wird als `{ code, message }` an das Frontend serialisiert.

use serde::Serialize;

#[derive(Debug, thiserror::Error)]
pub enum AppError {
    #[error(transparent)]
    Core(#[from] texlinr_core::CoreError),

    #[error("Einstellung ungültig: {0}")]
    InvalidSetting(String),

    #[error("Es ist kein Projekt geöffnet.")]
    NoProject,

    #[error("{0}")]
    Invalid(String),

    #[error("Interner Fehler: {0}")]
    Internal(String),
}

impl AppError {
    pub fn code(&self) -> &'static str {
        match self {
            AppError::Core(e) => e.code(),
            AppError::InvalidSetting(_) => "invalid_setting",
            AppError::NoProject => "no_project",
            AppError::Invalid(_) => "invalid",
            AppError::Internal(_) => "internal",
        }
    }
}

impl From<tauri::Error> for AppError {
    fn from(e: tauri::Error) -> Self {
        AppError::Internal(e.to_string())
    }
}

#[derive(Serialize)]
struct ErrorPayload<'a> {
    code: &'a str,
    message: String,
}

impl Serialize for AppError {
    fn serialize<S: serde::Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        ErrorPayload {
            code: self.code(),
            message: self.to_string(),
        }
        .serialize(serializer)
    }
}

pub type AppResult<T> = Result<T, AppError>;
