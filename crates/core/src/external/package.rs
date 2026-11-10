//! Installer archives are treated as hostile even after checksum verification.
use crate::{Error, Result};
use std::{
    collections::BTreeSet,
    fs,
    io::{Read, Seek, Write},
    path::{Path, PathBuf},
    sync::atomic::{AtomicBool, Ordering},
};
const MAX_TOTAL: u64 = 1024 * 1024 * 1024;
const MAX_ENTRY: u64 = 256 * 1024 * 1024;
const MAX_ENTRIES: usize = 10000;

pub(super) fn safe_path(name: &str) -> Result<PathBuf> {
    let name = name.replace('\\', "/");
    let name = name.trim_start_matches("./");
    if name.starts_with('/') || name.is_empty() {
        return Err(Error::Input("Absolute/empty archive path".into()));
    }
    let mut out = PathBuf::new();
    for part in name.trim_end_matches('/').split('/') {
        let stem = part.split('.').next().unwrap_or("").to_uppercase();
        let reserved = matches!(
            stem.as_str(),
            "CON"
                | "PRN"
                | "AUX"
                | "NUL"
                | "CONIN$"
                | "CONOUT$"
                | "COM¹"
                | "COM²"
                | "COM³"
                | "LPT¹"
                | "LPT²"
                | "LPT³"
        ) || ((stem.starts_with("COM") || stem.starts_with("LPT"))
            && stem.len() == 4
            && stem.as_bytes()[3].is_ascii_digit());
        if part.is_empty()
            || part == "."
            || part == ".."
            || part.ends_with(['.', ' '])
            || reserved
            || part
                .chars()
                .any(|c| c.is_control() || "<>:\"|?*".contains(c))
        {
            return Err(Error::Input(format!("Unsafe archive path: {name}")));
        }
        out.push(part);
    }
    Ok(out)
}
fn copy_entry(
    mut input: impl Read,
    path: &Path,
    expected: u64,
    total: &mut u64,
    cancel: &AtomicBool,
) -> Result<()> {
    if expected > MAX_ENTRY || expected > MAX_TOTAL.saturating_sub(*total) {
        return Err(Error::Limit("Engine archive decompressed size".into()));
    }
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent)?;
    }
    let mut output = fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(path)?;
    let mut count = 0_u64;
    let mut b = [0_u8; 65536];
    loop {
        if cancel.load(Ordering::Acquire) {
            return Err(Error::Cancelled);
        }
        let n = input.read(&mut b)?;
        if n == 0 {
            break;
        }
        count += n as u64;
        *total += n as u64;
        if count > expected || *total > MAX_TOTAL {
            return Err(Error::Limit("Engine archive streaming size limit".into()));
        }
        output.write_all(&b[..n])?;
    }
    if count != expected {
        return Err(Error::Input("Archive entry size mismatch".into()));
    }
    Ok(())
}
pub(super) fn unpack_zip(input: impl Read + Seek, dir: &Path, cancel: &AtomicBool) -> Result<()> {
    let mut archive = zip::ZipArchive::new(input).map_err(|e| Error::Input(e.to_string()))?;
    if archive.len() > MAX_ENTRIES {
        return Err(Error::Limit("Engine archive entry count".into()));
    }
    let mut total = 0;
    let mut seen = BTreeSet::new();
    for i in 0..archive.len() {
        let mut e = archive
            .by_index(i)
            .map_err(|e| Error::Input(e.to_string()))?;
        let path = safe_path(&e.name().map_err(|e| Error::Input(e.to_string()))?)?;
        if !seen.insert(path.to_string_lossy().to_lowercase()) {
            return Err(Error::Input("Duplicate archive entry".into()));
        }
        if e.is_symlink()
            || e.unix_mode()
                .is_some_and(|m| !matches!(m & 0o170000, 0 | 0o100000 | 0o040000))
        {
            return Err(Error::Input(
                "Archive links/special files are forbidden".into(),
            ));
        }
        if e.is_dir() {
            fs::create_dir_all(dir.join(path))?;
            continue;
        }
        let size = e.size();
        if size > e.compressed_size().max(1).saturating_mul(500) {
            return Err(Error::Limit("Engine archive compression ratio".into()));
        }
        copy_entry(&mut e, &dir.join(path), size, &mut total, cancel)?;
    }
    Ok(())
}
pub(super) fn unpack_tgz(input: impl Read, dir: &Path, cancel: &AtomicBool) -> Result<()> {
    let mut archive = tar::Archive::new(flate2::read::MultiGzDecoder::new(input));
    let mut total = 0;
    let mut seen = BTreeSet::new();
    for (i, e) in archive.entries()?.enumerate() {
        if i >= MAX_ENTRIES {
            return Err(Error::Limit("Engine archive entry count".into()));
        }
        let mut e = e?;
        let name = std::str::from_utf8(&e.path_bytes())
            .map_err(|_| Error::Input("Archive path encoding".into()))?
            .to_owned();
        if matches!(name.as_str(), "." | "./") && e.header().entry_type().is_dir() {
            continue;
        }
        let path = safe_path(&name)?;
        if !seen.insert(path.to_string_lossy().to_lowercase()) {
            return Err(Error::Input("Duplicate archive entry".into()));
        }
        let kind = e.header().entry_type();
        if kind.is_dir() {
            fs::create_dir_all(dir.join(path))?;
        } else if kind.is_file() {
            let size = e.size();
            copy_entry(&mut e, &dir.join(path), size, &mut total, cancel)?;
        } else {
            return Err(Error::Input(
                "Archive links/special files are forbidden".into(),
            ));
        }
    }
    Ok(())
}
