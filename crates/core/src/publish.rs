use crate::{
    Conflict, Conversion, Error, Format, JxlMode, LOSSLESS_NOTICE, Options, Registry, Request,
    ResourceLimits, Result, detect, engines, jxl,
};
use serde::Serialize;
use std::{
    fs,
    io::{Read, Write},
    path::{Path, PathBuf},
    sync::{
        Mutex,
        atomic::{AtomicBool, Ordering},
    },
};
static PUBLISH_LOCK: Mutex<()> = Mutex::new(());
pub const STALE_PARTIAL_AGE: std::time::Duration = std::time::Duration::from_secs(10 * 60);
pub(crate) fn clean_stale_partials(
    dir: &Path,
    protected: &dyn Fn(&Path) -> Result<bool>,
) -> Result<bool> {
    let entries = match fs::read_dir(dir) {
        Ok(v) => v,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(false),
        Err(e) => return Err(e.into()),
    };
    let mut deferred = false;
    for entry in entries {
        let entry = entry?;
        let filename = entry.file_name();
        let Some(name) = filename.to_str() else {
            continue;
        };
        let owned = name
            .strip_prefix(crate::TEMP_PREFIX)
            .and_then(|s| s.strip_suffix(".partial"))
            .is_some_and(|s| s.len() == 6 && s.bytes().all(|b| b.is_ascii_alphanumeric()));
        if owned && entry.file_type()?.is_dir() {
            deferred |= clean_scratch_directory(&entry.path(), protected)?;
        } else if owned && entry.file_type()?.is_file() && !protected(&entry.path())? {
            let sidecar = entry.path().with_extension("lease");
            let _lease = if sidecar.exists() {
                let f = match fs::OpenOptions::new().read(true).write(true).open(&sidecar) {
                    Ok(f) => f,
                    Err(_) => {
                        deferred = true;
                        continue;
                    }
                };
                if fs2::FileExt::try_lock_exclusive(&f).is_err() {
                    deferred = true;
                    continue;
                }
                Some(f)
            } else {
                None
            };
            let file = match fs::OpenOptions::new()
                .read(true)
                .write(true)
                .open(entry.path())
            {
                Ok(f) => f,
                Err(_) => {
                    deferred = true;
                    continue;
                }
            };
            if !file
                .metadata()?
                .modified()?
                .elapsed()
                .is_ok_and(|age| age >= STALE_PARTIAL_AGE)
            {
                deferred = true;
                continue;
            }
            if fs2::FileExt::try_lock_exclusive(&file).is_err() {
                deferred = true;
                continue;
            }
            fs::remove_file(entry.path())?;
            if sidecar.exists() {
                let _ = fs::remove_file(sidecar);
            }
        }
    }
    Ok(deferred)
}

