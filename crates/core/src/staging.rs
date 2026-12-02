//! File-backed output ownership for external writers. A sidecar is locked while
//! the actual output remains writable by the engine (Windows byte-range locks).
use crate::{Conflict, Error, Result};
use std::{
    ffi::OsString,
    fs,
    path::{Path, PathBuf},
    sync::{
        Mutex,
        atomic::{AtomicBool, Ordering},
    },
};
// tempfile forwards persist paths directly to Win32 rather than using std::fs's
// extended-length conversion. Keep both its source and destination in that spelling.
pub(crate) fn publication_path(path: &Path) -> Result<PathBuf> {
    #[cfg(windows)]
    {
        // A bare file name has an empty parent, which canonicalize rejects.
        let parent = path
            .parent()
            .filter(|p| !p.as_os_str().is_empty())
            .unwrap_or(Path::new("."));
        let name = path
            .file_name()
            .ok_or_else(|| Error::Usage("Output filename".into()))?;
        Ok(fs::canonicalize(parent)?.join(name))
    }
    #[cfg(not(windows))]
    {
        Ok(path.to_path_buf())
    }
}
static PUBLICATION: Mutex<()> = Mutex::new(());
pub(crate) const SCRATCH_MARKER: &[u8] = b"Convertine scratch v1\n";

