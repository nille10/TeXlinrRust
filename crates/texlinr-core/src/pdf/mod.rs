//! PDF-Erzeugung mit der installierten TeX-Distribution (ADR-002; Java: `LatexCompiler`).

pub mod compiler;
pub mod detect;
mod process;
pub mod synctex;

pub use compiler::{compile, BuildResult};
pub use detect::{detect, TexInstallation, ToolStatus};
pub use synctex::{PdfLocation, SyncTex};
