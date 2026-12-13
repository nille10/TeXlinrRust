//! Bilderordner eines Projekts (Java: `model.image.ImageLibrary`).
//!
//! Anders als in Java liegt `img/` im Projektordner (ADR-001) und die Angaben stehen in der
//! Projektdatei statt in `figures.properties`. Die Regeln (Namensbereinigung, Labelvorschlag,
//! Formate, Umwandlung, Papierkorb, Kopieren beim Build) sind unverändert.

use std::cmp::Ordering;
use std::collections::HashMap;
use std::fs;
use std::path::{Path, PathBuf};

use serde::Serialize;

use crate::error::{CoreError, CoreResult};
use crate::model::images::{extension_of, strip_extension};
use crate::model::{ImageMeta, ImagePlacement, Project};

/// Name des Bilderordners im Projekt und im Build.
pub const FOLDER_NAME: &str = "img";

const NATIVE_FORMATS: [&str; 4] = ["png", "jpg", "jpeg", "pdf"];
const CONVERTIBLE_FORMATS: [&str; 2] = ["gif", "bmp"];

/// Ein Bild, das tatsächlich im Ordner liegt.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ImageEntry {
    #[serde(flatten)]
    pub meta: ImageMeta,
    pub size: u64,
    pub last_modified: i64,
}

/// `String.CASE_INSENSITIVE_ORDER` aus Java.
pub fn compare_case_insensitive(a: &str, b: &str) -> Ordering {
    let mut ai = a.encode_utf16();
    let mut bi = b.encode_utf16();
    loop {
        match (ai.next(), bi.next()) {
            (None, None) => return Ordering::Equal,
            (None, Some(_)) => return Ordering::Less,
            (Some(_), None) => return Ordering::Greater,
            (Some(x), Some(y)) => {
                if x == y {
                    continue;
                }
                let fold = |u: u16| -> u32 {
                    let c = char::from_u32(u as u32).unwrap_or('\u{FFFD}');
                    let up = c
                        .to_uppercase()
                        .next()
                        .filter(|_| c.to_uppercase().count() == 1)
                        .unwrap_or(c);
                    let low = up
                        .to_lowercase()
                        .next()
                        .filter(|_| up.to_lowercase().count() == 1)
                        .unwrap_or(up);
                    low as u32
                };
                let (fx, fy) = (fold(x), fold(y));
                if fx != fy {
                    return fx.cmp(&fy);
                }
            }
        }
    }
}

/// Sortiert Bilder wie die `TreeMap` der Java-Version.
pub fn sort_like_java(entries: &mut [ImageEntry]) {
    entries.sort_by(|a, b| compare_case_insensitive(&a.meta.file_name, &b.meta.file_name));
}

/// `true`, wenn der Name eine einfache Datei ohne Pfadanteile ist.
pub fn is_plain_file_name(name: &str) -> bool {
    !name.is_empty()
        && name != "."
        && name != ".."
        && !name.contains(['/', '\\', ':', '\0'])
        && Path::new(name).file_name().is_some_and(|f| f == name)
}

pub fn is_supported_file(name: &str) -> bool {
    NATIVE_FORMATS.contains(&extension_of(name).as_str())
}

pub fn can_import(name: &str) -> bool {
    let ext = extension_of(name);
    NATIVE_FORMATS.contains(&ext.as_str()) || CONVERTIBLE_FORMATS.contains(&ext.as_str())
}

/// Java: `ImageLibrary.sanitizeBaseName`.
pub fn sanitize_base_name(input: &str) -> String {
    let s = crate::java::trim(input)
        .replace('ä', "ae")
        .replace('ö', "oe")
        .replace('ü', "ue")
        .replace('Ä', "Ae")
        .replace('Ö', "Oe")
        .replace('Ü', "Ue")
        .replace('ß', "ss");
    let mut out = String::new();
    let mut last_underscore = false;
    for c in s.chars() {
        let keep = c.is_ascii_alphanumeric() || c == '-' || c == '_';
        let c = if keep { c } else { '_' };
        if c == '_' {
            if !last_underscore {
                out.push('_');
            }
            last_underscore = true;
        } else {
            out.push(c);
            last_underscore = false;
        }
    }
    let out = out.trim_matches('_').to_string();
    if out.is_empty() {
        "bild".into()
    } else {
        out
    }
}

