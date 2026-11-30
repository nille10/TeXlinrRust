//! Kompilieren von `main.tex` (Java: `service.LatexCompiler`).
//!
//! Gleiche Abläufe wie in Java: latexmk, sonst pdflatex → bibtex/biber → pdflatex → pdflatex.
//! Hat sich die Präambel geändert, werden die Hilfsdateien vorher gelöscht; schlägt ein Build
//! fehl, folgt ein zweiter Versuch mit sauberem Ordner.

use std::fs;
use std::path::{Path, PathBuf};
use std::sync::atomic::AtomicBool;
use std::sync::{Arc, Mutex};
use std::time::Duration;

use serde::Serialize;

use super::detect::TexInstallation;
use super::process::{run_streaming, RunOptions};

/// Zeitlimit je Programmaufruf (wie in Java).
pub const TIMEOUT: Duration = Duration::from_secs(180);

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct BuildResult {
    pub success: bool,
    pub pdf: Option<PathBuf>,
    /// Höchstens 15 Fehlerzeilen aus dem Log.
    pub errors: Vec<String>,
    pub log: String,
    /// Keine TeX-Installation gefunden (die Oberfläche zeigt dann die Installationshilfe).
    pub no_tex: bool,
}

struct Log(Arc<Mutex<String>>);

impl Log {
    fn push(&self, s: &str) {
        self.0.lock().unwrap().push_str(s);
    }
    fn text(&self) -> String {
        self.0.lock().unwrap().clone()
    }
}

/// Kompiliert `tex_file` im eigenen Ordner.
pub fn compile(
    tex_file: &Path,
    tex: &TexInstallation,
    cancel: Option<Arc<AtomicBool>>,
) -> BuildResult {
    let dir = tex_file.parent().map(Path::to_path_buf).unwrap_or_default();
    let name = tex_file
        .file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_default();
    let base = name.strip_suffix(".tex").unwrap_or(&name).to_string();
    let pdf = dir.join(format!("{base}.pdf"));
    let marker = dir.join(format!("{base}.texlinr-preamble"));
    let log = Log(Arc::new(Mutex::new(String::new())));
    let opts = RunOptions {
        timeout: TIMEOUT,
        cwd: Some(dir.clone()),
        path_prefix: tex.child_path.clone(),
        cancel,
    };

    let failed = |log: &Log, msg: String| BuildResult {
        success: false,
        pdf: None,
        errors: vec![msg],
        log: log.text(),
        no_tex: false,
    };

    let preamble = match fs::read_to_string(tex_file) {
        Ok(text) => match text.find("\\begin{document}") {
            Some(i) => text[..i].to_string(),
            None => text,
        },
        Err(e) => return failed(&log, format!("TeX konnte nicht gestartet werden: {e}")),
    };
    let mut cleaned = false;
    if fs::read_to_string(&marker).ok().as_deref() != Some(preamble.as_str()) {
        remove_auxiliary_files(&dir, &base, &log, "Vorlage geändert");
        cleaned = true;
    }
    let Some(mut ok) = build(&dir, &name, &base, tex, &opts, &log) else {
        return BuildResult {
            success: false,
            pdf: None,
            errors: vec![
                "Keine TeX-Installation gefunden (weder latexmk noch pdflatex). Bitte TeX Live, MiKTeX oder MacTeX installieren und prüfen, ob das Programm im PATH liegt.".into(),
            ],
            log: String::new(),
            no_tex: true,
        };
    };
    if !(ok && pdf.exists()) && !cleaned {
        remove_auxiliary_files(&dir, &base, &log, "Build fehlgeschlagen, neuer Versuch");
        ok = build(&dir, &name, &base, tex, &opts, &log).unwrap_or(false);
    }
    let success = ok && pdf.exists();
    if success {
        let _ = fs::write(&marker, &preamble);
    } else {
        let _ = fs::remove_file(&marker);
    }
    let text = log.text();
    BuildResult {
        success,
        pdf: success.then_some(pdf),
        errors: extract_errors(&text),
        log: text,
        no_tex: false,
    }
}

