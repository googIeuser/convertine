use super::{ArchiveLimits, guard::Guard};
use crate::{Error, Format, Result};
use std::{
    fs,
    io::{Read, Seek, SeekFrom},
    path::Path,
    sync::atomic::AtomicBool,
};
fn err(e: impl ToString) -> Error {
    Error::Input(e.to_string())
}
/// RFC 1952 specifies ISO 8859-1 for FNAME, but many tools write UTF-8 bytes.
/// Only the final path segment is kept; the caller validates the result.
fn gzip_name(bytes: &[u8]) -> String {
    let name = std::str::from_utf8(bytes)
        .map(str::to_owned)
        .unwrap_or_else(|_| bytes.iter().map(|&b| char::from(b)).collect());
    name.rsplit(['/', '\\'])
        .next()
        .unwrap_or_default()
        .to_owned()
}
pub fn detect(path: &Path) -> Result<Format> {
    let mut f = fs::File::open(path)?;
    let mut b = [0u8; 512];
    let n = f.read(&mut b)?;
    let b = &b[..n];
    if b.starts_with(b"PK\x03\x04") || b.starts_with(b"PK\x05\x06") {
        return Ok(Format::Zip);
    }
    if b.starts_with(b"7z\xbc\xaf\x27\x1c") {
        return Ok(Format::SevenZ);
    }
    if b.starts_with(&[0x1f, 0x8b]) {
        f.seek(SeekFrom::Start(0))?;
        let mut decoder = flate2::read::MultiGzDecoder::new(f);
        let mut header = [0u8; 512];
        let n = decoder.read(&mut header)?;
        return Ok(if n >= 262 && &header[257..262] == b"ustar" {
            Format::Tgz
        } else {
            Format::Gz
        });
    }
    if b.starts_with(b"\xfd7zXZ\0") {
        return Ok(Format::Txz);
    }
    if b.len() >= 262 && &b[257..262] == b"ustar" {
        return Ok(Format::Tar);
    }
    Err(Error::Unsupported("Archive signature".into()))
}
struct Bounded<'a, R> {
    input: R,
    left: u64,
    cancel: &'a AtomicBool,
}
impl<R: Read> Read for Bounded<'_, R> {
    fn read(&mut self, buf: &mut [u8]) -> std::io::Result<usize> {
        if self.cancel.load(std::sync::atomic::Ordering::Acquire) {
            return Err(std::io::Error::other("Cancelled"));
        }
        let n = self.input.read(buf)?;
        self.left = self
            .left
            .checked_sub(n as u64)
            .ok_or_else(|| std::io::Error::other("Archive expanded stream limit"))?;
        Ok(n)
    }
}
fn tar(input: impl Read, dir: &Path, guard: &mut Guard<'_>) -> Result<()> {
    let cap = guard
        .limits
        .max_total
        .saturating_add((guard.limits.max_entries as u64).saturating_mul(4096));
    let mut archive = tar::Archive::new(Bounded {
        input,
        left: cap,
        cancel: guard.cancel,
    });
    let mut long_name = None;
    let mut pax_path = None;
    let mut global_path = None;
    let mut pax_link = None;
    // Raw iteration avoids allocating unbounded GNU/PAX extension payloads in tar.
    for entry in archive.entries()?.raw(true) {
        let mut entry = entry?;
        let kind = entry.header().entry_type();
        if kind.is_gnu_longname() {
            if entry.size() > 4096 {
                return Err(Error::Limit("TAR long name".into()));
            }
            let mut name = String::new();
            entry.read_to_string(&mut name)?;
            long_name = Some(name.trim_end_matches('\0').to_owned());
            continue;
        }
        if kind.is_gnu_longlink() {
            if entry.size() > 4096 {
                return Err(Error::Limit("TAR long link".into()));
            }
            let mut ignored = Vec::new();
            entry.by_ref().take(4097).read_to_end(&mut ignored)?;
            continue;
        }
        if kind.is_pax_local_extensions() || kind.is_pax_global_extensions() {
            if entry.size() > 65536 {
                return Err(Error::Limit("PAX header 64 KiB".into()));
            }
            let mut bytes = Vec::new();
            entry.by_ref().take(65537).read_to_end(&mut bytes)?;
            for record in tar::PaxExtensions::new(&bytes) {
                let record = record?;
                let key = record.key().map_err(err)?;
                let value = record.value().map_err(err)?;
                if value.len() > 4096 {
                    return Err(Error::Limit("PAX path".into()));
                }
                match key {
                    "path" => {
                        super::safe_path(value)?;
                        if kind.is_pax_global_extensions() {
                            global_path = Some(value.to_owned());
                        } else {
                            pax_path = Some(value.to_owned());
                        }
                    }
                    "linkpath" => {
                        pax_link = Some(value.to_owned());
                    }
                    "size" => {
                        return Err(Error::Unsupported("PAX size override unsupported".into()));
                    }
                    _ => {}
                }
            }
            continue;
        }
        let gnu = long_name.take();
        let name = if let Some(name) = pax_path.take().or_else(|| global_path.clone()).or(gnu) {
            name
        } else {
            std::str::from_utf8(&entry.path_bytes())
                .map_err(err)?
                .to_owned()
        };
        let path = dir.join(guard.entry(&name)?);
        let _link = pax_link.take();
        if kind.is_dir() {
            fs::create_dir_all(path)?;
        } else if kind.is_file() {
            let size = entry.size();
            guard.copy(&mut entry, &path, Some(size))?;
        } else {
            guard
                .warnings
                .push(format!("Skipped link/special entry: {name}"));
        }
    }
    // Consume the footer as well, so GZIP/XZ checksums are actually checked.
    std::io::copy(&mut archive.into_inner(), &mut std::io::sink())?;
    Ok(())
}
pub(super) fn unpack(
    input: &Path,
    dir: &Path,
    limits: &ArchiveLimits,
    cancel: &AtomicBool,
) -> Result<Vec<String>> {
    let size = fs::metadata(input)?.len();
    if size > limits.max_input {
        return Err(Error::Limit("Archive input size".into()));
    }
    let format = detect(input)?;
    let file = fs::File::open(input)?;
    let mut guard = Guard::new(limits, cancel, size);
    match format {
        Format::Zip => {
            let mut zip = zip::ZipArchive::new(file).map_err(err)?;
            if zip.len() > limits.max_entries {
                return Err(Error::Limit("ZIP entry count".into()));
            }
            for i in 0..zip.len() {
                let mut entry = zip.by_index(i).map_err(err)?;
                let name = entry.name().map_err(err)?.into_owned();
                let path = dir.join(guard.entry(&name)?);
                let mode = entry.unix_mode().unwrap_or(0) & 0o170000;
                if entry.is_symlink() || !matches!(mode, 0 | 0o100000 | 0o040000) {
                    guard
                        .warnings
                        .push(format!("Skipped link/special entry: {name}"));
                    continue;
                }
                if entry.is_dir() {
                    fs::create_dir_all(path)?;
                    continue;
                }
                let expected = entry.size();
                if super::ratio_exceeded(expected, entry.compressed_size(), limits.max_ratio) {
                    return Err(Error::Limit("ZIP entry compression ratio".into()));
                }
                guard.copy(&mut entry, &path, Some(expected))?;
            }
        }
        Format::Tar => tar(file, dir, &mut guard)?,
        Format::Tgz => tar(flate2::read::MultiGzDecoder::new(file), dir, &mut guard)?,
        Format::Txz => tar(
            lzma_rust2::XzReader::new_mem_limit(file, false, 256 * 1024),
            dir,
            &mut guard,
        )?,
        Format::Gz => {
            let decoder = flate2::read::MultiGzDecoder::new(file);
            // The stored name is only a hint: an unusable one falls back to
            // the input stem instead of failing the whole extraction.
            let filename = decoder
                .header()
                .and_then(|h| h.filename())
                .map(gzip_name)
                .filter(|n| super::safe_path(n).is_ok_and(|p| p.components().count() == 1))
                .unwrap_or_else(|| {
                    input
                        .file_stem()
                        .unwrap_or_default()
                        .to_string_lossy()
                        .into_owned()
                });
            let path = dir.join(guard.entry(&filename)?);
            guard.copy(decoder, &path, None)?;
        }
        Format::SevenZ => {
            let mut reader = sevenz_rust2::ArchiveReader::new_with_memory_limit(
                file,
                sevenz_rust2::Password::empty(),
                256 * 1024,
            )
            .map_err(err)?;
            reader.set_thread_count(1);
            if reader.archive().files.len() > limits.max_entries {
                return Err(Error::Limit("7Z entry count".into()));
            }
            let mut declared = 0u64;
            for entry in &reader.archive().files {
                declared = declared
                    .checked_add(entry.size())
                    .ok_or_else(|| Error::Limit("7Z size".into()))?;
                if entry.size() > limits.max_entry
                    || declared > limits.max_total
                    || super::ratio_exceeded(declared, size, limits.max_ratio)
                {
                    return Err(Error::Limit("7Z declared size/ratio".into()));
                }
            }
            let mut failure = None;
            reader
                .for_each_entries(|entry, stream| {
                    let result = (|| -> Result<()> {
                        let name = entry.name();
                        let path = dir.join(guard.entry(name)?);
                        let attrs = entry.windows_attributes();
                        let kind = (attrs >> 16) & 0o170000;
                        if attrs & 0x400 != 0
                            || !matches!(kind, 0 | 0o100000 | 0o040000)
                            || entry.is_anti_item()
                        {
                            guard
                                .warnings
                                .push(format!("Skipped link/special entry: {name}"));
                            return Ok(());
                        }
                        if entry.is_directory() {
                            fs::create_dir_all(path)?;
                        } else {
                            guard.copy(stream, &path, Some(entry.size()))?;
                        }
                        Ok(())
                    })();
                    if let Err(e) = result {
                        failure = Some(e);
                        return Ok(false);
                    }
                    Ok(true)
                })
                .map_err(err)?;
            if let Some(e) = failure {
                return Err(e);
            }
        }
        _ => return Err(Error::Unsupported("Archive".into())),
    }
    Ok(guard.warnings)
}
