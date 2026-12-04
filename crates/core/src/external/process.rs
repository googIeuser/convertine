use crate::{Error, Result};
use std::{
    ffi::OsString,
    io::Read,
    path::PathBuf,
    process::{Command, Stdio},
    sync::atomic::{AtomicBool, Ordering},
    time::{Duration, Instant},
};

#[derive(Debug, Clone)]
pub struct ProcessSpec {
    pub program: PathBuf,
    pub args: Vec<OsString>,
    /// Appended verbatim after `args` (Windows only), for programs such as
    /// msiexec that parse `PROPERTY="value"` themselves.
    pub raw_args: Vec<OsString>,
    pub env: Vec<(OsString, OsString)>,
    pub timeout: Duration,
    /// Combined stdout + stderr hard bound; readers discard excess while the job is killed.
    pub output_limit: usize,
    pub watch: Option<OutputWatch>,
}
#[derive(Debug, Clone)]
pub struct OutputWatch {
    pub path: PathBuf,
    pub max_bytes: u64,
    pub max_files: usize,
}
impl OutputWatch {
    fn check(&self) -> Result<()> {
        let mut bytes = 0u64;
        let mut files = 0;
        if self.path.is_dir() {
            for e in walkdir::WalkDir::new(&self.path).follow_links(false) {
                let e = e.map_err(|e| Error::Io(std::io::Error::other(e)))?;
                if e.file_type().is_file() {
                    files += 1;
                    bytes = bytes.saturating_add(
                        e.metadata()
                            .map_err(|e| Error::Io(std::io::Error::other(e)))?
                            .len(),
                    );
                    if files > self.max_files || bytes > self.max_bytes {
                        break;
                    }
                }
            }
        } else if let Ok(m) = std::fs::metadata(&self.path) {
            files = 1;
            bytes = m.len();
        }
        if bytes > self.max_bytes || files > self.max_files {
            return Err(Error::Limit("Engine file output quota".into()));
        }
        let dir = if self.path.is_dir() {
            self.path.as_path()
        } else {
            self.path
                .parent()
                .ok_or_else(|| Error::Usage("Output parent".into()))?
        };
        if fs2::available_space(dir)? < 4 * 1024 * 1024 {
            return Err(Error::Io(std::io::Error::other("Disk space exhausted")));
        }
        Ok(())
    }
}
impl ProcessSpec {
    pub fn new(program: PathBuf) -> Self {
        Self {
            program,
            args: vec![],
            raw_args: vec![],
            env: vec![],
            timeout: Duration::from_secs(300),
            output_limit: 2 * 1024 * 1024,
            watch: None,
        }
    }
}
#[derive(Debug)]
pub struct ProcessOutput {
    pub stdout: Vec<u8>,
    pub stderr: Vec<u8>,
}

pub fn run_process(
    spec: &ProcessSpec,
    cancel: &AtomicBool,
    stdout_chunk: &(dyn Fn(&[u8]) + Sync),
) -> Result<ProcessOutput> {
    let working_dir = spec
        .program
        .parent()
        .ok_or_else(|| Error::Usage("Engine parent directory".into()))?;
    run_process_in(spec, working_dir, cancel, stdout_chunk)
}

