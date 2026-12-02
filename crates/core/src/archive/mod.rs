mod guard;
mod read;
mod write;
use crate::{Conflict, Conversion, Error, Format, Request, Result, staging};
pub use guard::safe_path;
pub use read::detect;
use std::{
    fs,
    path::{Path, PathBuf},
    sync::atomic::{AtomicBool, Ordering},
};
pub use write::pack;
#[derive(Clone, Debug)]
pub struct ArchiveLimits {
    pub max_input: u64,
    pub max_total: u64,
    pub max_entry: u64,
    pub max_entries: usize,
    pub max_ratio: u64,
}
impl Default for ArchiveLimits {
    fn default() -> Self {
        Self {
            max_input: 128 * 1024 * 1024 * 1024,
            max_total: 8 * 1024 * 1024 * 1024,
            max_entry: 2 * 1024 * 1024 * 1024,
            max_entries: 100000,
            max_ratio: 1000,
        }
    }
}
pub struct Extracted {
    pub output: PathBuf,
    pub warnings: Vec<String>,
    pub skipped: bool,
}
pub fn extract(
    input: &Path,
    dest: &Path,
    conflict: Conflict,
    limits: &ArchiveLimits,
    cancel: &AtomicBool,
) -> Result<Extracted> {
    if cancel.load(Ordering::Acquire) {
        return Err(Error::Cancelled);
    }
    let parent = dest
        .parent()
        .filter(|p| !p.as_os_str().is_empty())
        .unwrap_or(Path::new("."));
    fs::create_dir_all(parent)?;
    let stage = staging::ScratchDir::new(parent)?;
    let warnings = read::unpack(input, stage.path(), limits, cancel).map_err(|e| {
        if cancel.load(Ordering::Acquire) {
            Error::Cancelled
        } else {
            e
        }
    })?;
    let (output, skipped) =
        staging::publish_directory(stage, dest, conflict, &[input.into()], cancel)?;
    Ok(Extracted {
        output,
        warnings,
        skipped,
    })
}
pub fn convert_request(req: &Request, cancel: &AtomicBool) -> Result<Conversion> {
    if req.inputs.len() != 1 {
        return Err(Error::Usage("Archive needs one input".into()));
    }
    fs::create_dir_all(&req.output_dir)?;
    let input = &req.inputs[0];
    let limits = ArchiveLimits::default();
    let mut warnings = vec![];
    let (output, skipped) = if req.to == Format::Extract {
        let result = extract(
            input,
            &req.output_dir
                .join(staging::output_name(input, "extracted")?),
            req.conflict,
            &limits,
            cancel,
        )?;
        warnings = result.warnings;
        (result.output, result.skipped)
    } else {
        let dest = req.output_dir.join(req.output_name(req.to.extension())?);
        let (dest, skip) = staging::destination(&dest, req.conflict, &req.inputs)?;
        if skip {
            return Ok(Conversion {
                output: dest,
                input_bytes: fs::metadata(input)?.len(),
                output_bytes: 0,
                lossless: true,
                skipped: true,
                message: "Skipped existing output".into(),
            });
        }
        if input.is_dir()
            || (req.to == Format::Gz
                && (detect(input).is_err()
                    || crate::inspect(input)
                        .is_ok_and(|i| i.format.is_document() || i.format == Format::Xlsx)))
        {
            write::pack_policy(input, &dest, req.to, &limits, cancel, req.conflict)?
        } else {
            let temp = crate::distribution::scratch_dir(&req.output_dir)?;
            warnings = read::unpack(input, temp.path(), &limits, cancel)?;
            let source = if req.to == Format::Gz {
                let files = walkdir::WalkDir::new(temp.path())
                    .into_iter()
                    .collect::<std::result::Result<Vec<_>, _>>()
                    .map_err(|e| Error::Input(e.to_string()))?;
                let files = files
                    .iter()
                    .filter(|e| e.file_type().is_file())
                    .collect::<Vec<_>>();
                if files.len() != 1 {
                    return Err(Error::Unsupported("GZIP target requires exactly one regular file; choose TAR.GZ for multiple files".into()));
                }
                files[0].path().to_path_buf()
            } else {
                temp.path().into()
            };
            write::pack_policy(&source, &dest, req.to, &limits, cancel, req.conflict)?
        }
    };
    let bytes = |p: &Path| -> Result<u64> {
        if p.is_file() {
            return Ok(fs::metadata(p)?.len());
        }
        let mut n = 0;
        for e in walkdir::WalkDir::new(p) {
            let e = e.map_err(|e| Error::Input(e.to_string()))?;
            if e.file_type().is_file() {
                n += fs::metadata(e.path())?.len();
            }
        }
        Ok(n)
    };
    Ok(Conversion {
        input_bytes: bytes(input)?,
        output_bytes: bytes(&output)?,
        output,
        skipped,
        lossless: false,
        message: if warnings.is_empty() {
            format!(
                "Archive reopened; SHA-256 content verified on repack. Timestamps/modes are not preserved. {}",
                crate::LOSSLESS_NOTICE
            )
        } else {
            format!(
                "Archive reopened; SHA-256 content verified on repack. Timestamps/modes are not preserved. Links/special files skipped: {}. {}",
                warnings.join("; "),
                crate::LOSSLESS_NOTICE
            )
        },
    })
}

pub(super) fn ratio_exceeded(expanded: u64, compressed: u64, ratio: u64) -> bool {
    (expanded > 64 * 1024 * 1024 || ratio < 1000)
        && expanded > compressed.max(1).saturating_mul(ratio)
}
