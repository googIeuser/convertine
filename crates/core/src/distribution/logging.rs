use std::{
    io::{self, Write},
    path::{Path, PathBuf},
    sync::{Arc, Mutex},
};
#[derive(Clone)]
pub struct RollingLog(Arc<Mutex<Inner>>);
struct Inner {
    path: PathBuf,
    file: std::fs::File,
    bytes: u64,
    limit: u64,
}
impl RollingLog {
    pub fn new(dir: &Path, limit: u64) -> io::Result<Self> {
        std::fs::create_dir_all(dir)?;
        let path = dir.join("convertine.log");
        let file = std::fs::OpenOptions::new()
            .create(true)
            .append(true)
            .open(&path)?;
        let bytes = file.metadata()?.len();
        Ok(Self(Arc::new(Mutex::new(Inner {
            path,
            file,
            bytes,
            limit,
        }))))
    }
}
impl Write for RollingLog {
    fn write(&mut self, buf: &[u8]) -> io::Result<usize> {
        let mut inner = self.0.lock().map_err(|_| io::Error::other("Log lock"))?;
        if inner.bytes.saturating_add(buf.len() as u64) > inner.limit {
            inner.file.flush()?;
            for n in (1..=3).rev() {
                let src = if n == 1 {
                    inner.path.clone()
                } else {
                    inner.path.with_extension(format!("log.{}", n - 1))
                };
                let dst = inner.path.with_extension(format!("log.{n}"));
                if src.exists() {
                    std::fs::copy(src, dst)?;
                }
            }
            inner.file = std::fs::OpenOptions::new()
                .write(true)
                .truncate(true)
                .open(&inner.path)?;
            inner.bytes = 0;
        }
        let max = (inner.limit as usize).min(buf.len());
        let written = inner.file.write(&buf[..max])?;
        inner.bytes += written as u64;
        Ok(written)
    }
    fn flush(&mut self) -> io::Result<()> {
        self.0
            .lock()
            .map_err(|_| io::Error::other("Log lock"))?
            .file
            .flush()
    }
}
