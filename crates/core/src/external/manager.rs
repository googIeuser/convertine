use crate::{Error, Result};
use serde::{Deserialize, Serialize};
use std::path::PathBuf;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum EngineId {
    Ffmpeg,
    Ffprobe,
    Pdfium,
    Libreoffice,
    Pandoc,
    Libredwg,
    Heic,
}
impl EngineId {
    pub fn key(self) -> &'static str {
        match self {
            Self::Ffmpeg => "ffmpeg",
            Self::Ffprobe => "ffprobe",
            Self::Pdfium => "pdfium",
            Self::Libreoffice => "libreoffice",
            Self::Pandoc => "pandoc",
            Self::Libredwg => "libredwg",
            Self::Heic => "heic",
        }
    }
    pub fn name(self) -> &'static str {
        match self {
            Self::Ffmpeg => "FFmpeg",
            Self::Ffprobe => "FFprobe",
            Self::Pdfium => "PDFium",
            Self::Libreoffice => "LibreOffice",
            Self::Pandoc => "Pandoc",
            Self::Libredwg => "LibreDWG",
            Self::Heic => "HEIC decoder",
        }
    }
    pub fn parse(s: &str) -> Result<Self> {
        match s.to_ascii_lowercase().as_str() {
            "ffmpeg" => Ok(Self::Ffmpeg),
            "ffprobe" => Ok(Self::Ffprobe),
            "pdfium" => Ok(Self::Pdfium),
            "libreoffice" | "soffice" => Ok(Self::Libreoffice),
            "pandoc" => Ok(Self::Pandoc),
            "libredwg" | "dwg2dxf" => Ok(Self::Libredwg),
            "heic" | "heif" => Ok(Self::Heic),
            _ => Err(Error::Usage(format!("Unknown engine: {s}"))),
        }
    }
    fn filenames(self) -> &'static [&'static str] {
        match self {
            Self::Ffmpeg => &["ffmpeg.exe"],
            Self::Ffprobe => &["ffprobe.exe"],
            Self::Pdfium => &["pdfium.dll"],
            Self::Libreoffice => &["soffice.com", "soffice.exe"],
            Self::Pandoc => &["pandoc.exe"],
            Self::Libredwg => &["dwg2dxf.exe"],
            Self::Heic => &["_pillow_heif.cp313-win_amd64.pyd"],
        }
    }
    fn directory(self) -> &'static str {
        if self == Self::Ffprobe {
            "ffmpeg"
        } else {
            self.key()
        }
    }
}
#[derive(Clone)]
pub struct EngineManager {
    pub root: PathBuf,
}
impl EngineManager {
    pub fn new(root: PathBuf) -> Self {
        Self { root }
    }
    pub fn resolve(&self, id: EngineId) -> Result<Option<PathBuf>> {
        let paths: Vec<_> = std::env::var_os("PATH")
            .map(|p| std::env::split_paths(&p).collect())
            .unwrap_or_default();
        if let Some(p) = self.resolve_in(id, &paths)? {
            return Ok(Some(p));
        }
        self.resolve_in(id, &super::locations::installed(id))
    }
    pub fn resolve_in(&self, id: EngineId, paths: &[PathBuf]) -> Result<Option<PathBuf>> {
        let base = self.root.join(id.directory());
        for dir in [base.join("bin"), base.join("program"), base]
            .iter()
            .chain(paths.iter().filter(|_| id != EngineId::Heic))
            .filter(|p| p.is_absolute())
        {
            for filename in id.filenames() {
                let p = dir.join(filename);
                if p.is_file() {
                    return Ok(Some(std::fs::canonicalize(p)?));
                }
            }
        }
        Ok(None)
    }
    pub fn require_in(&self, id: EngineId, paths: &[PathBuf]) -> Result<PathBuf> {
        self.resolve_in(id, paths)?.ok_or_else(|| {
            Error::Unsupported(format!(
                "{} missing; install in Settings → Engines or PATH",
                id.name()
            ))
        })
    }
    pub fn require(&self, id: EngineId) -> Result<PathBuf> {
        self.resolve(id)?.ok_or_else(|| {
            Error::Unsupported(format!(
                "{} missing; install in Settings → Engines or PATH",
                id.name()
            ))
        })
    }
    pub fn default_root() -> Result<PathBuf> {
        if let Some(dir) = std::env::var_os("CONVERTINE_ENGINES_DIR") {
            return Ok(PathBuf::from(dir));
        }
        Ok(crate::distribution::AppPaths::current()?
            .data
            .join("engines"))
    }
}
