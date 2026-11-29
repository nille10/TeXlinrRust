//! LaTeX- und BibTeX-Erzeugung (Java: `LATEXParser`, `FigureReferenceExpander`,
//! `CitationExpander`, `BibtexWriter`). Die Ausgabe ist byte-gleich zur Java-Version.

pub mod bibtex;
pub mod cite;
pub mod escape;
pub mod figures;
pub mod generator;

pub use generator::{generate, GeneratedDocument, BIB_FILE};
