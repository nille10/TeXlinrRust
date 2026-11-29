//! Domänenlogik von TeXlinr.
//!
//! Dieser Crate enthält bewusst keine Abhängigkeit zu Tauri oder einer Oberfläche, damit die
//! gesamte Geschäftslogik (Projektmodell, LaTeX-Erzeugung, Dateiformate) mit `cargo test`
//! geprüft werden kann. Grundlage ist die Java-Version (siehe `docs/migration-analysis/`).

pub mod error;
pub mod export;
pub mod filesystem;
pub mod formats;
pub mod images;
pub mod java;
pub mod latex;
pub mod model;
pub mod outline_ops;
pub mod pdf;
pub mod project_dir;
pub mod search;
pub mod sources_ops;

pub use error::{CoreError, CoreResult};
