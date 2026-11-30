//! Datenmodell eines TeXlinr-Projekts (aus den Java-Paketen `model`, `model.columns`,
//! `model.source` und `model.image`).

pub mod columns;
pub mod formalities;
pub mod images;
pub mod outline;
pub mod project;
pub mod sources;

pub use columns::{Column, ColumnId, ColumnType, ColumnValue};
pub use formalities::{LatexExportMode, LatexMetadata, LatexSettings, PageBreakMode};
pub use images::{ImageMeta, ImagePlacement};
pub use outline::{NodeId, OutlineNode, MAX_LEVEL};
pub use project::Project;
pub use sources::{SourceEntry, SourceField, SourceType};
