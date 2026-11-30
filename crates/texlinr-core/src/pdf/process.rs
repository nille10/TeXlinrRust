//! Externe Programme starten: ohne Shell, ohne Konsolenfenster (Windows), Ausgabe von
//! stdout und stderr zusammengeführt, Zeitlimit mit Beenden des ganzen Prozessbaums.

use std::io::{BufRead, BufReader};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

#[derive(Clone)]
pub struct RunOptions {
    pub timeout: Duration,
    pub cwd: Option<PathBuf>,
    /// Ordner, die dem PATH des Kindprozesses vorangestellt werden.
    pub path_prefix: Vec<PathBuf>,
    pub cancel: Option<Arc<AtomicBool>>,
}

impl Default for RunOptions {
    fn default() -> Self {
        RunOptions {
            timeout: Duration::from_secs(180),
            cwd: None,
            path_prefix: Vec::new(),
            cancel: None,
        }
    }
}

pub struct RunOutput {
    /// Exit-Code; `None` bei Zeitüberschreitung oder Abbruch.
    pub status: Option<i32>,
    pub output: String,
    pub timed_out: bool,
    pub cancelled: bool,
}

/// Startet `program` mit `args` und liefert die zusammengeführte Ausgabe.
pub fn run_capture(program: &Path, args: &[&str], opts: &RunOptions) -> std::io::Result<RunOutput> {
    let log = Arc::new(Mutex::new(String::new()));
    let result = run_streaming(program, args, opts, {
        let log = log.clone();
        move |line| {
            let mut l = log.lock().unwrap();
            l.push_str(line);
            l.push('\n');
        }
    })?;
    let output = log.lock().unwrap().clone();
    Ok(RunOutput { output, ..result })
}

/// Wie [`run_capture`], ruft aber `on_line` für jede Ausgabezeile auf.
pub fn run_streaming(
    program: &Path,
    args: &[&str],
    opts: &RunOptions,
    on_line: impl FnMut(&str) + Send + 'static,
) -> std::io::Result<RunOutput> {
    let (reader, writer) = std::io::pipe()?;
    let mut cmd = Command::new(program);
    cmd.args(args)
        .stdin(Stdio::null())
        .stdout(writer.try_clone()?)
        .stderr(writer);
    if let Some(cwd) = &opts.cwd {
        cmd.current_dir(cwd);
    }
    if !opts.path_prefix.is_empty() {
        let mut paths = opts.path_prefix.clone();
        if let Some(p) = std::env::var_os("PATH") {
            paths.extend(std::env::split_paths(&p));
        }
        if let Ok(joined) = std::env::join_paths(paths) {
            cmd.env("PATH", joined);
        }
    }
    platform::prepare(&mut cmd);
    let mut child = cmd.spawn()?;
    // Die Schreibenden Enden gehören jetzt nur noch dem Kindprozess.
    drop(cmd);
    let guard = platform::Tree::attach(&child);

    let mut on_line = on_line;
    let reader_thread = std::thread::spawn(move || {
        let mut r = BufReader::new(reader);
        let mut buf = Vec::new();
        while let Ok(n) = r.read_until(b'\n', &mut buf) {
            if n == 0 {
                break;
            }
            let line = String::from_utf8_lossy(&buf);
            on_line(line.trim_end_matches(['\n', '\r']));
            buf.clear();
        }
    });

    let start = Instant::now();
    let (status, timed_out, cancelled) = loop {
        if let Some(s) = child.try_wait()? {
            break (s.code(), false, false);
        }
        let cancelled = opts
            .cancel
            .as_ref()
            .is_some_and(|c| c.load(Ordering::Relaxed));
        if cancelled || start.elapsed() >= opts.timeout {
            guard.kill(&mut child);
            let _ = child.wait();
            break (None, !cancelled, cancelled);
        }
        std::thread::sleep(Duration::from_millis(20));
    };
    // Wie in Java höchstens 2 s auf restliche Ausgabe warten.
    let deadline = Instant::now() + Duration::from_secs(2);
    while !reader_thread.is_finished() && Instant::now() < deadline {
        std::thread::sleep(Duration::from_millis(10));
    }
    if reader_thread.is_finished() {
        let _ = reader_thread.join();
    }
    Ok(RunOutput {
        status,
        output: String::new(),
        timed_out,
        cancelled,
    })
}

