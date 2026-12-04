use super::{EngineId, EngineManager, ProcessSpec, run_process};
use crate::{Error, Result};
use serde::{Deserialize, Serialize};
use std::{
    collections::BTreeMap,
    fs,
    io::{Read, Write},
    path::PathBuf,
    sync::atomic::{AtomicBool, Ordering},
    time::{Duration, SystemTime, UNIX_EPOCH},
};

#[derive(Debug, Serialize)]
pub struct EngineReport {
    pub id: EngineId,
    pub name: String,
    pub path: Option<PathBuf>,
    pub version: Option<String>,
    pub installed: bool,
    pub probe_error: Option<String>,
    pub cached: bool,
    pub license: String,
    pub formats: Vec<String>,
    pub disk_bytes: u64,
    pub official_url: String,
    pub install_available: bool,
    pub install_reason: String,
}
#[derive(Serialize, Deserialize)]
struct Probe {
    path: PathBuf,
    bytes: u64,
    modified: u64,
    time: u64,
    version: String,
    license: String,
}
fn now() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |d| d.as_secs())
}
impl EngineManager {
    /// This is the only inventory method that executes tools. Construction/resolution are passive.
    pub fn inventory(&self, cancel: &AtomicBool) -> Result<Vec<EngineReport>> {
        let cache_path = self.root.join("probe-cache.json");
        let mut cache: BTreeMap<String, Probe> = fs::File::open(&cache_path)
            .ok()
            .and_then(|f| {
                let mut b = Vec::new();
                f.take(65537).read_to_end(&mut b).ok()?;
                if b.len() > 65536 {
                    None
                } else {
                    serde_json::from_slice(&b).ok()
                }
            })
            .unwrap_or_default();
        let mut reports = Vec::new();
        for id in [
            EngineId::Ffmpeg,
            EngineId::Ffprobe,
            EngineId::Pdfium,
            EngineId::Libreoffice,
            EngineId::Pandoc,
            EngineId::Libredwg,
            EngineId::Heic,
        ] {
            if cancel.load(Ordering::Acquire) {
                return Err(Error::Cancelled);
            }
            let path = self.resolve(id)?;
            let (license, formats, official_url, install_reason) = details(id);
            let mut r = EngineReport {
                id,
                name: id.name().into(),
                installed: path.is_some(),
                path,
                version: None,
                probe_error: None,
                cached: false,
                license: license.into(),
                formats: formats.split(',').map(str::to_owned).collect(),
                disk_bytes: 0,
                official_url: official_url.into(),
                install_available: super::manifest(id).is_ok(),
                install_reason: install_reason.into(),
            };
            if let Some(path) = &r.path {
                let meta = fs::metadata(path)?;
                r.disk_bytes = meta.len();
                if fs::canonicalize(&self.root).is_ok_and(|root| path.starts_with(root)) {
                    let dir = self.root.join(if id == EngineId::Ffprobe {
                        "ffmpeg"
                    } else {
                        id.key()
                    });
                    r.disk_bytes = walkdir::WalkDir::new(dir)
                        .follow_links(false)
                        .into_iter()
                        .filter_map(std::result::Result::ok)
                        .filter_map(|e| e.metadata().ok())
                        .filter(|m| m.is_file())
                        .map(|m| m.len())
                        .sum();
                }
                let modified = meta
                    .modified()?
                    .duration_since(UNIX_EPOCH)
                    .map_or(0, |d| d.as_nanos().min(u128::from(u64::MAX)) as u64);
                if matches!(id, EngineId::Pdfium | EngineId::Heic) {
                    r.version = fs::read(self.root.join(id.key()).join("receipt.json"))
                        .ok()
                        .and_then(|b| serde_json::from_slice::<serde_json::Value>(&b).ok())
                        .and_then(|v| v.get("version")?.as_str().map(str::to_owned));
                    if id == EngineId::Pdfium {
                        r.probe_error = Some(
                            "DLL detected; PDFium capabilities require a successful dynamic API load"
                                .into(),
                        );
                    }
                } else if let Some(p) = cache.get(id.key()).filter(|p| {
                    &p.path == path
                        && p.bytes == meta.len()
                        && p.modified == modified
                        && now().saturating_sub(p.time) < 86400
                }) {
                    r.version = Some(p.version.clone());
                    r.license = p.license.clone();
                    r.cached = true;
                } else {
                    let mut spec = ProcessSpec::new(path.clone());
                    // LibreOffice starts slowly: ~4 s warm, ~10 s on first run.
                    spec.timeout =
                        Duration::from_secs(if id == EngineId::Libreoffice { 30 } else { 5 });
                    spec.output_limit = 65536;
                    spec.args.push(
                        if matches!(id, EngineId::Ffmpeg | EngineId::Ffprobe) {
                            "-version"
                        } else {
                            "--version"
                        }
                        .into(),
                    );
                    match run_process(&spec, cancel, &|_| {}) {
                        Ok(o) => {
                            let text = String::from_utf8_lossy(&o.stdout);
                            let version = text
                                .lines()
                                .find(|s| !s.trim().is_empty())
                                .unwrap_or("Unknown version")
                                .chars()
                                .take(256)
                                .collect::<String>();
                            if matches!(id, EngineId::Ffmpeg | EngineId::Ffprobe) {
                                r.license = ffmpeg_license(&text).into();
                            }
                            cache.insert(
                                id.key().into(),
                                Probe {
                                    path: path.clone(),
                                    bytes: meta.len(),
                                    modified,
                                    time: now(),
                                    version: version.clone(),
                                    license: r.license.clone(),
                                },
                            );
                            r.version = Some(version);
                        }
                        Err(Error::Cancelled) => return Err(Error::Cancelled),
                        Err(e) => r.probe_error = Some(e.to_string()),
                    }
                }
            }
            reports.push(r);
        }
        fs::create_dir_all(&self.root)?;
        let mut temp = tempfile::NamedTempFile::new_in(&self.root)?;
        temp.write_all(&serde_json::to_vec(&cache).map_err(|e| Error::Input(e.to_string()))?)?;
        temp.persist(&cache_path).map_err(|e| Error::Io(e.error))?;
        Ok(reports)
    }
}
fn ffmpeg_license(text: &str) -> &'static str {
    if text.contains("--enable-nonfree") {
        "Non-redistributable build (--enable-nonfree); external process only"
    } else if text.contains("--enable-gpl") {
        if text.contains("--enable-version3") {
            "GPL-3.0-or-later (external process; not bundled)"
        } else {
            "GPL-2.0-or-later (external process; not bundled)"
        }
    } else if text.contains("--enable-version3") {
        "LGPL-3.0-or-later"
    } else {
        "LGPL-2.1-or-later; verify this build's notices"
    }
}
pub fn official_url(id: EngineId) -> &'static str {
    details(id).2
}
fn details(id: EngineId) -> (&'static str, &'static str, &'static str, &'static str) {
    match id {
        EngineId::Ffmpeg | EngineId::Ffprobe => (
            "Build-dependent LGPL/GPL; managed package GPL-3.0-or-later",
            "MP4,MOV,MKV,AVI,WebM,WMV,FLV,MPEG,TS,MP3,WAV,FLAC,AAC,M4A,ALAC,OGG,OPUS,AIFF,WMA",
            "https://www.gyan.dev/ffmpeg/builds/",
            "Managed GPL build is installed automatically and runs as a separate process; never linked. FFprobe is installed with FFmpeg.",
        ),
        EngineId::Pdfium => (
            "BSD-3-Clause + third-party notices; binary build scripts MIT",
            "PDF",
            "https://github.com/bblanchon/pdfium-binaries",
            "Optional managed DLL; package notices retained. Rendering is available only after a successful dynamic load.",
        ),
        EngineId::Libreoffice => (
            "MPL-2.0 / LGPL-3.0-or-later",
            "DOCX,DOC,ODT,RTF,PPTX,XLSX,PDF",
            "https://www.libreoffice.org/download/download-libreoffice/",
            "Installed automatically for this user from the official MSI; no administrator permission needed.",
        ),
        EngineId::Pandoc => (
            "GPL-2.0-or-later; external process only",
            "Markdown,DOCX,HTML,TXT",
            "https://pandoc.org/installing.html",
            "Managed Windows build runs as a separate process.",
        ),
        EngineId::Libredwg => (
            "GPL-3.0-or-later; external process only",
            "DWG,DXF",
            "https://github.com/LibreDWG/libredwg/releases",
            "Managed Windows build reads DWG for CAD conversions.",
        ),
        EngineId::Heic => (
            "BSD-3-Clause / LGPL / GPL (HEVC codecs)",
            "HEIC,HEIF",
            "https://pypi.org/project/pillow-heif/1.9.0/",
            "The HEIC decoder is installed automatically into the image worker.",
        ),
    }
}