/// `[A-Za-z0-9][A-Za-z0-9:_.\-]*` oder leer.
pub fn is_valid_label(label: &str) -> bool {
    let mut chars = label.chars();
    match chars.next() {
        None => true,
        Some(c) if c.is_ascii_alphanumeric() => {
            chars.all(|c| c.is_ascii_alphanumeric() || matches!(c, ':' | '_' | '.' | '-'))
        }
        _ => false,
    }
}

/// Java: `suggestLabel` (`fig:` + Dateiname in Kleinbuchstaben, eindeutig mit `_2`, `_3`, …).
pub fn suggest_label(file_name: &str, taken: impl Fn(&str) -> bool) -> String {
    let lower = strip_extension(file_name).to_lowercase();
    let mut slug = String::new();
    let mut in_run = false;
    for c in lower.chars() {
        if c.is_ascii_lowercase() || c.is_ascii_digit() {
            slug.push(c);
            in_run = false;
        } else if !in_run {
            slug.push('_');
            in_run = true;
        }
    }
    let slug = slug.trim_matches('_');
    let base = format!("fig:{}", if slug.is_empty() { "bild" } else { slug });
    let mut candidate = base.clone();
    let mut i = 2;
    while taken(&candidate) {
        candidate = format!("{base}_{i}");
        i += 1;
    }
    candidate
}

/// Liest den Bilderordner ein und gleicht die Angaben im Projekt ab (Java: `refresh`).
/// Neue Bilder bekommen ein Label vorgeschlagen; Angaben verschwundener Dateien bleiben im
/// Projekt erhalten (wie die Einträge in `figures.properties`).
pub fn refresh(project: &mut Project, image_dir: &Path) -> CoreResult<Vec<ImageEntry>> {
    refresh_with(project, image_dir, None)
}

/// Wie [`refresh`]; neue Bilder übernehmen ihre Angaben aus einer alten `figures.properties`.
pub fn refresh_with(
    project: &mut Project,
    image_dir: &Path,
    legacy: Option<&HashMap<String, String>>,
) -> CoreResult<Vec<ImageEntry>> {
    fs::create_dir_all(image_dir).map_err(|e| CoreError::io(image_dir, e))?;
    let mut entries = Vec::new();
    let read = fs::read_dir(image_dir).map_err(|e| CoreError::io(image_dir, e))?;
    let mut added: Vec<String> = Vec::new();
    for item in read.flatten() {
        let Ok(file_type) = item.file_type() else {
            continue;
        };
        if !file_type.is_file() {
            continue;
        }
        let Some(name) = item.file_name().to_str().map(str::to_string) else {
            continue;
        };
        if !is_supported_file(&name) {
            continue;
        }
        let Ok(md) = item.metadata() else { continue };
        let meta = match project.image(&name) {
            Some(m) => m.clone(),
            None => {
                added.push(name.clone());
                match legacy {
                    Some(props) => meta_from_properties(&name, props),
                    None => ImageMeta::new(&name),
                }
            }
        };
        entries.push(ImageEntry {
            meta,
            size: md.len(),
            last_modified: modified_millis(&md),
        });
    }
    sort_like_java(&mut entries);

    for name in &added {
        let index = entries
            .iter()
            .position(|e| &e.meta.file_name == name)
            .unwrap();
        let label = entries[index].meta.label.clone();
        let taken = |candidate: &str| {
            entries
                .iter()
                .enumerate()
                .any(|(i, e)| i != index && e.meta.label == candidate)
        };
        if crate::java::is_blank(&label) || taken(&label) {
            let suggestion = suggest_label(name, taken);
            entries[index].meta.label = suggestion;
        }
        project.images.push(entries[index].meta.clone());
    }
    Ok(entries)
}

