use super::{ArchiveLimits, guard::safe_path, read::unpack};
use crate::{Conflict, Error, Format, Result, staging};
use sha2::{Digest, Sha256};
use std::{
    collections::BTreeMap,
    fs,
    io::{Read, Write},
    path::{Path, PathBuf},
    sync::atomic::{AtomicBool, Ordering},
};
type Inventory = BTreeMap<PathBuf, (bool, u64, String)>;
fn inventory(source: &Path, limits: &ArchiveLimits, cancel: &AtomicBool) -> Result<Inventory> {
    let mut map = BTreeMap::new();
    let mut total = 0;
    for entry in walkdir::WalkDir::new(source)
        .min_depth(1)
        .follow_links(false)
        .sort_by_file_name()
    {
        if cancel.load(Ordering::Acquire) {
            return Err(Error::Cancelled);
        }
        let entry = entry.map_err(|e| Error::Input(e.to_string()))?;
        if entry.file_type().is_symlink()
            || !(entry.file_type().is_file() || entry.file_type().is_dir())
        {
            return Err(Error::Unsupported(
                "Folder links/special files are not archived".into(),
            ));
        }
        let rel = entry
            .path()
            .strip_prefix(source)
            .map_err(|e| Error::Input(e.to_string()))?;
        let name = rel
            .to_str()
            .ok_or_else(|| Error::Input("Archive path UTF-8".into()))?;
        let rel = safe_path(name)?;
        let size = if entry.file_type().is_file() {
            fs::metadata(entry.path())?.len()
        } else {
            0
        };
        total += size;
        if size > limits.max_entry || total > limits.max_total || map.len() >= limits.max_entries {
            return Err(Error::Limit("Folder archive limits".into()));
        }
        let mut hash = Sha256::new();
        if entry.file_type().is_file() {
            let mut file = fs::File::open(entry.path())?;
            let mut buf = [0u8; 65536];
            loop {
                if cancel.load(Ordering::Acquire) {
                    return Err(Error::Cancelled);
                }
                let n = file.read(&mut buf)?;
                if n == 0 {
                    break;
                }
                hash.update(&buf[..n]);
            }
        }
        map.insert(
            rel,
            (
                entry.file_type().is_dir(),
                size,
                format!("{:x}", hash.finalize()),
            ),
        );
    }
    Ok(map)
}
struct Cancellable<'a, R> {
    r: R,
    c: &'a AtomicBool,
}
impl<R: Read> Read for Cancellable<'_, R> {
    fn read(&mut self, b: &mut [u8]) -> std::io::Result<usize> {
        if self.c.load(Ordering::Acquire) {
            return Err(std::io::Error::other("Cancelled"));
        }
        self.r.read(b)
    }
}
fn tar<W: Write>(output: W, root: &Path, files: &Inventory, cancel: &AtomicBool) -> Result<W> {
    tar_inner(output, root, files, cancel).map_err(|e| {
        if cancel.load(Ordering::Acquire) {
            Error::Cancelled
        } else {
            e
        }
    })
}
fn tar_inner<W: Write>(
    output: W,
    root: &Path,
    files: &Inventory,
    cancel: &AtomicBool,
) -> Result<W> {
    let mut writer = tar::Builder::new(output);
    for (rel, (is_dir, size, _)) in files {
        let mut h = tar::Header::new_gnu();
        h.set_size(*size);
        h.set_mode(if *is_dir { 0o755 } else { 0o644 });
        h.set_entry_type(if *is_dir {
            tar::EntryType::Directory
        } else {
            tar::EntryType::Regular
        });
        h.set_cksum();
        if *is_dir {
            writer.append_data(&mut h, rel, std::io::empty())?;
        } else {
            writer.append_data(
                &mut h,
                rel,
                Cancellable {
                    r: fs::File::open(root.join(rel))?,
                    c: cancel,
                },
            )?;
        }
    }
    writer.into_inner().map_err(Into::into)
}
pub(super) fn pack_policy(
    source: &Path,
    dest: &Path,
    to: Format,
    limits: &ArchiveLimits,
    cancel: &AtomicBool,
    policy: Conflict,
) -> Result<(PathBuf, bool)> {
    if cancel.load(Ordering::Acquire) {
        return Err(Error::Cancelled);
    }
    let parent = dest
        .parent()
        .filter(|p| !p.as_os_str().is_empty())
        .unwrap_or(Path::new("."));
    fs::create_dir_all(parent)?;
    if source.is_dir() && fs::canonicalize(parent)?.starts_with(fs::canonicalize(source)?) {
        return Err(Error::Usage(
            "Archive output must be outside the input folder".into(),
        ));
    }
    let stage = staging::FileStage::new(parent)?;
    if to == Format::Gz {
        if !source.is_file() || fs::metadata(source)?.len() > limits.max_entry {
            return Err(Error::Usage("GZIP needs one bounded file".into()));
        }
        let mut encoder = flate2::GzBuilder::new()
            .filename(
                source
                    .file_name()
                    .unwrap_or_default()
                    .to_string_lossy()
                    .as_bytes(),
            )
            .write(
                fs::File::create(stage.path())?,
                flate2::Compression::default(),
            );
        std::io::copy(
            &mut Cancellable {
                r: fs::File::open(source)?,
                c: cancel,
            },
            &mut encoder,
        )?;
        encoder.finish()?;
        let verify = staging::ScratchDir::new(parent)?;
        unpack(
            stage.path(),
            verify.path(),
            &ArchiveLimits {
                max_ratio: u64::MAX,
                ..limits.clone()
            },
            cancel,
        )?;
        let mut a = fs::File::open(source)?;
        let mut b = fs::File::open(
            fs::read_dir(verify.path())?
                .next()
                .ok_or_else(|| Error::Verification("GZIP byte equality".into()))??
                .path(),
        )?;
        let mut ba = [0u8; 65536];
        let mut bb = [0u8; 65536];
        loop {
            let na = a.read(&mut ba)?;
            let nb = b.read(&mut bb)?;
            if na != nb || ba[..na] != bb[..nb] {
                return Err(Error::Verification("GZIP byte equality".into()));
            }
            if na == 0 {
                break;
            }
        }
    } else {
        if !source.is_dir() {
            return Err(Error::Usage("Archive packing needs a folder".into()));
        }
        let files = inventory(source, limits, cancel)?;
        let file = fs::File::create(stage.path())?;
        match to {
            Format::Zip => {
                let mut w = zip::ZipWriter::new(file);
                for (rel, (dir, _, _)) in &files {
                    let name = rel.to_string_lossy().replace('\\', "/");
                    let opts = zip::write::SimpleFileOptions::default()
                        .compression_method(zip::CompressionMethod::Deflated);
                    if *dir {
                        w.add_directory(name, opts)
                            .map_err(|e| Error::Input(e.to_string()))?;
                    } else {
                        w.start_file(name, opts)
                            .map_err(|e| Error::Input(e.to_string()))?;
                        std::io::copy(
                            &mut Cancellable {
                                r: fs::File::open(source.join(rel))?,
                                c: cancel,
                            },
                            &mut w,
                        )?;
                    }
                }
                w.finish().map_err(|e| Error::Input(e.to_string()))?;
            }
            Format::SevenZ => {
                let mut w = sevenz_rust2::ArchiveWriter::new(file)
                    .map_err(|e| Error::Input(e.to_string()))?;
                for (rel, (dir, _, _)) in &files {
                    let name = rel.to_string_lossy().replace('\\', "/");
                    let entry = if *dir {
                        sevenz_rust2::ArchiveEntry::new_directory(&name)
                    } else {
                        sevenz_rust2::ArchiveEntry::new_file(&name)
                    };
                    let input = if *dir {
                        None
                    } else {
                        Some(Cancellable {
                            r: fs::File::open(source.join(rel))?,
                            c: cancel,
                        })
                    };
                    w.push_archive_entry(entry, input)
                        .map_err(|e| Error::Input(e.to_string()))?;
                }
                w.finish()?;
            }
            Format::Tar => {
                tar(file, source, &files, cancel)?;
            }
            Format::Tgz => {
                tar(
                    flate2::write::GzEncoder::new(file, flate2::Compression::default()),
                    source,
                    &files,
                    cancel,
                )?
                .finish()?;
            }
            Format::Txz => {
                tar(
                    lzma_rust2::XzWriter::new(file, lzma_rust2::XzOptions::with_preset(3))?,
                    source,
                    &files,
                    cancel,
                )?
                .finish()?;
            }
            _ => return Err(Error::Unsupported("Archive target".into())),
        }
        let verify = staging::ScratchDir::new(parent)?;
        unpack(
            stage.path(),
            verify.path(),
            &ArchiveLimits {
                max_ratio: u64::MAX,
                ..limits.clone()
            },
            cancel,
        )?;
        if inventory(verify.path(), limits, cancel)? != files {
            return Err(Error::Verification("Archive names/bytes SHA-256".into()));
        }
    }
    stage.publish(dest, policy, &[source.into()], cancel)
}

