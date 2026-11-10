mod catalog;
mod convert;
mod plan;
mod probe;
use crate::{Error, Result};
pub use catalog::*;
pub use convert::*;
pub use plan::*;
pub use probe::*;
use serde::{Deserialize, Serialize};
#[derive(Debug, Clone, Copy, Default, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum Mode {
    #[default]
    Auto,
    Remux,
    Transcode,
}
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct MediaOptions {
    pub mode: Mode,
    pub video_codec: String,
    pub crf: u8,
    pub bitrate_kbps: Option<u32>,
    pub width: Option<u32>,
    pub height: Option<u32>,
    pub fps: Option<f64>,
    pub audio_codec: String,
    pub audio_bitrate_kbps: u32,
    pub sample_rate: Option<u32>,
    pub channels: Option<u8>,
    pub audio_stream: Option<u32>,
    pub subtitle_copy: bool,
    pub metadata_keep: bool,
    pub loudness: bool,
    pub frames_fps: f64,
    pub frames_jpeg: bool,
}
impl Default for MediaOptions {
    fn default() -> Self {
        Self {
            mode: Mode::Auto,
            video_codec: "auto".into(),
            crf: 23,
            bitrate_kbps: None,
            width: None,
            height: None,
            fps: None,
            audio_codec: "auto".into(),
            audio_bitrate_kbps: 192,
            sample_rate: None,
            channels: None,
            audio_stream: None,
            subtitle_copy: true,
            metadata_keep: true,
            loudness: false,
            frames_fps: 1.0,
            frames_jpeg: false,
        }
    }
}
impl MediaOptions {
    pub fn validate(&self) -> Result<()> {
        if self.crf > 63
            || self
                .bitrate_kbps
                .is_some_and(|n| !(16..=1000000).contains(&n))
            || !(8..=1536).contains(&self.audio_bitrate_kbps)
            || self
                .sample_rate
                .is_some_and(|n| !(8000..=192000).contains(&n))
            || self.channels.is_some_and(|n| !(1..=8).contains(&n))
            || self.width.is_some() != self.height.is_some()
            || self
                .width
                .is_some_and(|n| n == 0 || n > 16384 || n % 2 != 0)
            || self
                .height
                .is_some_and(|n| n == 0 || n > 16384 || n % 2 != 0)
            || self
                .fps
                .is_some_and(|n| !n.is_finite() || !(0.1..=240.0).contains(&n))
            || !self.frames_fps.is_finite()
            || !(0.01..=120.0).contains(&self.frames_fps)
        {
            return Err(Error::Usage("Invalid media settings; choose even pixel dimensions, CRF 0–63 and bounded bitrate/fps".into()));
        }
        Ok(())
    }
}
