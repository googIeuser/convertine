use super::ArchiveLimits;
use crate::{Error, Result};
use sha2::{Digest, Sha256};
use std::{
    collections::BTreeSet,
    fs,
    io::{Read, Write},
    path::{Path, PathBuf},
    sync::atomic::{AtomicBool, Ordering},
};
pub fn safe_path(name: &str) -> Result<PathBuf> {
    let name = name.replace('\\', "/");
    let name = name.trim_start_matches("./").trim_end_matches('/');
    if name.is_empty() || name.starts_with('/') || name.len() > 4096 {
        return Err(Error::Input("Unsafe archive path".into()));
    }
    let mut result = PathBuf::new();
    for part in name.split('/') {
        let base = part
            .split('.')
            .next()
            .unwrap_or("")
            .trim_end_matches(' ')
            .to_uppercase();
        let reserved = matches!(
            base.as_str(),
            "CON" | "PRN" | "AUX" | "NUL" | "CONIN$" | "CONOUT$"
        ) || ["COM", "LPT"].iter().any(|p| {
            base.strip_prefix(p).is_some_and(|n| {
                matches!(
                    n,
                    "0" | "1" | "2" | "3" | "4" | "5" | "6" | "7" | "8" | "9" | "¹" | "²" | "³"
                )
            })
        });
        if part.is_empty()
            || matches!(part, "." | "..")
            || part.ends_with(['.', ' '])
            || reserved
            || part
                .chars()
                .any(|c| c.is_control() || "<>:\"|?*".contains(c))
        {
            return Err(Error::Input(format!("Unsafe archive path: {name}")));
        }
        result.push(part);
    }
    Ok(result)
}
pub(super) struct Guard<'a> {
    pub limits: &'a ArchiveLimits,
    pub cancel: &'a AtomicBool,
    compressed: u64,
    total: u64,
    count: usize,
    seen: BTreeSet<String>,
    pub warnings: Vec<String>,
}
impl<'a> Guard<'a> {
    pub fn new(limits: &'a ArchiveLimits, cancel: &'a AtomicBool, compressed: u64) -> Self {
        Self {
            limits,
            cancel,
            compressed,
            total: 0,
            count: 0,
            seen: BTreeSet::new(),
            warnings: Vec::new(),
        }
    }
    pub fn entry(&mut self, name: &str) -> Result<PathBuf> {
        if self.cancel.load(Ordering::Acquire) {
            return Err(Error::Cancelled);
        }
        self.count += 1;
        if self.count > self.limits.max_entries {
            return Err(Error::Limit("Archive entry count".into()));
        }
        let p = safe_path(name)?;
        if !self.seen.insert(p.to_string_lossy().to_lowercase()) {
            return Err(Error::Input("Archive duplicate/case collision".into()));
        }
        Ok(p)
    }
    pub fn copy(
        &mut self,
        mut reader: impl Read,
        path: &Path,
        expected: Option<u64>,
    ) -> Result<()> {
        if expected.is_some_and(|n| {
            n > self.limits.max_entry || n > self.limits.max_total.saturating_sub(self.total)
        }) {
            return Err(Error::Limit("Archive declared size".into()));
        }
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent)?;
        }
        let mut output = fs::OpenOptions::new()
            .create_new(true)
            .write(true)
            .open(path)?;
        let parent = path.parent().unwrap_or(Path::new("."));
        if fs2::available_space(parent)? < expected.unwrap_or(0).saturating_add(16 * 1024 * 1024) {
            return Err(Error::Io(std::io::Error::other("Archive disk space")));
        }
        let mut next_space_check = 64 * 1024 * 1024;
        let mut size = 0;
        let mut hash = Sha256::new();
        let mut buf = [0u8; 65536];
        loop {
            if self.cancel.load(Ordering::Acquire) {
                return Err(Error::Cancelled);
            }
            let n = reader.read(&mut buf)?;
            if n == 0 {
                break;
            }
            size += n as u64;
            self.total += n as u64;
            if size > self.limits.max_entry
                || self.total > self.limits.max_total
                || super::ratio_exceeded(self.total, self.compressed, self.limits.max_ratio)
                || expected.is_some_and(|e| size > e)
            {
                return Err(Error::Limit("Archive streaming size/ratio".into()));
            }
            if size >= next_space_check
                && fs2::available_space(parent)? < n as u64 + 16 * 1024 * 1024
            {
                return Err(Error::Io(std::io::Error::other("Archive disk space")));
            }
            if size >= next_space_check {
                next_space_check = size + 64 * 1024 * 1024;
            }
            output.write_all(&buf[..n])?;
            hash.update(&buf[..n]);
        }
        if expected.is_some_and(|e| e != size) {
            return Err(Error::Input("Archive truncated entry".into()));
        }
        output.flush()?;
        output.sync_all()?;
        drop(output);
        let mut reopened = fs::File::open(path)?;
        let mut actual = Sha256::new();
        loop {
            if self.cancel.load(Ordering::Acquire) {
                return Err(Error::Cancelled);
            }
            let n = reopened.read(&mut buf)?;
            if n == 0 {
                break;
            }
            actual.update(&buf[..n]);
        }
        if hash.finalize() != actual.finalize() {
            return Err(Error::Verification(
                "Extracted file SHA-256 equality".into(),
            ));
        }
        Ok(())
    }
}