#[cfg(unix)]
mod platform {
    use std::os::unix::process::CommandExt;
    use std::process::{Child, Command};

    pub fn prepare(cmd: &mut Command) {
        // Eigene Prozessgruppe, damit beim Abbruch auch perl/pdflatex beendet werden.
        cmd.process_group(0);
    }

    pub struct Tree {
        pgid: i32,
    }

    impl Tree {
        pub fn attach(child: &Child) -> Self {
            Tree {
                pgid: child.id() as i32,
            }
        }

        pub fn kill(&self, child: &mut Child) {
            // SAFETY: killpg mit der eigenen Prozessgruppe des Kindes.
            unsafe {
                libc::killpg(self.pgid, libc::SIGKILL);
            }
            let _ = child.kill();
        }
    }
}

#[cfg(windows)]
mod platform {
    use std::os::windows::io::AsRawHandle;
    use std::os::windows::process::CommandExt;
    use std::process::{Child, Command};

    use windows_sys::Win32::Foundation::{CloseHandle, HANDLE};
    use windows_sys::Win32::System::JobObjects::{
        AssignProcessToJobObject, CreateJobObjectW, JobObjectExtendedLimitInformation,
        SetInformationJobObject, TerminateJobObject, JOBOBJECT_EXTENDED_LIMIT_INFORMATION,
        JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE,
    };

    const CREATE_NO_WINDOW: u32 = 0x0800_0000;

    pub fn prepare(cmd: &mut Command) {
        cmd.creation_flags(CREATE_NO_WINDOW);
    }

    /// Job Object: beim Zeitlimit wird der ganze Baum (latexmk → perl → pdflatex) beendet.
    pub struct Tree {
        job: HANDLE,
    }

    // SAFETY: Das Handle wird nur über die Methoden dieses Typs verwendet.
    unsafe impl Send for Tree {}

    impl Tree {
        pub fn attach(child: &Child) -> Self {
            // SAFETY: Win32-Aufrufe mit gültigen Handles; Fehler führen zu einem leeren Job.
            unsafe {
                let job = CreateJobObjectW(std::ptr::null(), std::ptr::null());
                if !job.is_null() {
                    let mut info: JOBOBJECT_EXTENDED_LIMIT_INFORMATION = std::mem::zeroed();
                    info.BasicLimitInformation.LimitFlags = JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE;
                    SetInformationJobObject(
                        job,
                        JobObjectExtendedLimitInformation,
                        &info as *const _ as *const _,
                        std::mem::size_of::<JOBOBJECT_EXTENDED_LIMIT_INFORMATION>() as u32,
                    );
                    AssignProcessToJobObject(job, child.as_raw_handle() as HANDLE);
                }
                Tree { job }
            }
        }

        pub fn kill(&self, child: &mut Child) {
            if !self.job.is_null() {
                // SAFETY: gültiges Job-Handle.
                unsafe {
                    TerminateJobObject(self.job, 1);
                }
            }
            let _ = child.kill();
        }
    }

    impl Drop for Tree {
        fn drop(&mut self) {
            if !self.job.is_null() {
                // SAFETY: Handle gehört diesem Objekt.
                unsafe {
                    CloseHandle(self.job);
                }
            }
        }
    }
}

#[cfg(all(test, unix))]
mod tests {
    use super::*;

    #[test]
    fn merges_output_and_times_out() {
        let opts = RunOptions {
            timeout: Duration::from_secs(5),
            ..Default::default()
        };
        let out = run_capture(
            Path::new("/bin/sh"),
            &["-c", "echo a; echo b 1>&2; exit 3"],
            &opts,
        )
        .unwrap();
        assert_eq!(out.status, Some(3));
        assert_eq!(out.output, "a\nb\n");
        let opts = RunOptions {
            timeout: Duration::from_millis(300),
            ..Default::default()
        };
        let start = Instant::now();
        let out = run_capture(Path::new("/bin/sh"), &["-c", "sleep 30 & sleep 30"], &opts).unwrap();
        assert!(out.timed_out);
        assert!(start.elapsed() < Duration::from_secs(5));
    }
}
