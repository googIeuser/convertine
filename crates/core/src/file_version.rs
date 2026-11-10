use crate::{Error, Result};
use serde::{Deserialize, Serialize};
use std::path::Path;
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct FileVersion {
    pub size: u64,
    pub modified: String,
}
impl FileVersion {
    pub fn read(path: &Path) -> Result<Option<Self>> {
        let m = match std::fs::metadata(path) {
            Ok(m) => m,
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(None),
            Err(e) => return Err(e.into()),
        };
        let t = m
            .modified()?
            .duration_since(std::time::UNIX_EPOCH)
            .map_err(|e| Error::Input(e.to_string()))?
            .as_nanos()
            .to_string();
        Ok(Some(Self {
            size: m.len(),
            modified: t,
        }))
    }
    pub fn key(&self) -> String {
        format!("{}:{}", self.size, self.modified)
    }
}
pub(crate) fn path_key(path: &Path) -> Result<String> {
    Ok(std::fs::canonicalize(path)
        .or_else(|_| std::path::absolute(path))?
        .to_string_lossy()
        .to_lowercase())
}

pub(crate) fn is_database_file(path: &Path, db: &Path) -> bool {
    if path.parent().and_then(|p| std::fs::canonicalize(p).ok())
        != db.parent().and_then(|p| std::fs::canonicalize(p).ok())
    {
        return false;
    }
    let name = path.file_name().unwrap_or_default().to_string_lossy();
    let base = db.file_name().unwrap_or_default().to_string_lossy();
    name == base
        || name == format!("{base}-wal")
        || name == format!("{base}-shm")
        || path == db.with_extension("lock")
}
