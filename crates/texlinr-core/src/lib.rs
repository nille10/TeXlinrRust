//! Domänenlogik von TeXlinr.
//!
//! Dieser Crate enthält bewusst keine Abhängigkeit zu Tauri oder einer Oberfläche, damit die
//! gesamte Geschäftslogik (Projektmodell, LaTeX-Erzeugung, Dateiformate) mit `cargo test`
//! geprüft werden kann. Die Module werden in Phase D schrittweise aus der Java-Version
//! migriert (siehe `docs/migration-analysis/MIGRATION_PLAN.md`).

pub mod error;
pub mod filesystem;

pub use error::{CoreError, CoreResult};