pub(crate) fn run_process_in(
    spec: &ProcessSpec,
    working_dir: &std::path::Path,
    cancel: &AtomicBool,
    stdout_chunk: &(dyn Fn(&[u8]) + Sync),
) -> Result<ProcessOutput> {
    if cancel.load(Ordering::Acquire) {
        return Err(Error::Cancelled);
    }
    if spec.timeout.is_zero() || !(1024..=32 * 1024 * 1024).contains(&spec.output_limit) {
        return Err(Error::Usage("Engine timeout/output limit invalid".into()));
    }
    if !spec.program.is_absolute() {
        return Err(Error::Usage(
            "Engine executable must have an absolute path".into(),
        ));
    }
    if !working_dir.is_absolute() {
        return Err(Error::Usage("Engine parent directory".into()));
    }
    let mut cmd = Command::new(&spec.program);
    cmd.current_dir(working_dir);
    cmd.args(&spec.args)
        .envs(spec.env.iter().cloned())
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        for arg in &spec.raw_args {
            cmd.raw_arg(arg);
        }
    }
    #[cfg(windows)]
    let job = super::windows::ProcessJob::new(&mut cmd)?;
    #[cfg(not(windows))]
    return Err(Error::Unsupported(
        "External process isolation currently requires Windows Job Objects".into(),
    ));
    #[cfg(windows)]
    {
        let mut child = cmd.spawn()?;
        if let Err(e) = job.attach(&child) {
            let _ = child.kill();
            let _ = child.wait();
            return Err(e.into());
        }
        let start = Instant::now();
        let mut job = Some(job);
        let stdout = child
            .stdout
            .take()
            .ok_or_else(|| Error::Io(std::io::Error::other("Engine stdout unavailable")))?;
        let stderr = child
            .stderr
            .take()
            .ok_or_else(|| Error::Io(std::io::Error::other("Engine stderr unavailable")))?;
        let count = std::sync::atomic::AtomicUsize::new(0);
        let exceeded = AtomicBool::new(false);
        std::thread::scope(|scope| {
            let capture = |mut pipe: Box<dyn Read + Send>,
                           observer: &(dyn Fn(&[u8]) + Sync)|
             -> std::io::Result<Vec<u8>> {
                let mut output = Vec::new();
                let mut b = [0_u8; 8192];
                loop {
                    let n = pipe.read(&mut b)?;
                    if n == 0 {
                        break;
                    }
                    let old = count.fetch_add(n, Ordering::Relaxed);
                    let keep = n.min(spec.output_limit.saturating_sub(old));
                    output.extend_from_slice(&b[..keep]);
                    if keep < n {
                        exceeded.store(true, Ordering::Release);
                    } else {
                        observer(&b[..n]);
                    }
                }
                Ok(output)
            };
            let out = std::thread::Builder::new()
                .name("engine-stdout".into())
                .spawn_scoped(scope, move || capture(Box::new(stdout), stdout_chunk))?;
            let err = match std::thread::Builder::new()
                .name("engine-stderr".into())
                .spawn_scoped(scope, move || capture(Box::new(stderr), &|_| {}))
            {
                Ok(h) => h,
                Err(e) => {
                    drop(job.take());
                    let _ = child.wait();
                    return Err(e.into());
                }
            };
            let mut failure = None;
            let mut last_watch = Instant::now() - Duration::from_secs(1);
            let status = loop {
                if cancel.load(Ordering::Acquire) {
                    failure = Some(Error::Cancelled);
                    break None;
                }
                if exceeded.load(Ordering::Acquire) {
                    failure = Some(Error::Limit("Engine output exceeded capture limit".into()));
                    break None;
                }
                if start.elapsed() >= spec.timeout {
                    failure = Some(Error::Limit(format!(
                        "Engine timed out after {:.1}s",
                        spec.timeout.as_secs_f64()
                    )));
                    break None;
                }
                if last_watch.elapsed() >= Duration::from_millis(250) {
                    last_watch = Instant::now();
                    if let Some(watch) = &spec.watch
                        && let Err(e) = watch.check()
                    {
                        failure = Some(e);
                        break None;
                    }
                }
                match child.try_wait() {
                    Ok(Some(s)) => break Some(s),
                    Ok(None) => {}
                    Err(e) => {
                        failure = Some(e.into());
                        break None;
                    }
                }
                std::thread::sleep(Duration::from_millis(15));
            };
            // Closing the Job Object kills descendants even if the parent already exited.
            drop(job.take());
            if status.is_none() {
                let _ = child.wait();
            }
            let stdout = out
                .join()
                .map_err(|_| Error::Input("Engine stdout reader failed".into()))??;
            let stderr = err
                .join()
                .map_err(|_| Error::Input("Engine stderr reader failed".into()))??;
            if let Some(e) = failure {
                return Err(e);
            }
            if exceeded.load(Ordering::Acquire) {
                return Err(Error::Limit("Engine output exceeded capture limit".into()));
            }
            if !status.is_some_and(|s| s.success()) {
                return Err(Error::Input(format!(
                    "{} ({}): {}",
                    spec.program.to_string_lossy().replace(r"\\?\", ""),
                    status.map_or_else(|| "no exit status".into(), |s| s.to_string()),
                    String::from_utf8_lossy(&stderr[stderr.len().saturating_sub(4096)..])
                        .replace(r"\\?\", "")
                )));
            }
            Ok(ProcessOutput { stdout, stderr })
        })
    }
}
