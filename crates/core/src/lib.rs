pub mod distribution;
mod file_version;
pub use file_version::FileVersion;
mod bounded;
mod inspection;
mod operations;
pub use inspection::*;
pub use operations::*;
pub mod analysis;
pub mod archive;
pub mod automation;
mod budget;
pub mod data;
pub mod desktop;
mod detect;
pub mod documents;
mod engines;
pub mod external;
mod jxl;
mod limits;
pub mod media;
pub mod metadata;
pub mod pdf;
mod pixels;
pub mod preview;
mod profile;
pub mod profiles;
mod publish;
mod publish_io;
mod queue;
mod registry;
pub mod specialty;
pub mod staging;
mod tiff_probe;
mod webp;

pub use budget::*;
pub use detect::*;
pub use limits::*;
pub use pixels::*;
pub use publish::*;
pub use queue::*;
pub use registry::*;
use serde::{Deserialize, Serialize};
use std::path::PathBuf;

#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error("Unsupported conversion: {0}")]
    Unsupported(String),
    #[error("Invalid or corrupt input: {0}")]
    Input(String),
    #[error("Input exceeds resource limit: {0}")]
    Limit(String),
    #[error("Input/output error: {0}")]
    Io(#[from] std::io::Error),
    #[error("Database error: {0}")]
    Database(#[from] rusqlite::Error),
    #[error("Cancelled")]
    Cancelled,
    #[error("Verification failed: {0}")]
    Verification(String),
    #[error("Invalid option: {0}")]
    Usage(String),
}
pub type Result<T> = std::result::Result<T, Error>;

#[derive(Debug, Clone, Copy, Default, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum JxlMode {
    #[default]
    Reconstruction,
    PixelLossless,
    Lossy,
}
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct Options {
    pub output_stem: Option<String>,
    pub lossless: bool,
    pub quality: u8,
    pub effort: u8,
    pub jxl_mode: JxlMode,
    pub dpi: f32,
    pub media: media::MediaOptions,
    pub pdf: pdf::PdfOptions,
    pub data: data::DataOptions,
    pub metadata: metadata::MetadataMode,
}
impl Default for Options {
    fn default() -> Self {
        Self {
            output_stem: None,
            lossless: false,
            quality: 85,
            effort: 7,
            jxl_mode: JxlMode::Reconstruction,
            dpi: 96.0,
            media: media::MediaOptions::default(),
            pdf: pdf::PdfOptions::default(),
            data: data::DataOptions::default(),
            metadata: metadata::MetadataMode::default(),
        }
    }
}
impl Options {
    pub fn validate(&self) -> Result<()> {
        if self.quality == 0
            || self.quality > 100
            || !(1..=9).contains(&self.effort)
            || !self.dpi.is_finite()
            || !(10.0..=2400.0).contains(&self.dpi)
        {
            return Err(Error::Usage(
                "quality must be 1–100, effort 1–9, DPI 10–2400".into(),
            ));
        }
        if let Some(stem) = &self.output_stem {
            crate::staging::sanitize_output_stem(stem)?;
        }
        self.media.validate()?;
        Ok(())
    }
}
#[derive(Debug, Clone, Copy, Default, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum Conflict {
    Skip,
    Overwrite,
    #[default]
    Rename,
}
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Request {
    pub inputs: Vec<PathBuf>,
    pub to: Format,
    pub output_dir: PathBuf,
    pub options: Options,
    pub conflict: Conflict,
}
impl Request {
    pub fn output_name(&self, extension: &str) -> Result<std::ffi::OsString> {
        if let Some(stem) = &self.options.output_stem {
            self.options.validate()?;
            return Ok(format!("{}.{extension}", staging::sanitize_output_stem(stem)?).into());
        }
        staging::output_name(
            self.inputs
                .first()
                .ok_or_else(|| Error::Usage("Input missing".into()))?,
            extension,
        )
    }
}
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Conversion {
    pub output: PathBuf,
    pub input_bytes: u64,
    pub output_bytes: u64,
    pub skipped: bool,
    pub lossless: bool,
    pub message: String,
}
pub const LOSSLESS_NOTICE: &str = "Lossless conversion does not always make a file smaller.";
pub const TEMP_PREFIX: &str = ".convertine-";
pub const DEFAULT_OUTPUT_DIR: &str = "Convertine Output";

#[cfg(test)]
#[path = "../tests/support/mod.rs"]
mod test_support;
