use crate::{Error, Format, Result, external::*};
use serde::{Deserialize, Serialize};
use std::{
    collections::BTreeMap,
    ffi::OsString,
    path::{Path, PathBuf},
    sync::atomic::AtomicBool,
    time::Duration,
};
#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct Stream {
    pub index: u32,
    pub duration: Option<String>,
    pub start_time: Option<String>,
    #[serde(default)]
    pub tags: BTreeMap<String, String>,
    #[serde(default)]
    pub disposition: BTreeMap<String, u8>,
    pub codec_type: Option<String>,
    pub codec_name: Option<String>,
    pub width: Option<u32>,
    pub height: Option<u32>,
    pub avg_frame_rate: Option<String>,
    pub bit_rate: Option<String>,
    pub sample_rate: Option<String>,
    pub channels: Option<u32>,
    pub sample_fmt: Option<String>,
    pub nb_frames: Option<String>,
    pub nb_read_packets: Option<String>,
    pub bits_per_sample: Option<u32>,
    pub bits_per_raw_sample: Option<String>,
    #[serde(default)]
    pub side_data_list: Vec<SideData>,
}
/// Only the display-matrix rotation is retained from ffprobe stream side data.
#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct SideData {
    pub side_data_type: Option<String>,
    pub rotation: Option<f64>,
}
#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct Container {
    pub format_name: Option<String>,
    pub duration: Option<String>,
    pub bit_rate: Option<String>,
    #[serde(default)]
    pub tags: BTreeMap<String, String>,
}
#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct MediaInfo {
    #[serde(default)]
    pub streams: Vec<Stream>,
    #[serde(default)]
    pub format: Container,
}
impl Stream {
    pub fn attached_picture(&self) -> bool {
        self.disposition.get("attached_pic") == Some(&1)
    }
    /// Display matrix rotation, falling back to the legacy rotation tag.
    fn rotation(&self) -> f64 {
        self.side_data_list
            .iter()
            .find_map(|d| d.rotation)
            .or_else(|| self.tags.get("rotate").and_then(|r| r.trim().parse().ok()))
            .filter(|d: &f64| d.is_finite())
            .unwrap_or(0.0)
            .rem_euclid(360.0)
    }
    /// Frame size after ffmpeg's default autorotation is applied.
    pub fn display_size(&self) -> (Option<u32>, Option<u32>) {
        // FFmpeg transposes near a quarter turn. Its general rotate filter
        // keeps the coded dimensions when no output size is specified.
        if (self.rotation() % 180.0 - 90.0).abs() < 1.0 {
            (self.height, self.width)
        } else {
            (self.width, self.height)
        }
    }
    pub fn duration_seconds(&self) -> Option<f64> {
        self.duration
            .as_deref()
            .and_then(|v| v.parse().ok())
            .or_else(|| {
                let parts = self
                    .tags
                    .get("DURATION")?
                    .split(':')
                    .map(str::parse::<f64>)
                    .collect::<std::result::Result<Vec<_>, _>>()
                    .ok()?;
                (parts.len() == 3).then(|| parts[0] * 3600. + parts[1] * 60. + parts[2])
            })
            .filter(|v| v.is_finite() && *v > 0.)
    }
}
impl MediaInfo {
    pub fn audio(&self) -> Option<&Stream> {
        self.streams
            .iter()
            .find(|s| s.codec_type.as_deref() == Some("audio"))
    }
    pub fn video(&self) -> Option<&Stream> {
        self.streams
            .iter()
            .find(|s| s.codec_type.as_deref() == Some("video") && !s.attached_picture())
    }
    pub fn duration(&self) -> f64 {
        self.format
            .duration
            .as_deref()
            .and_then(|s| s.parse::<f64>().ok())
            .filter(|n| n.is_finite() && *n > 0.0)
            .unwrap_or(0.0)
    }
    pub fn detected_format(&self) -> Result<Format> {
        let n = self.format.format_name.as_deref().unwrap_or("");
        let codec = self
            .audio()
            .and_then(|s| s.codec_name.as_deref())
            .unwrap_or("");
        let f = match n.split(',').next().unwrap_or("") {
            "matroska" => {
                if self
                    .format
                    .tags
                    .get("ENCODER")
                    .is_some_and(|s| s.contains("webm"))
                {
                    Format::Webm
                } else {
                    Format::Mkv
                }
            }
            "webm" => Format::Webm,
            "avi" => Format::Avi,
            "asf" => {
                if self.video().is_some() {
                    Format::Wmv
                } else {
                    Format::Wma
                }
            }
            "flv" => Format::Flv,
            "mpeg" | "mpegvideo" => Format::Mpeg,
            "mpegts" => Format::Ts,
            "gif" => Format::Gif,
            "wav" => Format::Wav,
            "flac" => Format::Flac,
            "mp3" => Format::Mp3,
            "aac" => Format::Aac,
            "aiff" => Format::Aiff,
            "ogg" => {
                if codec == "opus" {
                    Format::Opus
                } else {
                    Format::Ogg
                }
            }
            "mov" => {
                if self.video().is_none() {
                    if codec == "alac" {
                        Format::Alac
                    } else {
                        Format::M4a
                    }
                } else if self
                    .format
                    .tags
                    .get("major_brand")
                    .is_some_and(|s| s.trim() == "qt")
                {
                    Format::Mov
                } else {
                    Format::Mp4
                }
            }
            _ => return Err(Error::Unsupported(format!("Media container: {n}"))),
        };
        if self.streams.is_empty() {
            return Err(Error::Input("No media stream found".into()));
        }
        Ok(f)
    }
}
pub fn local_path(path: &Path) -> Result<PathBuf> {
    let p = std::fs::canonicalize(path)?;
    #[cfg(windows)]
    {
        let s = p.as_os_str().to_string_lossy();
        if let Some(s) = s.strip_prefix("\\\\?\\UNC\\") {
            return Ok(PathBuf::from(format!("\\\\{s}")));
        }
        if let Some(s) = s.strip_prefix("\\\\?\\") {
            return Ok(PathBuf::from(s));
        }
    }
    Ok(p)
}
/// Bounded magic probing pins known demuxers and prevents playlist auto-detection.
pub fn input_demuxer(path: &Path) -> Result<Option<&'static str>> {
    use std::io::Read;
    let mut b = Vec::new();
    std::fs::File::open(path)?.take(4096).read_to_end(&mut b)?;
    Ok(if b.starts_with(b"fLaC") {
        Some("flac")
    } else if b.starts_with(b"OggS") {
        Some("ogg")
    } else if b.starts_with(b"GIF8") {
        Some("gif")
    } else if b.starts_with(b"FLV") {
        Some("flv")
    } else if b.starts_with(&[0x1a, 0x45, 0xdf, 0xa3]) {
        Some("matroska")
    } else if b.starts_with(&[0x30, 0x26, 0xb2, 0x75]) {
        Some("asf")
    } else if b.len() >= 12 && &b[4..8] == b"ftyp" {
        Some("mov")
    } else if b.len() >= 12 && &b[..4] == b"RIFF" && &b[8..12] == b"WAVE" {
        Some("wav")
    } else if b.len() >= 12 && &b[..4] == b"RIFF" && &b[8..12] == b"AVI " {
        Some("avi")
    } else if b.len() >= 12 && &b[..4] == b"FORM" {
        Some("aiff")
    } else if b.starts_with(b"ID3") {
        Some("mp3")
    } else {
        None
    })
}
pub fn pin_demuxer(args: &mut Vec<OsString>, input: &Path) -> Result<()> {
    if let Some(f) = input_demuxer(input)? {
        let index = args
            .iter()
            .position(|a| a == "-i")
            .ok_or_else(|| Error::Usage("Media input argument".into()))?;
        args.splice(index..index, ["-f".into(), f.into()]);
    }
    Ok(())
}
pub fn probe(manager: &EngineManager, path: &Path, cancel: &AtomicBool) -> Result<MediaInfo> {
    probe_inner(manager, path, cancel, false)
}
pub fn probe_counted(
    manager: &EngineManager,
    path: &Path,
    cancel: &AtomicBool,
) -> Result<MediaInfo> {
    probe_inner(manager, path, cancel, true)
}
fn probe_inner(
    manager: &EngineManager,
    path: &Path,
    cancel: &AtomicBool,
    count: bool,
) -> Result<MediaInfo> {
    let mut spec = ProcessSpec::new(manager.require(EngineId::Ffprobe)?);
    spec.timeout = Duration::from_secs(30);
    spec.output_limit = 4 * 1024 * 1024;
    spec.args = [
        "-v",
        "error",
        "-probesize",
        "5000000",
        "-analyzeduration",
        "5000000",
        "-threads",
        "1",
        "-show_format",
        "-show_streams",
        "-of",
        "json",
        "-protocol_whitelist",
        "file",
        "-i",
    ]
    .map(OsString::from)
    .into();
    if count {
        spec.args.insert(0, "-count_packets".into());
        spec.timeout = Duration::from_secs(3600);
    }
    pin_demuxer(&mut spec.args, path)?;
    spec.args.push(local_path(path)?.into_os_string());
    let result = run_process(&spec, cancel, &|_| {})?;
    let mut info: MediaInfo = serde_json::from_slice(&result.stdout)
        .map_err(|e| Error::Input(format!("ffprobe JSON: {e}")))?;
    info.format
        .tags
        .retain(|k, _| matches!(k.as_str(), "major_brand" | "ENCODER"));
    if info
        .format
        .format_name
        .as_deref()
        .is_some_and(|n| n.starts_with("matroska"))
    {
        use std::io::Read;
        let mut b = Vec::new();
        std::fs::File::open(path)?.take(4096).read_to_end(&mut b)?;
        if b.windows(4).any(|w| w == b"webm") {
            info.format.format_name = Some("webm".into());
        }
    }
    info.detected_format()?;
    Ok(info)
}
pub fn looks_like_media(b: &[u8]) -> bool {
    if b.starts_with(&[0xff, 0xfe]) || b.starts_with(&[0xfe, 0xff]) {
        return false;
    }
    b.starts_with(b"fLaC")
        || b.starts_with(b"ID3")
        || b.starts_with(b"OggS")
        || b.starts_with(b"FLV")
        || b.starts_with(b"GIF8")
        || b.starts_with(&[0x1a, 0x45, 0xdf, 0xa3])
        || b.starts_with(&[0x30, 0x26, 0xb2, 0x75, 0x8e, 0x66, 0xcf, 0x11])
        || b.starts_with(&[0, 0, 1, 0xba])
        || b.starts_with(&[0, 0, 1, 0xb3])
        || b.len() > 376 && b[0] == 0x47 && b[188] == 0x47 && b[376] == 0x47
        || b.len() >= 12
            && (&b[4..8] == b"ftyp"
                || &b[..4] == b"RIFF" && (&b[8..12] == b"WAVE" || &b[8..12] == b"AVI ")
                || &b[..4] == b"FORM" && (&b[8..12] == b"AIFF" || &b[8..12] == b"AIFC"))
        || b.len() >= 2 && b[0] == 0xff && b[1] & 0xe0 == 0xe0 && b[1] != 0xd8
}

pub fn verify_timing(source: &MediaInfo, out: &MediaInfo) -> Result<()> {
    if source.duration() > 0. && out.duration() > 0. {
        let tolerance = (0.3 + source.duration() * 0.0005).min(2.);
        if (source.duration() - out.duration()).abs() <= tolerance {
            return Ok(());
        }
        return Err(Error::Verification(
            "Media duration exceeds capped tolerance".into(),
        ));
    }
    let counts = |info: &MediaInfo| {
        info.streams
            .iter()
            .filter(|s| matches!(s.codec_type.as_deref(), Some("video" | "audio")))
            .map(|s| {
                s.nb_read_packets
                    .as_ref()
                    .or(s.nb_frames.as_ref())
                    .and_then(|n| n.parse::<u64>().ok())
                    .filter(|n| *n > 0)
            })
            .collect::<Option<Vec<_>>>()
    };
    if let (Some(a), Some(b)) = (counts(source), counts(out))
        && !a.is_empty()
        && a == b
    {
        return Ok(());
    }
    Err(Error::Verification(
        "Unknown duration: matching packet/frame counts required".into(),
    ))
}
