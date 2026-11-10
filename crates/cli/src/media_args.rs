use clap::{Args, ValueEnum};
use convertine_core::media::{MediaOptions, Mode};
#[derive(Clone, Copy, ValueEnum, Default)]
pub enum MediaMode {
    #[default]
    Auto,
    Remux,
    Transcode,
}
#[derive(Clone, Args, Default)]
pub struct MediaArgs {
    #[arg(long, value_enum, default_value = "auto")]
    pub media_mode: MediaMode,
    #[arg(long, alias = "video-codec", default_value = "auto")]
    pub codec: String,
    #[arg(long, default_value_t = 23)]
    pub crf: u8,
    #[arg(long)]
    pub bitrate: Option<u32>,
    #[arg(long,value_parser=parse_resolution)]
    pub resolution: Option<(u32, u32)>,
    #[arg(long)]
    pub fps: Option<f64>,
    #[arg(long, default_value = "auto")]
    pub audio_codec: String,
    #[arg(long, default_value_t = 192)]
    pub audio_bitrate: u32,
    #[arg(long)]
    pub sample_rate: Option<u32>,
    #[arg(long)]
    pub channels: Option<u8>,
    #[arg(long)]
    pub audio_stream: Option<u32>,
    #[arg(long)]
    pub no_subtitles: bool,
    #[arg(long)]
    pub strip_metadata: bool,
    #[arg(long)]
    pub loudness: bool,
    #[arg(long)]
    pub frame_fps: Option<f64>,
    #[arg(long)]
    pub frame_interval: Option<f64>,
    #[arg(long)]
    pub frames_jpeg: bool,
}
fn parse_resolution(s: &str) -> Result<(u32, u32), String> {
    let (w, h) = s.split_once('x').ok_or("WIDTHxHEIGHT required")?;
    Ok((
        w.parse().map_err(|_| "Width")?,
        h.parse().map_err(|_| "Height")?,
    ))
}
impl MediaArgs {
    pub fn options(&self) -> MediaOptions {
        MediaOptions {
            mode: match self.media_mode {
                MediaMode::Auto => Mode::Auto,
                MediaMode::Remux => Mode::Remux,
                MediaMode::Transcode => Mode::Transcode,
            },
            video_codec: match self.codec.as_str() {
                "h264" => "libx264",
                "h265" | "hevc" => "libx265",
                "av1" => "libaom-av1",
                "vp9" => "libvpx-vp9",
                other => other,
            }
            .into(),
            crf: self.crf,
            bitrate_kbps: self.bitrate,
            width: self.resolution.map(|n| n.0),
            height: self.resolution.map(|n| n.1),
            fps: self.fps,
            audio_codec: self.audio_codec.clone(),
            audio_bitrate_kbps: self.audio_bitrate,
            sample_rate: self.sample_rate,
            channels: self.channels,
            audio_stream: self.audio_stream,
            subtitle_copy: !self.no_subtitles,
            metadata_keep: !self.strip_metadata,
            loudness: self.loudness,
            frames_fps: self
                .frame_interval
                .map(|n| 1.0 / n)
                .or(self.frame_fps)
                .or(self.fps)
                .unwrap_or(1.0),
            frames_jpeg: self.frames_jpeg,
        }
    }
}
