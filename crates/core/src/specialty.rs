use crate::external::{
    EngineId, EngineManager, OutputWatch, ProcessSpec, run_process, run_process_in,
};
use crate::{
    Capability, Conversion, Error, Fidelity, Format, OutputShape, Registry, Request, Result,
};
use std::fs;
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;

const EXTRA: [Format; 6] = [
    Format::Raw,
    Format::Psd,
    Format::Heic,
    Format::Avif,
    Format::Bmp,
    Format::Tga,
];
const PHOTO_OUTPUTS: [Format; 6] = [
    Format::Png,
    Format::Jpeg,
    Format::Tiff,
    Format::Webp,
    Format::Avif,
    Format::Bmp,
];
const STANDARD: [Format; 4] = [Format::Png, Format::Jpeg, Format::Tiff, Format::Webp];

pub fn photo_pair(source: Format, target: Format) -> bool {
    source != target
        && ((EXTRA.contains(&source) && PHOTO_OUTPUTS.contains(&target))
            || (STANDARD.contains(&source) && matches!(target, Format::Avif | Format::Bmp)))
}

pub fn cad_pair(source: Format, target: Format) -> bool {
    matches!(
        (source, target),
        (Format::Dwg | Format::Dxf, Format::Pdf) | (Format::Dwg, Format::Dxf)
    )
}

pub fn detect(path: &Path, header: &[u8]) -> Option<Format> {
    use Format::*;
    if header.starts_with(b"AC10")
        && header
            .get(4..6)
            .is_some_and(|s| s.iter().all(u8::is_ascii_digit))
    {
        return Some(Dwg);
    }
    if header.starts_with(b"AutoCAD Binary DXF\r\n\x1a\0") {
        return Some(Dxf);
    }
    let ext = path.extension()?.to_str()?;
    let format = Format::parse(ext).ok()?;
    let tiff = header.starts_with(b"II*\0") || header.starts_with(b"MM\0*");
    match format {
        Raw if tiff
            || header.starts_with(b"FUJIFILMCCD-RAW ")
            || header.starts_with(b"IIRO")
            || header.starts_with(b"MMOR")
            || header.starts_with(b"IIU\0")
            || (ext.eq_ignore_ascii_case("cr3") && header.get(4..12) == Some(b"ftypcrx ")) =>
        {
            Some(Raw)
        }
        Psd if header.starts_with(b"8BPS\0\x01") => Some(Psd),
        Bmp if header.starts_with(b"BM") => Some(Bmp),
        Tga if header.get(2).is_some_and(|v| matches!(v, 1..=3 | 9..=11))
            && header.get(12..17).is_some_and(|s| {
                s[0..2] != [0, 0] && s[2..4] != [0, 0] && matches!(s[4], 8 | 15 | 16 | 24 | 32)
            }) =>
        {
            Some(Tga)
        }
        Avif | Heic if header.get(4..8) == Some(b"ftyp") => {
            let size = u32::from_be_bytes(header[..4].try_into().ok()?) as usize;
            let brands = header.get(8..size.min(header.len()))?;
            if brands
                .chunks_exact(4)
                .enumerate()
                .any(|(i, b)| i != 1 && matches!(b, b"avif" | b"avis"))
            {
                Some(Avif)
            } else if brands.chunks_exact(4).enumerate().any(|(i, b)| {
                i != 1 && matches!(b, b"heic" | b"heix" | b"hevc" | b"hevx" | b"mif1" | b"msf1")
            }) {
                Some(Heic)
            } else {
                None
            }
        }
        Dxf if header
            .split(|byte| *byte == b'\n')
            .map(<[u8]>::trim_ascii)
            .take(6)
            .any(|line| line == b"SECTION") =>
        {
            Some(Dxf)
        }
        _ => None,
    }
}

fn runtime(manager: &EngineManager) -> Option<(PathBuf, PathBuf)> {
    let exe = std::env::current_exe().ok()?;
    let dir = exe.parent()?;
    let roots = [
        Some(manager.root.join("specialty")),
        Some(dir.join("specialty")),
        dir.parent()
            .filter(|_| dir.ends_with("cli"))
            .map(|p| p.join("specialty")),
    ];
    roots
        .into_iter()
        .flatten()
        .filter(|root| root.is_absolute())
        .find_map(|root| {
            let python = root.join("python.exe");
            let worker = root.join("specialty_worker.py");
            (python.is_file() && worker.is_file()).then_some((python, worker))
        })
}
pub(crate) fn available(manager: &EngineManager) -> bool {
    runtime(manager).is_some()
}