fn build(
    dir: &Path,
    name: &str,
    base: &str,
    tex: &TexInstallation,
    opts: &RunOptions,
    log: &Log,
) -> Option<bool> {
    if tex.latexmk.works {
        let exe = tex.latexmk.path.clone()?;
        let args = latexmk_args(tex, name);
        let args: Vec<&str> = args.iter().map(String::as_str).collect();
        return Some(run(&exe, &args, opts, log) == Some(0));
    }
    if tex.pdflatex.works {
        log.push("[latexmk nicht gefunden, verwende pdflatex]\n");
        return Some(run_manually(dir, name, base, tex, opts, log));
    }
    None
}

const LATEX_OPTIONS: [&str; 4] = [
    "-interaction=nonstopmode",
    "-halt-on-error",
    "-file-line-error",
    "-synctex=1",
];

/// MiKTeX installiert fehlende Pakete mit `--enable-installer` ohne Rückfrage nach (sofern das
/// in MiKTeX nicht verboten ist). Ohne die Option erschiene ein Dialog oder der Build bräche ab.
fn is_miktex(tex: &TexInstallation) -> bool {
    tex.distribution == "MiKTeX"
}

fn pdflatex_args(tex: &TexInstallation, name: &str) -> Vec<String> {
    let mut args: Vec<String> = Vec::new();
    if is_miktex(tex) {
        args.push("--enable-installer".into());
    }
    args.extend(LATEX_OPTIONS.iter().map(|s| s.to_string()));
    args.push(name.into());
    args
}

fn latexmk_args(tex: &TexInstallation, name: &str) -> Vec<String> {
    let mut args = vec!["-pdf".to_string()];
    if is_miktex(tex) {
        // latexmk ruft pdflatex selbst auf; `%O` sind die Optionen unten, `%S` die Datei.
        args.push("-pdflatex=pdflatex --enable-installer %O %S".into());
    }
    args.extend(LATEX_OPTIONS.iter().map(|s| s.to_string()));
    args.push(name.into());
    args
}

fn run_manually(
    dir: &Path,
    name: &str,
    base: &str,
    tex: &TexInstallation,
    opts: &RunOptions,
    log: &Log,
) -> bool {
    let Some(pdflatex) = tex.pdflatex.path.clone() else {
        return false;
    };
    let latex = pdflatex_args(tex, name);
    let latex: Vec<&str> = latex.iter().map(String::as_str).collect();
    if run(&pdflatex, &latex, opts, log) != Some(0) {
        return false;
    }
    let aux = dir.join(format!("{base}.aux"));
    if dir.join(format!("{base}.bcf")).exists() && tex.biber.works {
        if let Some(biber) = &tex.biber.path {
            run(biber, &[base], opts, log);
        }
    } else if aux.exists()
        && fs::read(&aux)
            .map(|b| b.windows(8).any(|w| w == b"\\bibdata"))
            .unwrap_or(false)
        && tex.bibtex.works
    {
        if let Some(bibtex) = &tex.bibtex.path {
            run(bibtex, &[base], opts, log);
        }
    }
    run(&pdflatex, &latex, opts, log) == Some(0) && run(&pdflatex, &latex, opts, log) == Some(0)
}

fn run(exe: &Path, args: &[&str], opts: &RunOptions, log: &Log) -> Option<i32> {
    let program = exe
        .file_stem()
        .map(|s| s.to_string_lossy().into_owned())
        .unwrap_or_default();
    log.push(&format!("$ {} {}\n", program, args.join(" ")));
    let sink = log.0.clone();
    let result = run_streaming(exe, args, opts, move |line| {
        let mut l = sink.lock().unwrap();
        l.push_str(line);
        l.push('\n');
    });
    match result {
        Ok(out) if out.timed_out => {
            log.push(&format!(
                "\n[Abbruch: Zeitlimit von {} s überschritten]\n",
                TIMEOUT.as_secs()
            ));
            None
        }
        Ok(out) if out.cancelled => {
            log.push("\n[Abgebrochen]\n");
            None
        }
        Ok(out) => out.status,
        Err(e) => {
            log.push(&format!("[{program} konnte nicht gestartet werden: {e}]\n"));
            None
        }
    }
}