/// Angaben eines Bildes aus `figures.properties` (Java: `readMetadata`).
pub fn meta_from_properties(name: &str, props: &HashMap<String, String>) -> ImageMeta {
    let mut meta = ImageMeta::new(name);
    let get = |key: &str| props.get(&format!("{name}.{key}")).map(String::as_str);
    meta.placement = ImagePlacement::from_name(get("placement"), ImagePlacement::Auto);
    if let Some(w) = crate::java::parse_int(crate::java::trim(get("width").unwrap_or("100"))) {
        meta.set_width_percent(w);
    }
    meta.caption = get("caption").unwrap_or("").to_string();
    meta.set_label(get("label").unwrap_or(""));
    meta
}

/// Wie [`refresh_with`], ohne den Ordner anzulegen (für alte Bilderordner beim Import).
pub fn refresh_with_readonly(
    project: &mut Project,
    image_dir: &Path,
    legacy: Option<&HashMap<String, String>>,
) -> CoreResult<Vec<ImageEntry>> {
    if !image_dir.is_dir() {
        return Ok(Vec::new());
    }
    refresh_with(project, image_dir, legacy)
}

fn modified_millis(md: &fs::Metadata) -> i64 {
    md.modified()
        .ok()
        .and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok())
        .map(|d| d.as_millis() as i64)
        .unwrap_or(0)
}

/// Übernimmt eine Datei in den Bilderordner (Java: `importFile`). GIF und BMP werden zu PNG.
/// Liefert den Dateinamen im Ordner.
pub fn import_file(image_dir: &Path, source: &Path) -> CoreResult<String> {
    if !source.is_file() {
        return Err(CoreError::InvalidData("Keine Datei.".into()));
    }
    fs::create_dir_all(image_dir).map_err(|e| CoreError::io(image_dir, e))?;
    let absolute = fs::canonicalize(source).map_err(|e| CoreError::io(source, e))?;
    let dir = fs::canonicalize(image_dir).map_err(|e| CoreError::io(image_dir, e))?;
    if absolute.parent() == Some(dir.as_path()) {
        return Ok(absolute.file_name().unwrap().to_string_lossy().into_owned());
    }
    let file_name = source
        .file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_default();
    let extension = extension_of(&file_name);
    let base = sanitize_base_name(strip_extension(&file_name));
    let target_ext = if CONVERTIBLE_FORMATS.contains(&extension.as_str()) {
        "png"
    } else {
        extension.as_str()
    };
    if !NATIVE_FORMATS.contains(&extension.as_str())
        && !CONVERTIBLE_FORMATS.contains(&extension.as_str())
    {
        return Err(unsupported(&extension));
    }
    let target = unique_target(image_dir, &base, target_ext);
    copy_or_convert(source, &target)?;
    Ok(target.file_name().unwrap().to_string_lossy().into_owned())
}

fn unsupported(extension: &str) -> CoreError {
    CoreError::InvalidData(format!(
        "Das Format .{extension} wird von LaTeX nicht unterstützt (erlaubt: PNG, JPG, PDF; GIF und BMP werden zu PNG umgewandelt)."
    ))
}

/// Kopiert ein Bild nach `target`; GIF und BMP werden dabei zu PNG.
pub fn copy_or_convert(source: &Path, target: &Path) -> CoreResult<()> {
    let extension = extension_of(&source.to_string_lossy());
    if NATIVE_FORMATS.contains(&extension.as_str()) {
        fs::copy(source, target).map_err(|e| CoreError::io(target, e))?;
        copy_mtime(source, target);
        return Ok(());
    }
    if CONVERTIBLE_FORMATS.contains(&extension.as_str()) {
        let img = image::open(source)
            .map_err(|_| CoreError::InvalidData("Das Bild konnte nicht gelesen werden.".into()))?;
        img.save_with_format(target, image::ImageFormat::Png)
            .map_err(|e| {
                CoreError::InvalidData(format!("Das Bild konnte nicht gespeichert werden: {e}"))
            })?;
        return Ok(());
    }
    Err(unsupported(&extension))
}

pub(crate) fn copy_mtime(from: &Path, to: &Path) {
    let Ok(modified) = fs::metadata(from).and_then(|md| md.modified()) else {
        return;
    };
    if let Ok(file) = fs::OpenOptions::new().write(true).open(to) {
        let _ = file.set_times(fs::FileTimes::new().set_modified(modified));
    }
}