impl Registry {
    pub fn specialty(mut self, manager: &EngineManager) -> Self {
        let worker = runtime(manager).is_some();
        let dwg = manager.resolve(EngineId::Libredwg).ok().flatten().is_some();
        let heic = manager.resolve(EngineId::Heic).ok().flatten().is_some();
        if worker {
            for source in EXTRA.into_iter().chain(STANDARD) {
                if source == Format::Heic && !heic {
                    continue;
                }
                for target in PHOTO_OUTPUTS {
                    if photo_pair(source, target) {
                        self.capabilities.push(Capability {
                            source, target, engine_id: "specialty_photo",
                            required_deps: "Pillow / pillow-heif / LibRaw",
                            lossless_class: Fidelity::Lossy,
                            metadata: "8-bit output; ICC and EXIF where readable and supported; RAW metadata omitted",
                            resource_class: "Bounded worker; 512 MiB input/output",
                            animation: false, multipage: false, params: vec![],
                            output_shape: OutputShape::File,
                            limitations: "Single image. PSD composite only; camera RAW developed to 8-bit sRGB.",
                            cost: 5,
                        });
                    }
                }
            }
        }
        // Even DXF output is parsed by the worker before publication.
        for (source, target) in [
            (Format::Dwg, Format::Dxf),
            (Format::Dwg, Format::Pdf),
            (Format::Dxf, Format::Pdf),
        ] {
            if worker && (source == Format::Dxf || dwg) {
                self.capabilities.push(Capability {
                    source, target, engine_id: "cad", required_deps: "ezdxf / Matplotlib; LibreDWG for DWG",
                    lossless_class: Fidelity::Lossy, metadata: "CAD conversion can change fonts and appearance",
                    resource_class: "Bounded worker; 512 MiB input/output",
                    animation: false, multipage: false, params: vec![], output_shape: OutputShape::File,
                    limitations: "2D only. External references, plot styles and 3D rendering are unsupported.",
                    cost: 5,
                });
            }
        }
        self
    }
}