/// Private verification workspace. A typed, locked sidecar distinguishes it
/// from user folders and from regular output partials during crash recovery.
pub(crate) struct ScratchDir {
    dir: Option<tempfile::TempDir>,
    lease: fs::File,
    lease_path: PathBuf,
}
impl ScratchDir {
    pub(crate) fn new(parent: &Path) -> Result<Self> {
        use std::io::Write;
        let dir = tempfile::Builder::new()
            .prefix(crate::TEMP_PREFIX)
            .suffix(".partial")
            .tempdir_in(fs::canonicalize(parent)?)?;
        let lease_path = dir.path().with_extension("lease");
        let mut lease = fs::OpenOptions::new()
            .create_new(true)
            .read(true)
            .write(true)
            .open(&lease_path)?;
        fs2::FileExt::lock_exclusive(&lease)?;
        lease.write_all(SCRATCH_MARKER)?;
        lease.sync_all()?;
        Ok(Self {
            dir: Some(dir),
            lease,
            lease_path,
        })
    }
    pub(crate) fn path(&self) -> &Path {
        self.dir.as_ref().map_or(Path::new(""), |d| d.path())
    }
    /// Moves the workspace to its final user-visible location, then releases
    /// the ownership marker. On failure the workspace is removed on drop.
    fn rename_to(mut self, target: &Path) -> Result<()> {
        fs::rename(self.path(), target)?;
        // The directory now belongs to the user: never remove it on drop.
        if let Some(dir) = self.dir.take() {
            let _ = dir.keep();
        }
        Ok(())
    }
}
impl Drop for ScratchDir {
    fn drop(&mut self) {
        // Keep ownership locked until recursive removal completes. If removal
        // fails, leave the marker for the next stale-partial recovery pass.
        if self.dir.take().is_some_and(|d| d.close().is_err()) {
            return;
        }
        let _ = fs2::FileExt::unlock(&self.lease);
        let _ = fs::remove_file(&self.lease_path);
    }
}
pub struct FileStage {
    path: Option<tempfile::TempPath>,
    lease: fs::File,
    lease_path: PathBuf,
}
impl FileStage {
    pub fn new(dir: &Path) -> Result<Self> {
        fs::create_dir_all(dir)?;
        if fs2::available_space(dir)? < 16 * 1024 * 1024 {
            return Err(Error::Io(std::io::Error::other(
                "Insufficient free disk space",
            )));
        }
        let temp = tempfile::Builder::new()
            .prefix(crate::TEMP_PREFIX)
            .suffix(".partial")
            .tempfile_in(fs::canonicalize(dir)?)?;
        let path = temp.into_temp_path();
        let lease_path = path.with_extension("lease");
        let lease = fs::OpenOptions::new()
            .create_new(true)
            .read(true)
            .write(true)
            .open(&lease_path)?;
        fs2::FileExt::lock_exclusive(&lease)?;
        Ok(Self {
            path: Some(path),
            lease,
            lease_path,
        })
    }
    pub fn path(&self) -> &Path {
        self.path.as_deref().map_or(Path::new(""), |p| p)
    }
    pub fn publish(
        mut self,
        dest: &Path,
        policy: Conflict,
        sources: &[PathBuf],
        cancel: &AtomicBool,
    ) -> Result<(PathBuf, bool)> {
        if cancel.load(Ordering::Acquire) {
            return Err(Error::Cancelled);
        }
        fs::File::options()
            .write(true)
            .open(self.path())?
            .sync_all()?;
        let _guard = PUBLICATION
            .lock()
            .map_err(|_| Error::Io(std::io::Error::other("Publication lock")))?;
        let (target, skipped) = destination(dest, policy, sources)?;
        if skipped {
            return Ok((target, true));
        }
        let mut path = self
            .path
            .take()
            .ok_or_else(|| Error::Verification("Missing staged output".into()))?;
        let mut target = target;
        loop {
            if cancel.load(Ordering::Acquire) {
                return Err(Error::Cancelled);
            }
            let persistent = publication_path(&target)?;
            let result = if policy == Conflict::Overwrite {
                path.persist(&persistent)
            } else {
                path.persist_noclobber(&persistent)
            };
            match result {
                Ok(()) => return Ok((target, false)),
                Err(e)
                    if e.error.kind() == std::io::ErrorKind::AlreadyExists
                        && policy == Conflict::Rename =>
                {
                    path = e.path;
                    target = destination(dest, policy, sources)?.0;
                }
                Err(e) => return Err(e.error.into()),
            }
        }
    }
}
impl Drop for FileStage {
    fn drop(&mut self) {
        let _ = fs2::FileExt::unlock(&self.lease);
        let _ = fs::remove_file(&self.lease_path);
    }
}
pub fn destination(dest: &Path, policy: Conflict, sources: &[PathBuf]) -> Result<(PathBuf, bool)> {
    let sources = sources
        .iter()
        .map(fs::canonicalize)
        .collect::<std::io::Result<Vec<_>>>()?;
    let mut target = dest.to_path_buf();
    let mut n = 1;
    loop {
        let exists = target.exists();
        let source = exists && sources.contains(&fs::canonicalize(&target)?);
        if source && policy != Conflict::Rename {
            return Err(Error::Usage("Cannot overwrite the source file".into()));
        }
        if exists && policy == Conflict::Skip {
            return Ok((target, true));
        }
        if (exists && policy == Conflict::Rename) || source {
            let (mut name, ext) = split_name(
                dest.file_name()
                    .ok_or_else(|| Error::Usage("Output name".into()))?,
            );
            name.push(format!(" ({n})"));
            if let Some(ext) = ext {
                name.push(".");
                name.push(ext);
            }
            target = dest.with_file_name(name);
            n += 1;
            continue;
        }
        return Ok((target, false));
    }
}
/// Compressed TAR suffixes that form one extension (`photos.tar.gz`).
const COMPOUND: &[&str] = &["gz", "xz", "bz2", "zst", "lz", "lzma", "z"];
/// Splits a file name into stem and extension, keeping compound archive
/// extensions together so `photos.tar.gz` yields `photos` + `tar.gz`.
fn split_name(name: &std::ffi::OsStr) -> (OsString, Option<OsString>) {
    let path = Path::new(name);
    let stem = path.file_stem().unwrap_or_default();
    let ext = path.extension();
    if let (Some(ext), Some(inner)) = (ext, Path::new(stem).extension())
        && inner.eq_ignore_ascii_case("tar")
        && COMPOUND.iter().any(|c| ext.eq_ignore_ascii_case(c))
    {
        let mut compound = inner.to_os_string();
        compound.push(".");
        compound.push(ext);
        let base = Path::new(stem).file_stem().unwrap_or_default();
        return (base.to_os_string(), Some(compound));
    }
    (stem.to_os_string(), ext.map(std::ffi::OsStr::to_os_string))
}
/// Input stem used for output names; compound archive extensions are removed whole.
pub fn input_stem(input: &Path) -> Result<OsString> {
    let name = input
        .file_name()
        .ok_or_else(|| Error::Usage("Input name".into()))?;
    let stem = split_name(name).0;
    if stem.is_empty() {
        return Err(Error::Usage("Input name".into()));
    }
    Ok(stem)
}
pub fn output_name(input: &Path, extension: &str) -> Result<OsString> {
    let mut name = input_stem(input)?;
    name.push(".");
    name.push(extension);
    Ok(name)
}
pub(crate) fn publish_directory(
    temp: ScratchDir,
    dest: &Path,
    policy: Conflict,
    sources: &[PathBuf],
    cancel: &AtomicBool,
) -> Result<(PathBuf, bool)> {
    if cancel.load(Ordering::Acquire) {
        return Err(Error::Cancelled);
    }
    let _guard = PUBLICATION
        .lock()
        .map_err(|_| Error::Io(std::io::Error::other("Publication lock")))?;
    let (target, skip) = destination(dest, policy, sources)?;
    if skip {
        return Ok((target, true));
    }
    // Atomic directory overwrite cannot preserve an existing nonempty folder.
    if target.exists() {
        return Err(Error::Usage(
            "Overwriting folder outputs is unsupported; choose rename".into(),
        ));
    }
    temp.rename_to(&target)?;
    Ok((target, false))
}

