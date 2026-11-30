//! TeX unter Windows, macOS und Linux finden (ADR-002).
//!
//! Suchreihenfolge: 1. vom Nutzer gewählter Ordner, 2. PATH (unter macOS ergänzt um den
//! PATH der Login-Shell), 3. bekannte Installationsorte. Jedes Programm wird mit `--version`
//! geprüft (Zeitlimit 15 s wie in Java).

use std::path::{Path, PathBuf};
use std::sync::OnceLock;
use std::time::Duration;

use serde::Serialize;

use super::process::{run_capture, RunOptions};

/// Programme, die TeXlinr aufrufen darf (keine anderen, keine Shell).
pub const TOOLS: [&str; 4] = ["latexmk", "pdflatex", "bibtex", "biber"];

const PROBE_TIMEOUT: Duration = Duration::from_secs(15);

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ToolStatus {
    pub path: Option<PathBuf>,
    /// `--version` lief erfolgreich.
    pub works: bool,
    /// Erste Zeile der Versionsausgabe oder Fehlerhinweis.
    pub info: String,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct TexInstallation {
    /// Ordner mit pdflatex.
    pub directory: Option<PathBuf>,
    /// „TeX Live“, „MiKTeX“, „MacTeX“ oder leer.
    pub distribution: String,
    /// Woher der Ordner stammt: `settings`, `path` oder `known`.
    pub source: String,
    pub latexmk: ToolStatus,
    pub pdflatex: ToolStatus,
    pub bibtex: ToolStatus,
    pub biber: ToolStatus,
    /// Zusätzliche PATH-Einträge für Kindprozesse (TeX-Ordner und Login-Shell-PATH).
    pub child_path: Vec<PathBuf>,
}

impl TexInstallation {
    pub fn found(&self) -> bool {
        self.pdflatex.works
    }

    pub fn tool(&self, name: &str) -> &ToolStatus {
        match name {
            "latexmk" => &self.latexmk,
            "pdflatex" => &self.pdflatex,
            "bibtex" => &self.bibtex,
            _ => &self.biber,
        }
    }
}

fn exe_name(tool: &str) -> String {
    if cfg!(windows) {
        format!("{tool}.exe")
    } else {
        tool.to_string()
    }
}

/// PATH der Login-Shell (nur macOS, einmal pro Programmstart, Zeitlimit 3 s).
pub fn login_shell_path() -> &'static [PathBuf] {
    static CACHE: OnceLock<Vec<PathBuf>> = OnceLock::new();
    CACHE.get_or_init(|| {
        if !cfg!(target_os = "macos") {
            return Vec::new();
        }
        let shell = std::env::var("SHELL").unwrap_or_else(|_| "/bin/zsh".into());
        let opts = RunOptions {
            timeout: Duration::from_secs(3),
            ..Default::default()
        };
        match run_capture(
            Path::new(&shell),
            &["-l", "-c", "printf %s \"$PATH\""],
            &opts,
        ) {
            Ok(out) if out.status == Some(0) => std::env::split_paths(out.output.trim()).collect(),
            _ => Vec::new(),
        }
    })
}

/// Bekannte Installationsorte, neueste TeX-Live-Jahre zuerst.
pub fn known_locations() -> Vec<PathBuf> {
    let mut out = Vec::new();
    if cfg!(target_os = "macos") {
        out.push(PathBuf::from("/Library/TeX/texbin"));
        out.extend(texlive_years(
            Path::new("/usr/local/texlive"),
            &["bin/universal-darwin"],
        ));
        out.push(PathBuf::from("/opt/homebrew/bin"));
        out.push(PathBuf::from("/usr/local/bin"));
        if let Some(home) = std::env::var_os("HOME") {
            out.push(PathBuf::from(home).join("bin"));
        }
    } else if cfg!(windows) {
        if let Some(local) = std::env::var_os("LOCALAPPDATA") {
            out.push(PathBuf::from(local).join(r"Programs\MiKTeX\miktex\bin\x64"));
        }
        if let Some(pf) = std::env::var_os("ProgramFiles") {
            out.push(PathBuf::from(pf).join(r"MiKTeX\miktex\bin\x64"));
        }
        out.extend(texlive_years(
            Path::new(r"C:\texlive"),
            &[r"bin\windows", r"bin\win64", r"bin\win32"],
        ));
        out.extend(registry_locations());
    } else {
        out.extend(texlive_years(
            Path::new("/usr/local/texlive"),
            &["bin/x86_64-linux", "bin/aarch64-linux"],
        ));
        out.push(PathBuf::from("/usr/bin"));
    }
    out
}

fn texlive_years(base: &Path, subdirs: &[&str]) -> Vec<PathBuf> {
    let mut years: Vec<(u32, PathBuf)> = std::fs::read_dir(base)
        .into_iter()
        .flatten()
        .flatten()
        .filter_map(|e| {
            let name = e.file_name().to_string_lossy().into_owned();
            name.parse::<u32>().ok().map(|y| (y, e.path()))
        })
        .collect();
    years.sort_by_key(|b| std::cmp::Reverse(b.0));
    years
        .into_iter()
        .flat_map(|(_, dir)| subdirs.iter().map(move |s| dir.join(s)).collect::<Vec<_>>())
        .collect()
}