fn clean_scratch_directory(path: &Path, protected: &dyn Fn(&Path) -> Result<bool>) -> Result<bool> {
    let sidecar = path.with_extension("lease");
    // Neither a matching folder name alone nor an ordinary file-stage lease
    // establishes recursive-deletion ownership. Never follow a sidecar link.
    if !fs::symlink_metadata(&sidecar).is_ok_and(|m| m.file_type().is_file()) {
        return Ok(false);
    }
    let mut lease = match fs::OpenOptions::new().read(true).write(true).open(&sidecar) {
        Ok(f) => f,
        Err(_) => return Ok(true),
    };
    if fs2::FileExt::try_lock_exclusive(&lease).is_err() {
        return Ok(true);
    }
    let mut marker = [0; crate::staging::SCRATCH_MARKER.len()];
    if lease.metadata()?.len() != marker.len() as u64
        || lease.read_exact(&mut marker).is_err()
        || marker != crate::staging::SCRATCH_MARKER
    {
        return Ok(false);
    }
    if !lease
        .metadata()?
        .modified()?
        .elapsed()
        .is_ok_and(|age| age >= STALE_PARTIAL_AGE)
    {
        return Ok(true);
    }
    // Retain even an owned workspace if a user later selected one of its
    // descendants as an input. Keep traversal bounded and do not follow links.
    for (index, entry) in walkdir::WalkDir::new(path)
        .follow_links(false)
        .into_iter()
        .enumerate()
    {
        let entry = entry.map_err(|e| Error::Io(std::io::Error::other(e)))?;
        if index >= 100000 || protected(entry.path())? {
            return Ok(true);
        }
    }
    fs::remove_dir_all(path)?;
    let _ = fs::remove_file(sidecar);
    Ok(false)
}
fn cancelled(c: &AtomicBool) -> Result<()> {
    if c.load(Ordering::Acquire) {
        Err(Error::Cancelled)
    } else {
        Ok(())
    }
}
pub fn convert(req: &Request, cancel: &AtomicBool) -> Result<Conversion> {
    convert_with_budget(req, cancel, crate::system_thread_budget(), 1)
}
pub fn convert_with_budget(
    req: &Request,
    cancel: &AtomicBool,
    budget: &crate::ThreadBudget,
    workers: usize,
) -> Result<Conversion> {
    convert_with_progress(req, cancel, budget, workers, &|_| {})
}
pub fn convert_with_progress(
    req: &Request,
    cancel: &AtomicBool,
    budget: &crate::ThreadBudget,
    workers: usize,
    progress: &(dyn Fn(u8) + Sync),
) -> Result<Conversion> {
    let mut result = convert_inner(req, cancel, budget, workers, progress).map_err(|e| {
        if cancel.load(Ordering::Acquire) {
            Error::Cancelled
        } else {
            e
        }
    })?;
    if result.skipped {
        result.output_bytes = crate::staging::path_bytes(&result.output)?;
        result.lossless = false;
        result.message =
            "Existing output skipped; conversion was not published and existing output was not verified".into();
    }
    Ok(result)
}
fn convert_inner(
    req: &Request,
    cancel: &AtomicBool,
    budget: &crate::ThreadBudget,
    workers: usize,
    progress: &(dyn Fn(u8) + Sync),
) -> Result<Conversion> {
    if req.to.is_archive() || req.to == Format::Extract {
        return crate::archive::convert_request(req, cancel);
    }
    let first = req
        .inputs
        .first()
        .and_then(|p| detect::inspect_cancellable(p, cancel).ok());
    if first.as_ref().is_some_and(|i| {
        i.format.is_document()
            || (i.format == Format::Xlsx
                && (req.to == Format::Pdf || crate::documents::PAGE_IMAGES.contains(&req.to)))
            || (i.format == Format::Pdf && req.to == Format::Docx)
    }) {
        return crate::documents::convert_request(req, cancel);
    }
    if req.to.is_data() {
        return crate::data::convert_request(req, cancel);
    }
    if let Some(info) = &first
        && (crate::specialty::photo_pair(info.format, req.to)
            || crate::specialty::cad_pair(info.format, req.to))
    {
        let _lease = budget.acquire(workers, cancel)?;
        return crate::specialty::convert(req, info.format, cancel);
    }
    if req.options.pdf.action.is_some() {
        return crate::pdf::convert_native_progress(req, cancel, progress);
    }
    if first.is_some_and(|i| i.format == Format::Pdf) {
        return if req.to == Format::Pdf {
            crate::pdf::convert_native_progress(req, cancel, progress)
        } else {
            crate::pdf::convert_render_request(req, cancel)
        };
    }
    if req.to.is_media() {
        return crate::media::convert_media(req, cancel, budget, workers, progress);
    }
    let _lease = budget.acquire(workers, cancel)?;
    cancelled(cancel)?;
    req.options.validate()?;
    if req.inputs.is_empty() || req.inputs.len() > 1000 {
        return Err(Error::Usage("Select 1–1000 inputs".into()));
    }
    if req.inputs.len() > 1 && req.to != Format::Pdf {
        return Err(Error::Usage("Merging is available only for PDF".into()));
    }
    let limits = ResourceLimits::current()?;
    let registry = Registry::default();
    let mut sources = Vec::new();
    let mut total = 0;
    let mut decoded_bytes = 0u64;
    let mut route = Vec::new();
    let mut reconstruction = false;
    for p in &req.inputs {
        cancelled(cancel)?;
        let info = detect::inspect_with_limits(p, &limits)?;
        let path = registry.path(info.format, req.to)?;
        if req.inputs.len() > 1 && (path.len() != 1 || !path[0].multipage) {
            return Err(Error::Unsupported("PDF merge: choose PNG/JPEG".into()));
        }
        reconstruction = req.to == Format::Jxl
            && info.format == Format::Jpeg
            && req.options.jxl_mode == JxlMode::Reconstruction;
        decoded_bytes = decoded_bytes
            .checked_add(limits.estimate(info.width, info.height, 4, info.bits)?)
            .ok_or_else(|| Error::Limit("Total decoded size".into()))?;
        if decoded_bytes > limits.decoded_bytes {
            return Err(Error::Limit(
                "Total decoded job data exceeds the memory budget".into(),
            ));
        }
        total += info.bytes;
        if total > detect::MAX_BYTES {
            return Err(Error::Limit("Total input limit is 512 MiB".into()));
        }
        sources.push(detect::read_limited(p)?);
        route = path;
    }
    fs::create_dir_all(&req.output_dir)?;
    if fs2::available_space(&req.output_dir)? < total.saturating_mul(2).max(16 * 1024 * 1024) {
        return Err(Error::Io(std::io::Error::other(
            "Insufficient free disk space",
        )));
    }
    let base = req.output_dir.join(req.output_name(req.to.extension())?);
    let stem = base
        .file_stem()
        .ok_or_else(|| Error::Usage("Output name".into()))?
        .to_os_string();
    let mut stage = sources;
    let mut lossless = true;
    for edge in route {
        cancelled(cancel)?;
        if req.options.lossless && edge.target == Format::Jpeg && edge.source != Format::Jxl {
            return Err(Error::Unsupported("JPEG encoding is lossy".into()));
        }
        let (b, step_lossless, cached) =
            engines::run(edge.engine_id, &stage, edge.target, &req.options)?;
        if req.options.lossless && edge.target == Format::Jpeg && !step_lossless {
            return Err(Error::Unsupported(
                "JPEG reconstruction unavailable; re-encoding with --lossless refused".into(),
            ));
        }
        crate::profile::timed("verify.total", || {
            engines::verify(
                &b,
                &stage,
                edge.target,
                step_lossless,
                &req.options,
                cached.as_ref(),
            )
        })?;
        lossless &= step_lossless;
        stage = vec![b];
    }
    let data = stage
        .first()
        .ok_or_else(|| Error::Verification("No output".into()))?;
    if fs2::available_space(&req.output_dir)? < data.len() as u64 + 1024 * 1024 {
        return Err(Error::Io(std::io::Error::other(
            "Insufficient free disk space",
        )));
    }
    let (mut temp, disk) =
        crate::publish_io::stage_bytes(&req.output_dir, data, |f, b| f.write_all(b))?;
    if req.to == Format::Pdf {
        lopdf::Document::load_mem(&disk).map_err(|e| Error::Verification(e.to_string()))?;
    } else if reconstruction {
        crate::profile::timed("publish.verify_reconstruct", || jxl::reconstruct(&disk))?;
    } else {
        crate::profile::timed("publish.verify_decode", || detect::decode(&disk))?;
    }
    cancelled(cancel)?;
    let _guard = PUBLISH_LOCK
        .lock()
        .map_err(|_| Error::Io(std::io::Error::other("Publication lock")))?;
    let source_paths = req
        .inputs
        .iter()
        .map(fs::canonicalize)
        .collect::<std::io::Result<Vec<_>>>()?;
    let mut dest = base;
    let mut suffix = 1;
    loop {
        let exists = dest.exists();
        let is_source = exists && source_paths.contains(&fs::canonicalize(&dest)?);
        if is_source && req.conflict != Conflict::Rename {
            return Err(Error::Usage("Cannot overwrite the source file".into()));
        }
        if exists && req.conflict == Conflict::Skip && !is_source {
            return Ok(Conversion {
                output: dest.clone(),
                input_bytes: total,
                output_bytes: fs::metadata(dest)?.len(),
                skipped: true,
                lossless: false,
                message: "Existing output skipped; no conversion performed".into(),
            });
        }
        if (exists || is_source) && req.conflict == Conflict::Rename {
            let mut name = stem.to_os_string();
            name.push(format!(" ({suffix}).{}", req.to.extension()));
            dest = req.output_dir.join(name);
            suffix += 1;
            continue;
        }
        cancelled(cancel)?;
        let persistent = crate::staging::publication_path(&dest)?;
        if req.conflict == Conflict::Overwrite {
            temp.persist(&persistent).map_err(|e| Error::Io(e.error))?;
            break;
        }
        match temp.persist_noclobber(&persistent) {
            Ok(_) => break,
            Err(e)
                if e.error.kind() == std::io::ErrorKind::AlreadyExists
                    && req.conflict == Conflict::Rename =>
            {
                temp = e.file;
                let mut name = stem.to_os_string();
                name.push(format!(" ({suffix}).{}", req.to.extension()));
                dest = req.output_dir.join(name);
                suffix += 1;
            }
            Err(e) => return Err(Error::Io(e.error)),
        }
    }
    tracing::info!(output=%dest.display(),bytes=data.len(),"verified output published");
    Ok(Conversion {
        output: dest,
        input_bytes: total,
        output_bytes: data.len() as u64,
        skipped: false,
        lossless,
        message: format!(
            "{} TIFF: ICC can be preserved; EXIF and XMP are not preserved. {LOSSLESS_NOTICE}",
            if lossless {
                "Verified lossless."
            } else {
                "Verified; JPEG/WebP may be lossy, PDF transparency is white."
            }
        ),
    })
}
#[derive(Debug, Serialize)]
pub struct JxlRoundTrip {
    pub input_bytes: usize,
    pub jxl_bytes: usize,
    pub restored_bytes: usize,
    pub sha256_match: bool,
    pub sha256: String,
}
pub fn verify_jxl(p: &Path) -> Result<JxlRoundTrip> {
    let _lease = crate::system_thread_budget().acquire(1, &AtomicBool::new(false))?;
    use sha2::{Digest, Sha256};
    let info = detect::inspect(p)?;
    if info.format != Format::Jpeg {
        return Err(Error::Unsupported("verify-jxl requires JPEG".into()));
    }
    let b = detect::read_limited(p)?;
    let encoded = jxl::encode_reconstruction(&b, &Options::default())?;
    let restored = jxl::reconstruct(&encoded)?;
    let hash = Sha256::digest(&b);
    if hash != Sha256::digest(&restored) {
        return Err(Error::Verification("JPEG SHA-256".into()));
    }
    Ok(JxlRoundTrip {
        input_bytes: b.len(),
        jxl_bytes: encoded.len(),
        restored_bytes: restored.len(),
        sha256_match: true,
        sha256: format!("{hash:x}"),
    })
}
pub fn scan(dir: &Path, output: &Path, recursive: bool) -> Result<Vec<PathBuf>> {
    if !dir.is_dir() {
        return Err(Error::Input("Folder not found".into()));
    }
    let root = fs::canonicalize(dir)?;
    let out = if output.exists() {
        fs::canonicalize(output)?
    } else {
        output.into()
    };
    if root == out {
        return Err(Error::Usage(
            "Output folder must differ from the input folder".into(),
        ));
    }
    let mut files = Vec::new();
    for entry in walkdir::WalkDir::new(&root)
        .max_depth(if recursive { usize::MAX } else { 1 })
        .into_iter()
        .filter_entry(|e| e.path() != out && (e.depth() == 0 || !scan_ignored(e)))
    {
        let entry = entry.map_err(|e| Error::Io(std::io::Error::other(e)))?;
        if entry.file_type().is_file() {
            files.push(entry.into_path());
        }
        if files.len() > 100_000 {
            return Err(Error::Limit("100000 files".into()));
        }
    }
    files.sort();
    Ok(files)
}