fn remove_auxiliary_files(dir: &Path, base: &str, log: &Log, reason: &str) {
    const ENDINGS: [&str; 15] = [
        ".aux",
        ".toc",
        ".out",
        ".lof",
        ".lot",
        ".log",
        ".fls",
        ".fdb_latexmk",
        ".synctex.gz",
        ".bbl",
        ".blg",
        ".bcf",
        ".run.xml",
        ".pdf",
        ".xdv",
    ];
    log.push(&format!("[Hilfsdateien werden gelöscht: {reason}]\n"));
    for ending in ENDINGS {
        let _ = fs::remove_file(dir.join(format!("{base}{ending}")));
    }
}

/// Fehlerzeilen: beginnen mit `!` oder haben die Form `datei.tex:12: …` (höchstens 15).
pub fn extract_errors(log: &str) -> Vec<String> {
    let mut found: Vec<String> = Vec::new();
    for line in crate::java::split_linebreaks(log) {
        let t = crate::java::trim(line);
        if (t.starts_with('!') || is_file_line_error(t)) && !found.iter().any(|f| f == t) {
            found.push(t.to_string());
            if found.len() >= 15 {
                break;
            }
        }
    }
    found
}

/// `^.*\.(tex|sty|cls|bib|bbl):\d+:.*`
fn is_file_line_error(line: &str) -> bool {
    for ext in [".tex:", ".sty:", ".cls:", ".bib:", ".bbl:"] {
        let mut from = 0;
        while let Some(pos) = line[from..].find(ext) {
            let after = &line[from + pos + ext.len()..];
            let digits = after.chars().take_while(|c| c.is_ascii_digit()).count();
            if digits > 0 && after[digits..].starts_with(':') {
                return true;
            }
            from += pos + 1;
        }
    }
    false
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn extracts_errors_like_java() {
        let log = "a\n! Undefined control sequence.\n./main.tex:12: Missing $ inserted.\n! Undefined control sequence.\nx.tex: kein\n";
        assert_eq!(
            extract_errors(log),
            vec![
                "! Undefined control sequence.".to_string(),
                "./main.tex:12: Missing $ inserted.".to_string()
            ]
        );
    }

    #[test]
    fn miktex_installs_missing_packages() {
        let mut tex = TexInstallation {
            distribution: "TeX Live".into(),
            ..Default::default()
        };
        assert_eq!(
            pdflatex_args(&tex, "main.tex"),
            [
                "-interaction=nonstopmode",
                "-halt-on-error",
                "-file-line-error",
                "-synctex=1",
                "main.tex"
            ]
        );
        assert_eq!(latexmk_args(&tex, "main.tex")[0], "-pdf");
        assert_eq!(latexmk_args(&tex, "main.tex").len(), 6);

        tex.distribution = "MiKTeX".into();
        assert_eq!(pdflatex_args(&tex, "main.tex")[0], "--enable-installer");
        assert_eq!(pdflatex_args(&tex, "main.tex").len(), 6);
        assert_eq!(
            latexmk_args(&tex, "main.tex")[..2],
            ["-pdf", "-pdflatex=pdflatex --enable-installer %O %S"]
        );
    }

    #[test]
    fn reports_missing_tex() {
        let dir = tempfile::tempdir().unwrap();
        let tex = dir.path().join("main.tex");
        std::fs::write(
            &tex,
            "\\documentclass{article}\\begin{document}x\\end{document}",
        )
        .unwrap();
        let r = compile(&tex, &TexInstallation::default(), None);
        assert!(r.no_tex && !r.success);
    }
}
