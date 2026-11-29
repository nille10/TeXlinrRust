//! Logging mit `tracing`: täglich rotierende Datei im Log-Ordner der App, im Debug-Build
//! zusätzlich auf der Konsole. Filter über `TEXLINR_LOG` (z. B. `TEXLINR_LOG=debug`).

use std::path::Path;

use tracing_appender::non_blocking::WorkerGuard;
use tracing_subscriber::{fmt, prelude::*, EnvFilter};

/// Initialisiert das Logging. Der zurückgegebene Guard muss bis zum Programmende leben,
/// sonst gehen gepufferte Zeilen verloren.
pub fn init(log_dir: &Path) -> Option<WorkerGuard> {
    let filter = EnvFilter::try_from_env("TEXLINR_LOG").unwrap_or_else(|_| EnvFilter::new("info"));

    let (file_layer, guard) = match std::fs::create_dir_all(log_dir) {
        Ok(()) => {
            let appender = tracing_appender::rolling::daily(log_dir, "texlinr.log");
            let (writer, guard) = tracing_appender::non_blocking(appender);
            (
                Some(fmt::layer().with_ansi(false).with_writer(writer)),
                Some(guard),
            )
        }
        Err(_) => (None, None),
    };
    let console_layer = cfg!(debug_assertions).then(fmt::layer);

    let _ = tracing_subscriber::registry()
        .with(filter)
        .with(file_layer)
        .with(console_layer)
        .try_init();
    guard
}