pub(crate) fn convert(req: &Request, format: Format, cancel: &AtomicBool) -> Result<Conversion> {
    if req.inputs.len() != 1 {
        return Err(Error::Usage(
            "Specialty conversions need one input per job".into(),
        ));
    }
    req.options.validate()?;
    if req.options.lossless && photo_pair(format, req.to) {
        return Err(Error::Unsupported(
            "Lossless mode is unavailable for this conversion".into(),
        ));
    }
    let manager = EngineManager::new(EngineManager::default_root()?);
    let (python, script) = runtime(&manager).ok_or_else(|| {
        Error::Unsupported(
            "Photo and CAD runtime missing; install Convertine with the Windows setup".into(),
        )
    })?;
    let source = fs::canonicalize(&req.inputs[0])?;
    let input_bytes = fs::metadata(&source)?.len();
    if input_bytes > crate::detect::MAX_BYTES {
        return Err(Error::Limit("Total input limit is 512 MiB".into()));
    }
    fs::create_dir_all(&req.output_dir)?;
    let work = crate::distribution::scratch_dir(&req.output_dir)?;
    let work_path = fs::canonicalize(work.path())?;
    let generated = work_path.join(format!("output.{}", req.to.extension()));
    let mut input = source.clone();
    let watch = OutputWatch {
        path: work_path.clone(),
        max_bytes: crate::detect::MAX_BYTES * 2,
        max_files: 64,
    };
    if format == Format::Dwg {
        // Fixed names avoid path/encoding issues in LibreDWG's Windows argv.
        let drawing = work_path.join("input.dwg");
        copy_file(&source, &drawing, cancel)?;
        input = work_path.join("drawing.dxf");
        let mut spec = ProcessSpec::new(manager.require(EngineId::Libredwg)?);
        spec.timeout = Duration::from_secs(120);
        spec.watch = Some(watch.clone());
        spec.args = vec!["-o".into(), "drawing.dxf".into(), "input.dwg".into()];
        run_process_in(&spec, &std::path::absolute(work.path())?, cancel, &|_| {})?;
    }
    let limits = crate::ResourceLimits::current()?;
    let photo = photo_pair(format, req.to);
    let mut spec = ProcessSpec::new(python);
    spec.timeout = Duration::from_secs(120);
    spec.watch = Some(watch);
    spec.env = vec![
        (
            "MPLCONFIGDIR".into(),
            work_path.join("matplotlib").into_os_string(),
        ),
        ("OMP_NUM_THREADS".into(), "1".into()),
        ("OPENBLAS_NUM_THREADS".into(), "1".into()),
        ("MPLBACKEND".into(), "Agg".into()),
    ];
    spec.args = vec![
        "-I".into(),
        "-B".into(),
        script.into_os_string(),
        if photo { "photo" } else { "cad" }.into(),
        input.clone().into_os_string(),
        generated.clone().into_os_string(),
        format.extension().into(),
        req.to.extension().into(),
        req.options.quality.to_string().into(),
        (req.options.metadata == crate::metadata::MetadataMode::Keep)
            .to_string()
            .into(),
        (limits.decoded_bytes / 16)
            .min(100_000_000)
            .to_string()
            .into(),
    ];
    if format == Format::Heic {
        let decoder = manager.require(EngineId::Heic)?;
        let parent = decoder
            .parent()
            .ok_or_else(|| Error::Usage("HEIC decoder directory".into()))?;
        spec.args
            .extend(["--heic-path".into(), parent.as_os_str().to_owned()]);
    }
    run_process(&spec, cancel, &|_| {})?;
    let result = if req.to == Format::Dxf {
        &input
    } else {
        &generated
    };
    let output_bytes = fs::metadata(result)?.len();
    if output_bytes == 0 || output_bytes > crate::detect::MAX_BYTES {
        return Err(Error::Verification(
            "Specialty output size is invalid".into(),
        ));
    }
    if req.to == Format::Pdf && crate::pdf::load(result)?.get_pages().is_empty() {
        return Err(Error::Verification("PDF page count".into()));
    }
    let stage = crate::staging::FileStage::new(&req.output_dir)?;
    copy_file(result, stage.path(), cancel)?;
    let (output, skipped) = stage.publish(
        &req.output_dir.join(req.output_name(req.to.extension())?),
        req.conflict,
        &req.inputs,
        cancel,
    )?;
    Ok(Conversion {
        output,
        skipped,
        input_bytes,
        output_bytes,
        lossless: false,
        message: "Output reopened and parsed by the conversion engine.".into(),
    })
}

fn copy_file(from: &Path, to: &Path, cancel: &AtomicBool) -> Result<()> {
    let mut source = fs::File::open(from)?;
    let mut output = fs::File::create(to)?;
    let mut buffer = [0; 64 * 1024];
    let mut total = 0;
    loop {
        if cancel.load(Ordering::Acquire) {
            return Err(Error::Cancelled);
        }
        let count = source.read(&mut buffer)?;
        if count == 0 {
            return Ok(());
        }
        total += count as u64;
        if total > crate::detect::MAX_BYTES {
            return Err(Error::Limit("Total input limit is 512 MiB".into()));
        }
        output.write_all(&buffer[..count])?;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn validates_specialty_signatures_before_generic_detection() {
        assert_eq!(
            detect(Path::new("drawing.bin"), b"AC1032"),
            Some(Format::Dwg)
        );
        assert_eq!(detect(Path::new("wrong.dwg"), b"wrong"), None);
        assert_eq!(
            detect(
                Path::new("drawing.dxf"),
                b"  0\r\nSECTION\r\n  2\r\nHEADER\r\n"
            ),
            Some(Format::Dxf)
        );
        assert_eq!(detect(Path::new("camera.NEF"), b"II*\0"), Some(Format::Raw));
        assert_eq!(detect(Path::new("photo.tiff"), b"II*\0"), None);
        assert_eq!(
            detect(
                Path::new("photo.heic"),
                b"\0\0\0\x18ftypmif1\0\0\0\0mif1avif"
            ),
            Some(Format::Avif)
        );
    }

    #[test]
    fn photo_and_cad_adapters_register_only_implemented_pairs() {
        assert!(photo_pair(Format::Raw, Format::Tiff));
        assert!(photo_pair(Format::Png, Format::Avif));
        assert!(!photo_pair(Format::Psd, Format::Pdf));
        assert!(cad_pair(Format::Dwg, Format::Pdf));
        assert!(!cad_pair(Format::Dxf, Format::Dwg));
    }
}