fn unique_target(dir: &Path, base: &str, extension: &str) -> PathBuf {
    let mut target = dir.join(format!("{base}.{extension}"));
    let mut i = 2;
    while target.exists() {
        target = dir.join(format!("{base}_{i}.{extension}"));
        i += 1;
    }
    target
}

/// Benennt ein Bild um (Java: `rename`). Liefert den neuen Dateinamen.
pub fn rename(
    project: &mut Project,
    image_dir: &Path,
    old_name: &str,
    new_base: &str,
) -> CoreResult<String> {
    if !is_plain_file_name(old_name) {
        return Err(CoreError::PathOutsideRoot {
            path: old_name.into(),
        });
    }
    let ext = extension_of(old_name);
    let new_name = format!("{}.{}", sanitize_base_name(new_base), ext);
    if new_name == old_name {
        return Ok(new_name);
    }
    let from = image_dir.join(old_name);
    let to = image_dir.join(&new_name);
    if to.exists() && !same_file_ignoring_case(&from, &to) {
        return Err(CoreError::InvalidData(
            "Eine Datei mit diesem Namen existiert bereits.".into(),
        ));
    }
    fs::rename(&from, &to).map_err(|e| CoreError::io(&from, e))?;
    if let Some(meta) = project.images.iter_mut().find(|m| m.file_name == old_name) {
        meta.file_name = new_name.clone();
    }
    project.images.retain(|m| m.file_name != old_name);
    Ok(new_name)
}

fn same_file_ignoring_case(a: &Path, b: &Path) -> bool {
    match (fs::canonicalize(a), fs::canonicalize(b)) {
        (Ok(x), Ok(y)) => x == y,
        _ => false,
    }
}

/// Verschiebt ein Bild in den Papierkorb, sonst wird es gelöscht (Java: `delete`).
pub fn delete(project: &mut Project, image_dir: &Path, name: &str) -> CoreResult<()> {
    if !is_plain_file_name(name) {
        return Err(CoreError::PathOutsideRoot { path: name.into() });
    }
    let path = image_dir.join(name);
    if path.exists() && trash::delete(&path).is_err() {
        fs::remove_file(&path).map_err(|e| CoreError::io(&path, e))?;
    }
    project.images.retain(|m| m.file_name != name);
    Ok(())
}

/// Kurzbeschreibung für die Detailansicht (Java: `DetailPanel.describe`), z. B.
/// „PNG · 640 × 480 px · 12 KB“ oder „PDF · 1,5 MB“.
pub fn describe(image_dir: &Path, entry: &ImageEntry) -> String {
    let size = human_size(entry.size);
    if entry.meta.is_pdf() {
        return format!("PDF · {size}");
    }
    let kind = entry.meta.extension().to_uppercase();
    match image::image_dimensions(image_dir.join(&entry.meta.file_name)) {
        Ok((w, h)) => format!("{kind} · {w} × {h} px · {size}"),
        Err(_) => format!("{kind} · {size}"),
    }
}

/// Java: `humanSize` mit deutschem Zahlenformat.
pub fn human_size(bytes: u64) -> String {
    if bytes < 1024 {
        format!("{bytes} B")
    } else if bytes < 1024 * 1024 {
        format!("{:.0} KB", bytes as f64 / 1024.0)
    } else {
        format!("{:.1} MB", bytes as f64 / (1024.0 * 1024.0)).replace('.', ",")
    }
}

/// Verkleinertes Vorschaubild als PNG (für Raster-Bilder; PDFs zeichnet die Oberfläche selbst).
pub fn thumbnail_png(image_dir: &Path, name: &str, max: u32) -> CoreResult<Vec<u8>> {
    if !is_plain_file_name(name) {
        return Err(CoreError::PathOutsideRoot { path: name.into() });
    }
    let path = image_dir.join(name);
    let img = image::open(&path).map_err(|e| CoreError::InvalidData(format!("{name}: {e}")))?;
    let thumb = if img.width() > max || img.height() > max {
        img.thumbnail(max, max)
    } else {
        img
    };
    let mut out = std::io::Cursor::new(Vec::new());
    thumb
        .write_to(&mut out, image::ImageFormat::Png)
        .map_err(|e| CoreError::InvalidData(format!("{name}: {e}")))?;
    Ok(out.into_inner())
}

