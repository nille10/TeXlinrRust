//! App-Einstellungen (Ersatz für `AppPreferences` und die Akzentfarben aus `AppTheme`).
//!
//! Gespeichert als `settings.json` im Konfigurationsordner der App. Fehlende Felder werden mit
//! den Standardwerten der Java-Version gefüllt; eine beschädigte Datei führt zu den
//! Standardwerten statt zu einem Absturz.

use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use crate::error::{AppError, AppResult};

pub const FILE_NAME: &str = "settings.json";
pub const MAX_RECENT: usize = 5;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct AppSettings {
    pub dark_mode: bool,
    pub fullscreen: bool,
    pub select_after_delete: bool,
    pub show_icon: bool,
    pub accent: String,
    pub accent_dark: String,
    pub accent_light: String,
    pub recent_projects: Vec<String>,
    pub tex_directory: Option<String>,
}

impl Default for AppSettings {
    fn default() -> Self {
        Self {
            dark_mode: false,
            fullscreen: false,
            select_after_delete: true,
            show_icon: true,
            accent: "#204AEA".into(),
            accent_dark: "#1634B8".into(),
            accent_light: "#DCE4FD".into(),
            recent_projects: Vec::new(),
            tex_directory: None,
        }
    }
}

impl AppSettings {
    /// Prüft die Werte, die aus dem Frontend kommen.
    pub fn validate(&self) -> AppResult<()> {
        for (name, value) in [
            ("accent", &self.accent),
            ("accentDark", &self.accent_dark),
            ("accentLight", &self.accent_light),
        ] {
            if !is_hex_color(value) {
                return Err(AppError::InvalidSetting(format!(
                    "{name} muss #RRGGBB sein"
                )));
            }
        }
        if self.recent_projects.len() > MAX_RECENT {
            return Err(AppError::InvalidSetting(
                "zu viele zuletzt geöffnete Projekte".into(),
            ));
        }
        Ok(())
    }
}

impl AppSettings {
    /// Setzt `path` an die Spitze der zuletzt geöffneten Projekte (höchstens [`MAX_RECENT`]).
    pub fn remember_project(&mut self, path: &str) {
        self.recent_projects.retain(|p| p != path);
        self.recent_projects.insert(0, path.to_string());
        self.recent_projects.truncate(MAX_RECENT);
    }

    /// Übernimmt die Werte, die das Frontend ändern darf. Zuletzt geöffnete Projekte und der
    /// TeX-Ordner werden nur von Rust gesetzt (Dialog bzw. Öffnen), weil aus dem TeX-Ordner
    /// Programme gestartet werden.
    pub fn merge_from_frontend(&self, incoming: AppSettings) -> AppSettings {
        AppSettings {
            recent_projects: self.recent_projects.clone(),
            tex_directory: self.tex_directory.clone(),
            ..incoming
        }
    }
}

fn is_hex_color(s: &str) -> bool {
    s.len() == 7 && s.starts_with('#') && s[1..].chars().all(|c| c.is_ascii_hexdigit())
}

/// Lädt die Einstellungen; bei fehlender oder beschädigter Datei die Standardwerte.
pub fn load(dir: &Path) -> AppSettings {
    let path = dir.join(FILE_NAME);
    match std::fs::read(&path) {
        Ok(bytes) => match serde_json::from_slice::<AppSettings>(&bytes) {
            Ok(s) if s.validate().is_ok() => s,
            Ok(_) | Err(_) => {
                tracing::warn!(path = %path.display(), "Einstellungen ungültig, verwende Standardwerte");
                AppSettings::default()
            }
        },
        Err(_) => AppSettings::default(),
    }
}

/// Speichert die Einstellungen atomar.
pub fn save(dir: &Path, settings: &AppSettings) -> AppResult<PathBuf> {
    settings.validate()?;
    let path = dir.join(FILE_NAME);
    let json =
        serde_json::to_vec_pretty(settings).map_err(|e| AppError::Internal(e.to_string()))?;
    texlinr_core::filesystem::write_atomic(&path, &json)?;
    Ok(path)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn defaults_match_java_version() {
        let s = AppSettings::default();
        assert!(!s.dark_mode && !s.fullscreen && s.select_after_delete && s.show_icon);
        assert_eq!(
            (
                s.accent.as_str(),
                s.accent_dark.as_str(),
                s.accent_light.as_str()
            ),
            ("#204AEA", "#1634B8", "#DCE4FD")
        );
    }

    #[test]
    fn roundtrip_and_partial_file() {
        let dir = tempfile::tempdir().unwrap();
        let s = AppSettings {
            dark_mode: true,
            accent: "#FA6D7B".into(),
            ..Default::default()
        };
        save(dir.path(), &s).unwrap();
        assert_eq!(load(dir.path()), s);

        std::fs::write(dir.path().join(FILE_NAME), r#"{"darkMode": true}"#).unwrap();
        let partial = load(dir.path());
        assert!(partial.dark_mode);
        assert_eq!(partial.accent, "#204AEA");
    }

    #[test]
    fn corrupt_or_invalid_file_falls_back_to_defaults() {
        let dir = tempfile::tempdir().unwrap();
        std::fs::write(dir.path().join(FILE_NAME), "{kaputt").unwrap();
        assert_eq!(load(dir.path()), AppSettings::default());
        std::fs::write(dir.path().join(FILE_NAME), r#"{"accent": "blau"}"#).unwrap();
        assert_eq!(load(dir.path()), AppSettings::default());
    }

    #[test]
    fn recent_projects_are_unique_and_limited() {
        let mut s = AppSettings::default();
        for p in ["a", "b", "c", "d", "e", "f", "c"] {
            s.remember_project(p);
        }
        assert_eq!(s.recent_projects, vec!["c", "f", "e", "d", "b"]);
    }

    #[test]
    fn frontend_cannot_change_tex_directory_or_recent_projects() {
        let mut current = AppSettings::default();
        current.remember_project("/projekt");
        let incoming = AppSettings {
            dark_mode: true,
            tex_directory: Some("/tmp/boese".into()),
            recent_projects: vec!["/etc".into()],
            ..Default::default()
        };
        let merged = current.merge_from_frontend(incoming);
        assert!(merged.dark_mode);
        assert_eq!(merged.tex_directory, None);
        assert_eq!(merged.recent_projects, vec!["/projekt"]);
    }

    #[test]
    fn rejects_invalid_colors() {
        let s = AppSettings {
            accent: "#12345".into(),
            ..Default::default()
        };
        assert_eq!(s.validate().unwrap_err().code(), "invalid_setting");
        assert!(save(tempfile::tempdir().unwrap().path(), &s).is_err());
    }
}