#[cfg(windows)]
fn registry_locations() -> Vec<PathBuf> {
    use winreg::enums::{HKEY_CURRENT_USER, HKEY_LOCAL_MACHINE};
    use winreg::RegKey;
    let mut out = Vec::new();
    for (hive, value) in [
        (HKEY_CURRENT_USER, "UserInstall"),
        (HKEY_LOCAL_MACHINE, "CommonInstall"),
    ] {
        let Ok(base) = RegKey::predef(hive).open_subkey(r"Software\MiKTeX.org\MiKTeX") else {
            continue;
        };
        for version in base.enum_keys().flatten() {
            if let Ok(core) = base.open_subkey(format!(r"{version}\Core")) {
                if let Ok(dir) = core.get_value::<String, _>(value) {
                    out.push(PathBuf::from(dir).join(r"miktex\bin\x64"));
                }
            }
        }
    }
    out
}

#[cfg(not(windows))]
fn registry_locations() -> Vec<PathBuf> {
    Vec::new()
}

/// Kandidatenordner mit Herkunft in Suchreihenfolge.
pub fn candidates(user_dir: Option<&Path>) -> Vec<(PathBuf, &'static str)> {
    let mut out: Vec<(PathBuf, &'static str)> = Vec::new();
    if let Some(dir) = user_dir.filter(|d| !d.as_os_str().is_empty()) {
        out.push((dir.to_path_buf(), "settings"));
    }
    let mut path: Vec<PathBuf> = std::env::var_os("PATH")
        .map(|p| std::env::split_paths(&p).collect())
        .unwrap_or_default();
    path.extend(login_shell_path().iter().cloned());
    out.extend(path.into_iter().map(|p| (p, "path")));
    out.extend(known_locations().into_iter().map(|p| (p, "known")));
    let mut seen = std::collections::HashSet::new();
    out.retain(|(p, _)| seen.insert(p.clone()));
    out
}

fn probe(path: &Path) -> ToolStatus {
    let opts = RunOptions {
        timeout: PROBE_TIMEOUT,
        ..Default::default()
    };
    match run_capture(path, &["--version"], &opts) {
        Ok(out) => {
            let first = out
                .output
                .lines()
                .map(str::trim)
                .find(|l| !l.is_empty())
                .unwrap_or("")
                .to_string();
            let works = out.status == Some(0);
            let info = if works {
                first
            } else if path.file_stem().and_then(|s| s.to_str()) == Some("latexmk") && cfg!(windows)
            {
                "latexmk ist installiert, startet aber nicht (fehlt Perl?).".into()
            } else {
                format!("Start fehlgeschlagen: {first}")
            };
            ToolStatus {
                path: Some(path.to_path_buf()),
                works,
                info,
            }
        }
        Err(e) => ToolStatus {
            path: Some(path.to_path_buf()),
            works: false,
            info: e.to_string(),
        },
    }
}

/// Sucht die TeX-Installation. Dauert bis zu einige Sekunden; nicht im UI-Thread aufrufen.
pub fn detect(user_dir: Option<&Path>) -> TexInstallation {
    let candidates = candidates(user_dir);
    let mut inst = TexInstallation::default();
    // Ordner mit einem lauffähigen pdflatex.
    for (dir, source) in &candidates {
        let exe = dir.join(exe_name("pdflatex"));
        if !exe.is_file() {
            continue;
        }
        let status = probe(&exe);
        if status.works {
            inst.directory = Some(dir.clone());
            inst.source = source.to_string();
            inst.distribution = distribution(&status.info, dir);
            inst.pdflatex = status;
            break;
        } else if inst.pdflatex.path.is_none() {
            inst.pdflatex = status;
        }
    }
    // Die übrigen Programme bevorzugt aus demselben Ordner.
    for tool in ["latexmk", "bibtex", "biber"] {
        let mut dirs: Vec<PathBuf> = inst.directory.iter().cloned().collect();
        dirs.extend(candidates.iter().map(|(d, _)| d.clone()));
        let status = dirs
            .iter()
            .map(|d| d.join(exe_name(tool)))
            .find(|p| p.is_file())
            .map(|p| probe(&p))
            .unwrap_or_else(|| ToolStatus {
                path: None,
                works: false,
                info: "nicht gefunden".into(),
            });
        match tool {
            "latexmk" => inst.latexmk = status,
            "bibtex" => inst.bibtex = status,
            _ => inst.biber = status,
        }
    }
    if inst.pdflatex.path.is_none() {
        inst.pdflatex.info = "nicht gefunden".into();
    }
    inst.child_path = inst
        .directory
        .iter()
        .cloned()
        .chain(login_shell_path().iter().cloned())
        .collect();
    inst
}

fn distribution(version_line: &str, dir: &Path) -> String {
    let lower = version_line.to_lowercase();
    if lower.contains("miktex") {
        "MiKTeX".into()
    } else if dir.starts_with("/Library/TeX") {
        "MacTeX".into()
    } else if lower.contains("tex live") {
        "TeX Live".into()
    } else {
        String::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn user_dir_comes_first_without_duplicates() {
        let c = candidates(Some(Path::new("/opt/tex")));
        assert_eq!(c[0], (PathBuf::from("/opt/tex"), "settings"));
        let mut seen = std::collections::HashSet::new();
        assert!(c.iter().all(|(p, _)| seen.insert(p.clone())));
    }

    #[test]
    fn texlive_newest_year_first() {
        let dir = tempfile::tempdir().unwrap();
        for y in ["2022", "2024", "texmf-local"] {
            std::fs::create_dir_all(dir.path().join(y)).unwrap();
        }
        let found = texlive_years(dir.path(), &["bin/x"]);
        assert_eq!(
            found,
            vec![dir.path().join("2024/bin/x"), dir.path().join("2022/bin/x")]
        );
    }
}
