use crate::{Error, FileInfo, Format, Result, external::*, staging};
use serde::Serialize;
use sha2::{Digest, Sha256};
use std::{
    fs,
    io::Read,
    path::{Path, PathBuf},
    sync::{
        Arc, Mutex,
        atomic::{AtomicBool, Ordering},
    },
    time::{Duration, SystemTime, UNIX_EPOCH},
};
#[derive(Serialize)]
pub struct Preview {
    pub info: FileInfo,
    pub thumbnail: Option<PathBuf>,
    pub reason: Option<String>,
    pub pdf_pages: Option<usize>,
}
pub struct PreviewCache {
    root: PathBuf,
    max_bytes: u64,
    max_entries: usize,
    lock: Arc<Mutex<()>>,
}
impl PreviewCache {
    pub fn new(root: PathBuf, max_bytes: u64, max_entries: usize) -> Result<Self> {
        if max_entries == 0 || max_bytes == 0 {
            return Err(Error::Usage("Preview cache budget".into()));
        }
        fs::create_dir_all(&root)?;
        // Frames and staged thumbnails left behind by a crash are owned partials.
        if let Err(error) = crate::publish::clean_stale_partials(&root, &|_| Ok(false)) {
            tracing::warn!(%error, "partial recovery skipped");
        }
        let cache = Self {
            root,
            max_bytes,
            max_entries,
            lock: Arc::new(Mutex::new(())),
        };
        cache.evict()?;
        Ok(cache)
    }
    fn files(&self) -> Result<Vec<(PathBuf, SystemTime, u64)>> {
        let mut files = Vec::new();
        for e in fs::read_dir(&self.root)? {
            let e = e?;
            let name = e.file_name().to_string_lossy().into_owned();
            if name.len() == 68
                && name.ends_with(".png")
                && name[..64].bytes().all(|b| b.is_ascii_hexdigit())
                && e.file_type()?.is_file()
            {
                let m = e.metadata()?;
                files.push((e.path(), m.modified()?, m.len()));
            }
        }
        files.sort_by_key(|(_, time, _)| *time);
        Ok(files)
    }
    fn evict(&self) -> Result<()> {
        let files = self.files()?;
        let mut bytes = files.iter().map(|(_, _, n)| n).sum::<u64>();
        let mut count = files.len();
        for (path, _, size) in files {
            if count <= self.max_entries && bytes <= self.max_bytes {
                break;
            }
            fs::remove_file(path)?;
            bytes -= size;
            count -= 1;
        }
        Ok(())
    }
    pub fn usage(&self) -> Result<(usize, u64)> {
        let files = self.files()?;
        Ok((files.len(), files.iter().map(|(_, _, n)| n).sum()))
    }
    pub fn get(
        &self,
        path: &Path,
        manager: &EngineManager,
        cancel: &AtomicBool,
    ) -> Result<Preview> {
        let _lock = crate::operations::lock_cancellable(&self.lock, cancel)?;
        if cancel.load(Ordering::Acquire) {
            return Err(Error::Cancelled);
        }
        let info = crate::inspect_cancellable(path, cancel)?;
        let mut result = Preview {
            info,
            thumbnail: None,
            reason: None,
            pdf_pages: None,
        };
        if result.info.format == Format::Pdf {
            result.pdf_pages = Some(crate::pdf::load(path)?.get_pages().len());
            if crate::pdf::available(manager).is_err() {
                result.reason =
                    Some("PDFium is not installed/loadable; no first-page preview".into());
                return Ok(result);
            }
        }
        let meta = fs::metadata(path)?;
        let mut hash = Sha256::new();
        hash.update(fs::canonicalize(path)?.to_string_lossy().as_bytes());
        hash.update(meta.len().to_le_bytes());
        hash.update(
            meta.modified()?
                .duration_since(UNIX_EPOCH)
                .map_or(0, |d| d.as_nanos())
                .to_le_bytes(),
        );
        let mut header = Vec::new();
        fs::File::open(path)?.take(65536).read_to_end(&mut header)?;
        hash.update(header);
        hash.update(b"preview-v1-640");
        let target = self.root.join(format!("{:x}.png", hash.finalize()));
        if target.exists() {
            if image::open(&target).is_ok() {
                fs::File::options()
                    .write(true)
                    .open(&target)?
                    .set_modified(SystemTime::now())?;
                result.thumbnail = Some(target);
                return Ok(result);
            }
            fs::remove_file(&target)?;
        }
        // Previews are interactive and single threaded (ffmpeg -threads 1 and the
        // default one codec thread). Waiting on the shared CPU budget here would
        // block every preview until a running conversion released its cores.
        let image = if result.info.media.is_some() {
            if !result.info.format.is_video() {
                result.reason = Some("No image frame for audio files".into());
                return Ok(result);
            }
            let temp = staging::ScratchDir::new(&self.root)?;
            // ffmpeg receives a plain drive path, not the canonical \\?\ form.
            let frame = crate::media::local_path(temp.path())?.join("frame.png");
            let mut spec = ProcessSpec::new(manager.require(EngineId::Ffmpeg)?);
            spec.timeout = Duration::from_secs(30);
            spec.watch = Some(OutputWatch {
                path: temp.path().into(),
                max_bytes: 8 * 1024 * 1024,
                max_files: 2,
            });
            spec.args = [
                "-v",
                "error",
                "-nostdin",
                "-threads",
                "1",
                "-protocol_whitelist",
                "file",
                "-i",
            ]
            .map(Into::into)
            .to_vec();
            spec.args
                .push(crate::media::local_path(path)?.into_os_string());
            spec.args.extend(
                [
                    "-frames:v",
                    "1",
                    "-an",
                    "-vf",
                    "scale=640:640:force_original_aspect_ratio=decrease",
                    "-threads",
                    "1",
                    "-update",
                    "1",
                    "-y",
                ]
                .map(Into::into),
            );
            crate::media::pin_demuxer(&mut spec.args, path)?;
            spec.args.push(frame.clone().into_os_string());
            run_process(&spec, cancel, &|_| {})?;
            image::open(frame).map_err(|e| Error::Input(e.to_string()))?
        } else if result.info.format == Format::Pdf {
            let temp = staging::ScratchDir::new(&self.root)?;
            let paths =
                crate::pdf::render(manager, path, temp.path(), Format::Png, &[1], 72., cancel)?;
            image::open(
                paths
                    .first()
                    .ok_or_else(|| Error::Input("PDF first page missing".into()))?,
            )
            .map_err(|e| Error::Input(e.to_string()))?
        } else if matches!(
            result.info.format,
            Format::Png | Format::Jpeg | Format::Webp | Format::Jxl | Format::Tiff
        ) {
            crate::detect::decode(&crate::detect::read_limited(path)?)?
        } else {
            result.reason = Some("Preview is not implemented for this file type".into());
            return Ok(result);
        };
        let thumbnail = image.thumbnail(640, 640);
        let stage = staging::FileStage::new(&self.root)?;
        thumbnail
            .save_with_format(stage.path(), image::ImageFormat::Png)
            .map_err(|e| Error::Input(e.to_string()))?;
        let decoded = image::ImageReader::open(stage.path())?
            .with_guessed_format()?
            .decode()
            .map_err(|e| Error::Verification(e.to_string()))?;
        if decoded.width() != thumbnail.width() || decoded.height() != thumbnail.height() {
            return Err(Error::Verification("Thumbnail dimensions".into()));
        }
        if fs::metadata(stage.path())?.len() > self.max_bytes {
            result.reason = Some("Preview exceeds cache budget".into());
            return Ok(result);
        }
        let output = stage
            .publish(&target, crate::Conflict::Overwrite, &[path.into()], cancel)?
            .0;
        self.evict()?;
        result.thumbnail = Some(output);
        Ok(result)
    }
}