pub fn pack(
    source: &Path,
    dest: &Path,
    to: Format,
    limits: &ArchiveLimits,
    cancel: &AtomicBool,
) -> Result<PathBuf> {
    let result = pack_policy(source, dest, to, limits, cancel, Conflict::Rename).map(|v| v.0);
    if cancel.load(Ordering::Acquire) {
        Err(Error::Cancelled)
    } else {
        result
    }
}

#[cfg(test)]
mod cancel_regression {
    use super::*;
    struct CancelWriter<'a>(&'a AtomicBool);
    impl Write for CancelWriter<'_> {
        fn write(&mut self, b: &[u8]) -> std::io::Result<usize> {
            self.0.store(true, Ordering::Release);
            Ok(b.len())
        }
        fn flush(&mut self) -> std::io::Result<()> {
            Ok(())
        }
    }
    #[test]
    fn tar_cancellation_during_copy_is_not_io_error() {
        let d = tempfile::tempdir().unwrap();
        fs::write(d.path().join("x"), "content").unwrap();
        let cancel = AtomicBool::new(false);
        let files = inventory(d.path(), &ArchiveLimits::default(), &cancel).unwrap();
        assert!(matches!(
            tar(CancelWriter(&cancel), d.path(), &files, &cancel),
            Err(Error::Cancelled)
        ));
    }
}