pub fn path_bytes(path: &Path) -> Result<u64> {
    if path.is_file() {
        return Ok(fs::metadata(path)?.len());
    }
    let mut bytes = 0u64;
    for (index, e) in walkdir::WalkDir::new(path)
        .follow_links(false)
        .into_iter()
        .enumerate()
    {
        if index > 100000 {
            return Err(Error::Limit("Output folder entry count".into()));
        }
        let e = e.map_err(|e| Error::Io(std::io::Error::other(e)))?;
        if e.file_type().is_file() {
            bytes = bytes.saturating_add(fs::metadata(e.path())?.len());
        }
    }
    Ok(bytes)
}

/// Normalize filesystem stem edges and bound UTF-8 bytes while retaining a collision-resistant suffix.
pub fn sanitize_output_stem(input: &str) -> Result<String> {
    use sha2::{Digest, Sha256};
    let mut stem = input.trim_end_matches([' ', '.']).to_owned();
    if stem.is_empty() {
        stem = "_".into();
    }
    if stem.len() > 240 {
        let mut end = 227;
        while !stem.is_char_boundary(end) {
            end -= 1;
        }
        let hash = format!("{:x}", Sha256::digest(input.as_bytes()));
        stem = format!(
            "{}-{}",
            stem[..end].trim_end_matches([' ', '.']),
            &hash[..12]
        );
    }
    if crate::archive::safe_path(&stem)?.components().count() != 1 {
        return Err(Error::Usage("Output filename".into()));
    }
    Ok(stem)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn folder_outputs_stage_in_recoverable_scratch_and_release_the_lease() {
        let root = tempfile::tempdir().unwrap();
        let scratch = ScratchDir::new(root.path()).unwrap();
        let name = scratch
            .path()
            .file_name()
            .unwrap()
            .to_str()
            .unwrap()
            .to_owned();
        // The exact layout crash recovery owns: prefix, 6 characters, .partial.
        let middle = name
            .strip_prefix(crate::TEMP_PREFIX)
            .and_then(|s| s.strip_suffix(".partial"))
            .unwrap();
        assert_eq!(middle.len(), 6, "{name}");
        let lease = scratch.path().with_extension("lease");
        let competing = fs::OpenOptions::new()
            .read(true)
            .write(true)
            .open(&lease)
            .unwrap();
        assert!(fs2::FileExt::try_lock_exclusive(&competing).is_err());
        drop(competing);
        fs::write(scratch.path().join("page-0001.pdf"), b"x").unwrap();
        let (target, skipped) = publish_directory(
            scratch,
            &root.path().join("pages"),
            Conflict::Rename,
            &[],
            &AtomicBool::new(false),
        )
        .unwrap();
        assert!(!skipped);
        assert_eq!(fs::read(target.join("page-0001.pdf")).unwrap(), b"x");
        assert!(!lease.exists());
        let leftovers = fs::read_dir(root.path())
            .unwrap()
            .map(|e| e.unwrap().file_name())
            .collect::<Vec<_>>();
        assert_eq!(leftovers, vec![std::ffi::OsString::from("pages")]);
    }

    #[test]
    fn compound_archive_extensions_stay_whole_in_names_and_renames() {
        for (input, ext, expected) in [
            ("photos.tar.gz", "zip", "photos.zip"),
            ("photos.TAR.XZ", "extracted", "photos.extracted"),
            ("backup.tar.gz", "tar", "backup.tar"),
            ("report.v2.png", "webp", "report.v2.webp"),
            ("notes.tar", "zip", "notes.zip"),
            ("data.gz", "zip", "data.zip"),
        ] {
            assert_eq!(output_name(Path::new(input), ext).unwrap(), expected);
        }
        let root = tempfile::tempdir().unwrap();
        let dest = root.path().join("photos.tar.gz");
        fs::write(&dest, b"a").unwrap();
        fs::write(root.path().join("photos (1).tar.gz"), b"b").unwrap();
        let (target, skipped) = destination(&dest, Conflict::Rename, &[]).unwrap();
        assert!(!skipped);
        assert_eq!(target.file_name().unwrap(), "photos (2).tar.gz");
        let plain = root.path().join("clip.mp4");
        fs::write(&plain, b"c").unwrap();
        let (target, _) = destination(&plain, Conflict::Rename, &[]).unwrap();
        assert_eq!(target.file_name().unwrap(), "clip (1).mp4");
    }

    #[test]
    fn bare_output_name_publishes_in_current_directory() {
        let path = publication_path(Path::new("combined.pdf")).expect("bare file name");
        assert!(path.is_absolute(), "{path:?}");
        assert_eq!(path.file_name(), Some(std::ffi::OsStr::new("combined.pdf")));
    }
}
