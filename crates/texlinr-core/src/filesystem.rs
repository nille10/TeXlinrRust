//! Sichere Dateisystem-Operationen.
//!
//! * [`write_atomic`] schreibt erst in eine temporäre Datei im Zielordner und benennt sie dann
//!   um. Ein Absturz während des Schreibens hinterlässt so nie eine halb geschriebene Datei.
//! * [`ensure_inside`] verhindert, dass ein Pfad einen erlaubten Wurzelordner verlässt
//!   (z. B. über `..` oder absolute Pfade).

use std::fs;
use std::io::Write;
use std::path::{Component, Path, PathBuf};

use crate::error::{CoreError, CoreResult};

/// Schreibt `bytes` atomar nach `target`. Fehlende Elternordner werden angelegt.
pub fn write_atomic(target: &Path, bytes: &[u8]) -> CoreResult<()> {
    let dir = target
        .parent()
        .filter(|p| !p.as_os_str().is_empty())
        .unwrap_or_else(|| Path::new("."));
    fs::create_dir_all(dir).map_err(|e| CoreError::io(dir, e))?;

    let file_name = target
        .file_name()
        .ok_or_else(|| CoreError::InvalidData(format!("kein Dateiname: {}", target.display())))?;
    let tmp = dir.join(format!(
        ".{}.tmp-{}",
        file_name.to_string_lossy(),
        std::process::id()
    ));

    let result = (|| {
        let mut file = fs::File::create(&tmp)?;
        file.write_all(bytes)?;
        file.sync_all()?;
        drop(file);
        fs::rename(&tmp, target)
    })();

    if let Err(e) = result {
        let _ = fs::remove_file(&tmp);
        return Err(CoreError::io(target, e));
    }
    Ok(())
}

/// Liefert `root.join(relative)`, wenn `relative` ein reiner relativer Pfad ohne `..` ist.
pub fn ensure_inside(root: &Path, relative: &Path) -> CoreResult<PathBuf> {
    let outside = || CoreError::PathOutsideRoot {
        path: relative.to_path_buf(),
    };
    if relative.as_os_str().is_empty() {
        return Err(outside());
    }
    for component in relative.components() {
        match component {
            Component::Normal(_) | Component::CurDir => {}
            Component::ParentDir | Component::RootDir | Component::Prefix(_) => {
                return Err(outside())
            }
        }
    }
    Ok(root.join(relative))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn write_atomic_creates_parent_and_replaces_content() {
        let dir = tempfile::tempdir().unwrap();
        let target = dir.path().join("a/b/projekt.texlinr");
        write_atomic(&target, b"eins").unwrap();
        write_atomic(&target, "zwei äöü".as_bytes()).unwrap();
        assert_eq!(fs::read_to_string(&target).unwrap(), "zwei äöü");
        let leftovers: Vec<_> = fs::read_dir(target.parent().unwrap())
            .unwrap()
            .map(|e| e.unwrap().file_name().to_string_lossy().into_owned())
            .collect();
        assert_eq!(leftovers, vec!["projekt.texlinr".to_string()]);
    }

    #[test]
    fn ensure_inside_accepts_plain_relative_paths() {
        let root = Path::new("/projekt");
        assert_eq!(
            ensure_inside(root, Path::new("img/logo.png")).unwrap(),
            root.join("img/logo.png")
        );
        assert!(ensure_inside(root, Path::new("./img/logo.png")).is_ok());
    }

    #[test]
    fn ensure_inside_rejects_escapes() {
        let root = Path::new("/projekt");
        for bad in ["../geheim.txt", "img/../../x", "/etc/passwd", ""] {
            let err = ensure_inside(root, Path::new(bad)).unwrap_err();
            assert_eq!(err.code(), "path_outside_root", "{bad}");
        }
    }
}