fn scan_ignored(entry: &walkdir::DirEntry) -> bool {
    let name = entry.file_name().to_string_lossy();
    if name.starts_with('.')
        || name.eq_ignore_ascii_case(crate::DEFAULT_OUTPUT_DIR)
        || name.eq_ignore_ascii_case("Thumbs.db")
        || name.eq_ignore_ascii_case("desktop.ini")
    {
        return true;
    }
    #[cfg(windows)]
    {
        use std::os::windows::fs::MetadataExt;
        if entry.metadata().is_ok_and(|m| m.file_attributes() & 6 != 0) {
            return true;
        }
    }
    false
}

#[cfg(test)]
mod scratch_recovery_tests {
    use super::*;
    #[test]
    fn stale_scratch_recovery_requires_ownership_and_respects_locks_and_sources() {
        let root = tempfile::tempdir().unwrap();
        let make = |name: &str| {
            let path = root.path().join(format!(".convertine-{name}.partial"));
            fs::create_dir(&path).unwrap();
            fs::write(path.join("payload"), "verified bytes").unwrap();
            let lease = fs::OpenOptions::new()
                .create_new(true)
                .read(true)
                .write(true)
                .open(path.with_extension("lease"))
                .unwrap();
            (&lease).write_all(b"Convertine scratch v1\n").unwrap();
            lease
                .set_times(fs::FileTimes::new().set_modified(
                    std::time::SystemTime::now()
                        - STALE_PARTIAL_AGE
                        - std::time::Duration::from_secs(60),
                ))
                .unwrap();
            (path, lease)
        };
        let (stale, _) = make("Stale1");
        let (live, lease) = make("Live01");
        fs2::FileExt::lock_exclusive(&lease).unwrap();
        let (source, _) = make("Source");
        let (unowned, _) = make("NoMark");
        fs::remove_file(unowned.with_extension("lease")).unwrap();
        let (fresh, recent) = make("Recent");
        recent
            .set_times(fs::FileTimes::new().set_modified(std::time::SystemTime::now()))
            .unwrap();
        let protected = |p: &Path| Ok(p == source.join("payload"));
        assert!(clean_stale_partials(root.path(), &protected).unwrap());
        assert!(!stale.exists(), "owned stale scratch directory retained");
        assert!(live.exists());
        assert!(source.exists(), "known source deleted recursively");
        assert!(
            unowned.exists(),
            "directory without ownership marker deleted"
        );
        assert!(fresh.exists(), "recent scratch directory deleted");
        drop(lease);
        clean_stale_partials(root.path(), &protected).unwrap();
        assert!(!live.exists(), "released stale scratch directory retained");
    }
}
