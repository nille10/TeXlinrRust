//! Neues Projektformat `projekt.texlinr` (ADR-001): JSON mit Schemaversion.

use serde::{Deserialize, Serialize};

use crate::error::{CoreError, CoreResult};
use crate::model::{Column, ImageMeta, LatexSettings, OutlineNode, Project, SourceEntry};

/// Aktuelle Schemaversion. Ältere Versionen werden beim Laden migriert, neuere abgelehnt.
pub const SCHEMA_VERSION: u32 = 1;

/// Dateiname der Projektdatei im Projektordner.
pub const PROJECT_FILE: &str = "projekt.texlinr";

#[derive(Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct FileV1 {
    schema_version: u32,
    #[serde(default)]
    generator: String,
    outline: OutlineNode,
    #[serde(default)]
    columns: Vec<Column>,
    #[serde(default = "LatexSettings::default")]
    formalities: LatexSettings,
    #[serde(default)]
    sources: Vec<SourceEntry>,
    #[serde(default)]
    images: Vec<ImageMeta>,
}

pub fn write(project: &Project, generator: &str) -> CoreResult<String> {
    let file = FileV1 {
        schema_version: SCHEMA_VERSION,
        generator: generator.to_string(),
        outline: project.root.clone(),
        columns: project.columns.clone(),
        formalities: project.formalities.clone(),
        sources: project.sources.clone(),
        images: project.images.clone(),
    };
    let mut text =
        serde_json::to_string_pretty(&file).map_err(|e| CoreError::InvalidData(e.to_string()))?;
    text.push('\n');
    Ok(text)
}

pub fn read(text: &str) -> CoreResult<Project> {
    #[derive(Deserialize)]
    #[serde(rename_all = "camelCase")]
    struct Version {
        schema_version: u32,
    }
    let version: Version = serde_json::from_str(text)
        .map_err(|e| CoreError::InvalidData(format!("Die Projektdatei ist beschädigt: {e}")))?;
    if version.schema_version > SCHEMA_VERSION {
        return Err(CoreError::InvalidData(format!(
            "Die Projektdatei stammt aus einer neueren TeXlinr-Version (Schema {}).",
            version.schema_version
        )));
    }
    let file: FileV1 = serde_json::from_str(text)
        .map_err(|e| CoreError::InvalidData(format!("Die Projektdatei ist beschädigt: {e}")))?;
    for image in &file.images {
        if !crate::images::is_plain_file_name(&image.file_name) {
            return Err(CoreError::InvalidData(format!(
                "Ungültiger Bildname in der Projektdatei: {}",
                image.file_name
            )));
        }
    }
    let mut project = Project {
        root: file.outline,
        columns: file.columns,
        formalities: file.formalities.normalized(),
        sources: file.sources,
        images: file.images,
    };
    // Werte für Spalten, die es nicht gibt, verwerfen.
    let ids: Vec<_> = project.columns.iter().map(|c| c.id).collect();
    fn prune(n: &mut OutlineNode, ids: &[u32]) {
        n.values.retain(|k, _| ids.contains(k));
        n.children.iter_mut().for_each(|c| prune(c, ids));
    }
    prune(&mut project.root, &ids);
    project.renumber();
    Ok(project)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::{ColumnType, ColumnValue};

    #[test]
    fn roundtrip() {
        let mut p = Project::new("Arbeit");
        let id = p.add_column("Erledigt", ColumnType::Checkbox);
        let mut child = OutlineNode::new(0, "Kapitel");
        child.content = "Text".into();
        child.values.insert(id, ColumnValue::Bool(true));
        p.root.children.push(child);
        p.images.push(ImageMeta::new("logo.png"));
        p.renumber();
        let text = write(&p, "TeXlinr test").unwrap();
        assert_eq!(read(&text).unwrap(), p);
    }

    #[test]
    fn rejects_newer_schema_and_bad_image_names() {
        assert!(read(r#"{"schemaVersion": 99, "outline": {"title": "x"}}"#).is_err());
        assert!(read(r#"{"schemaVersion": 1, "outline": {"title": "x"}, "images": [{"fileName": "../x.png"}]}"#).is_err());
    }
}