/// Ob eine vorhandene Datei als unveränderte Kopie von `entry` gilt (gleiche Größe und
/// Änderungszeit, wie in Java).
pub fn is_unchanged_copy(md: &fs::Metadata, entry: &ImageEntry) -> bool {
    md.len() == entry.size && modified_millis(md) == entry.last_modified
}

/// Kopiert die Bilder nach `<ziel>/img/`, unveränderte Dateien werden übersprungen
/// (Java: `copyImagesTo`, Vergleich über Größe und Änderungszeit).
pub fn copy_images_to(
    entries: &[ImageEntry],
    image_dir: &Path,
    target_root: &Path,
) -> CoreResult<()> {
    let target = target_root.join(FOLDER_NAME);
    fs::create_dir_all(&target).map_err(|e| CoreError::io(&target, e))?;
    for e in entries {
        let source = image_dir.join(&e.meta.file_name);
        let destination = target.join(&e.meta.file_name);
        let current = fs::metadata(&destination)
            .map(|md| is_unchanged_copy(&md, e))
            .unwrap_or(false);
        if !current {
            fs::copy(&source, &destination).map_err(|err| CoreError::io(&destination, err))?;
            copy_mtime(&source, &destination);
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn human_sizes_like_java() {
        assert_eq!(human_size(512), "512 B");
        assert_eq!(human_size(12 * 1024 + 300), "12 KB");
        assert_eq!(human_size(1024 * 1024 * 3 / 2), "1,5 MB");
    }

    #[test]
    fn sanitizes_like_java() {
        assert_eq!(sanitize_base_name(" Mein Bild (1) "), "Mein_Bild_1");
        assert_eq!(sanitize_base_name("Größe_über"), "Groesse_ueber");
        assert_eq!(sanitize_base_name("__"), "bild");
        assert_eq!(sanitize_base_name("a--b"), "a--b");
    }

    #[test]
    fn suggests_unique_labels() {
        assert_eq!(suggest_label("Diagramm 2.png", |_| false), "fig:diagramm_2");
        assert_eq!(
            suggest_label("logo.png", |l| l == "fig:logo" || l == "fig:logo_2"),
            "fig:logo_3"
        );
        assert_eq!(suggest_label("äö.png", |_| false), "fig:bild");
    }

    #[test]
    fn plain_names_only() {
        assert!(is_plain_file_name("a.png"));
        assert!(!is_plain_file_name("../a.png"));
        assert!(!is_plain_file_name("a/b.png"));
        assert!(!is_plain_file_name("C:x.png"));
    }

    #[test]
    fn refresh_import_rename_delete() {
        let dir = tempfile::tempdir().unwrap();
        let img = dir.path().join("img");
        let mut p = Project::default();
        let src = dir.path().join("Mein Logo.gif");
        image::RgbImage::new(4, 4)
            .save_with_format(&src, image::ImageFormat::Gif)
            .unwrap();
        let name = import_file(&img, &src).unwrap();
        assert_eq!(name, "Mein_Logo.png");
        std::fs::write(img.join("b.PDF"), b"%PDF").unwrap();
        std::fs::write(img.join("notiz.txt"), b"x").unwrap();
        let entries = refresh(&mut p, &img).unwrap();
        let names: Vec<_> = entries.iter().map(|e| e.meta.file_name.as_str()).collect();
        assert_eq!(names, vec!["b.PDF", "Mein_Logo.png"]);
        assert_eq!(entries[1].meta.label, "fig:mein_logo");
        let renamed = rename(&mut p, &img, "Mein_Logo.png", "Logo neu").unwrap();
        assert_eq!(renamed, "Logo_neu.png");
        assert!(p.image("Logo_neu.png").is_some());
        delete(&mut p, &img, "b.PDF").unwrap();
        assert!(p.image("b.PDF").is_none());
        assert!(delete(&mut p, &img, "../x").is_err());
    }
}
