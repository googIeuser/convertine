use super::{Catalog, MediaInfo, MediaOptions, Mode, profile};
use crate::{Error, Format, Result};
use serde::Serialize;
#[derive(Debug, Clone, Serialize)]
pub struct Plan {
    pub mode: Mode,
    pub mapped: Vec<u32>,
    pub dropped: Vec<u32>,
    pub video_codec: String,
    pub audio_codec: String,
    pub muxer: String,
    pub subtitles: Vec<u32>,
    pub notice: String,
}
pub fn compatible(codec: &str, to: Format, video: bool) -> bool {
    use Format::*;
    match to {
        Mkv => true,
        Mp4 | Mov => {
            if video {
                matches!(codec, "h264" | "hevc" | "av1" | "mpeg4" | "mjpeg")
            } else {
                matches!(codec, "aac" | "alac" | "mp3")
            }
        }
        Webm => {
            if video {
                matches!(codec, "vp8" | "vp9" | "av1")
            } else {
                matches!(codec, "opus" | "vorbis")
            }
        }
        Avi => {
            if video {
                matches!(codec, "mpeg4" | "mjpeg" | "h264")
            } else {
                matches!(codec, "mp3" | "pcm_s16le")
            }
        }
        Wmv | Wma => {
            if video {
                matches!(codec, "wmv1" | "wmv2" | "wmv3")
            } else {
                matches!(codec, "wmav1" | "wmav2")
            }
        }
        Flv => {
            if video {
                matches!(codec, "h264" | "flv1")
            } else {
                matches!(codec, "aac" | "mp3")
            }
        }
        Mpeg => {
            if video {
                matches!(codec, "mpeg1video" | "mpeg2video")
            } else {
                matches!(codec, "mp2" | "mp3")
            }
        }
        Ts => {
            if video {
                matches!(codec, "h264" | "hevc" | "mpeg2video")
            } else {
                matches!(codec, "aac" | "mp2" | "mp3" | "ac3")
            }
        }
        Mp3 => codec == "mp3",
        Aac | M4a => codec == "aac",
        Alac => codec == "alac",
        Flac => codec == "flac",
        Ogg => codec == "vorbis",
        Opus => codec == "opus",
        Wav => codec.starts_with("pcm_"),
        Aiff => matches!(codec, "pcm_s16be" | "pcm_s24be" | "pcm_s32be"),
        _ => false,
    }
}
pub fn plan(info: &MediaInfo, to: Format, o: &MediaOptions, c: &Catalog) -> Result<Plan> {
    o.validate()?;
    if ["_nvenc", "_qsv", "_amf"]
        .iter()
        .any(|suffix| o.video_codec.ends_with(suffix))
        && !crate::distribution::hardware_allowed()?
    {
        return Err(Error::Unsupported(
            "Hardware encoding is disabled in Settings".into(),
        ));
    }
    let profile = profile(to).ok_or_else(|| Error::Unsupported("Media target".into()))?;
    if !c.supports(to) {
        return Err(Error::Unsupported(format!(
            "FFmpeg muxer/encoder missing: {to:?}"
        )));
    }
    if (to.is_video() || to == Format::Frames) && info.video().is_none()
        || to.is_audio() && info.audio().is_none()
    {
        return Err(Error::Unsupported(
            "Required audio/video stream is missing for this target".into(),
        ));
    }
    if let Some(i) = o.audio_stream
        && !info
            .streams
            .iter()
            .any(|s| s.index == i && s.codec_type.as_deref() == Some("audio"))
    {
        return Err(Error::Usage("Selected audio stream not found".into()));
    }
    let a = o
        .audio_stream
        .and_then(|i| info.streams.iter().find(|s| s.index == i))
        .or_else(|| info.audio());
    let v = info.video();
    let filtered = o.width.is_some()
        || o.fps.is_some()
        || o.loudness
        || o.sample_rate.is_some()
        || o.channels.is_some()
        || o.bitrate_kbps.is_some()
        || o.video_codec != "auto"
        || o.audio_codec != "auto"
        || o.crf != 23
        || o.audio_bitrate_kbps != 192;
    let copy = !filtered
        && to != Format::Gif
        && to != Format::Frames
        && (!to.is_video()
            || v.and_then(|s| s.codec_name.as_deref())
                .is_some_and(|v| compatible(v, to, true)))
        && a.and_then(|s| s.codec_name.as_deref())
            .is_none_or(|a| compatible(a, to, false));
    if o.mode == Mode::Remux && !copy {
        return Err(Error::Unsupported(
            "This codec/target or filter is incompatible with remux; choose transcode".into(),
        ));
    }
    let mode = if copy && o.mode != Mode::Transcode {
        Mode::Remux
    } else {
        Mode::Transcode
    };
    let video_codec = if to == Format::Frames {
        if o.frames_jpeg { "mjpeg" } else { "png" }.into()
    } else if to == Format::Gif {
        "gif".into()
    } else if to.is_audio() {
        String::new()
    } else if mode == Mode::Remux {
        v.and_then(|s| s.codec_name.clone()).unwrap_or_default()
    } else if o.video_codec == "auto" {
        profile.video.to_string()
    } else {
        o.video_codec.clone()
    };
    let audio_codec = if matches!(to, Format::Frames | Format::Gif) || a.is_none() {
        String::new()
    } else if mode == Mode::Remux {
        a.and_then(|s| s.codec_name.clone()).unwrap_or_default()
    } else if o.audio_codec == "auto" {
        profile.audio.to_string()
    } else {
        o.audio_codec.clone()
    };
    for codec in [&video_codec, &audio_codec] {
        if mode == Mode::Transcode && !codec.is_empty() && !c.encoders.contains(codec) {
            return Err(Error::Unsupported(format!("Unavailable encoder: {codec}")));
        }
    }
    let requested_video = encoder_codec(&video_codec);
    if mode == Mode::Transcode && matches!(requested_video, "h264" | "hevc") && o.crf > 51 {
        return Err(Error::Usage("H.264/H.265 CRF 0–51".into()));
    }
    let requested_audio = encoder_codec(&audio_codec);
    if mode == Mode::Transcode
        && (to.is_video() && to != Format::Gif && !compatible(requested_video, to, true)
            || to != Format::Gif
                && to != Format::Frames
                && !audio_codec.is_empty()
                && !compatible(requested_audio, to, false))
    {
        return Err(Error::Unsupported(
            "Encoder is incompatible with target container".into(),
        ));
    }
    if mode == Mode::Transcode && !audio_codec.is_empty() {
        let limits = match encoder_codec(&audio_codec) {
            "mp3" => (8, 320),
            "opus" => (8, 510),
            "vorbis" => (32, 500),
            "aac" => (8, 512),
            "wmav2" => (24, 384),
            "mp2" => (32, 384),
            _ => (8, 1536),
        };
        if !(limits.0..=limits.1).contains(&o.audio_bitrate_kbps) {
            return Err(Error::Usage(format!(
                "{audio_codec}: bitrate {}–{} kbps",
                limits.0, limits.1
            )));
        }
        if encoder_codec(&audio_codec) == "opus"
            && o.sample_rate
                .is_some_and(|n| !matches!(n, 8000 | 12000 | 16000 | 24000 | 48000))
        {
            return Err(Error::Usage(
                "Opus sample rate must be 8000/12000/16000/24000/48000 Hz".into(),
            ));
        }
        if encoder_codec(&audio_codec) == "wmav2" && o.channels.is_some_and(|n| n > 2) {
            return Err(Error::Usage("WMA: at most 2 channels".into()));
        }
    }
    let subtitles = if o.subtitle_copy {
        info.streams
            .iter()
            .filter(|s| {
                s.codec_type.as_deref() == Some("subtitle")
                    && match to {
                        Format::Mkv => true,
                        Format::Mp4 | Format::Mov => s.codec_name.as_deref() == Some("mov_text"),
                        Format::Webm => s.codec_name.as_deref() == Some("webvtt"),
                        _ => false,
                    }
            })
            .map(|s| s.index)
            .collect()
    } else {
        vec![]
    };
    let mut mapped = Vec::new();
    if mode == Mode::Remux {
        for stream in &info.streams {
            let keep = match stream.codec_type.as_deref() {
                Some("video") => {
                    to.is_video()
                        && stream
                            .codec_name
                            .as_deref()
                            .is_some_and(|c| compatible(c, to, true))
                }
                Some("audio") => {
                    if to.is_audio() || o.audio_stream.is_some() {
                        a.is_some_and(|a| a.index == stream.index)
                    } else {
                        stream
                            .codec_name
                            .as_deref()
                            .is_some_and(|c| compatible(c, to, false))
                    }
                }
                Some("subtitle") => subtitles.contains(&stream.index),
                _ => false,
            };
            if keep {
                mapped.push(stream.index);
            }
        }
    }
    if mode != Mode::Remux {
        if (to.is_video() || to == Format::Frames)
            && let Some(v) = v
        {
            mapped.push(v.index);
        }
        if !matches!(to, Format::Gif | Format::Frames)
            && let Some(a) = a
        {
            mapped.push(a.index);
        }
        mapped.extend(&subtitles);
    }
    // Cover pictures are ancillary metadata, not an audio/video programme.
    if matches!(to, Format::Flac | Format::Alac | Format::Mp3) {
        mapped.extend(
            info.streams
                .iter()
                .filter(|s| s.attached_picture())
                .map(|s| s.index),
        );
    }
    let dropped = info
        .streams
        .iter()
        .filter(|s| !mapped.contains(&s.index) && !s.attached_picture())
        .map(|s| s.index)
        .collect::<Vec<_>>();
    let notice = if !dropped.is_empty() {
        format!("Dropped streams: {dropped:?}; not lossless because not all streams are preserved.")
    } else {
        String::new()
    };
    Ok(Plan {
        mode,
        mapped,
        dropped,
        video_codec,
        audio_codec,
        muxer: profile.muxer.into(),
        subtitles,
        notice,
    })
}
pub fn encoder_codec(encoder: &str) -> &str {
    match encoder {
        "libx264" | "h264_nvenc" | "h264_qsv" | "h264_amf" => "h264",
        "libx265" | "hevc_nvenc" | "hevc_qsv" | "hevc_amf" => "hevc",
        "libaom-av1" | "libsvtav1" | "av1_nvenc" | "av1_qsv" | "av1_amf" => "av1",
        "libvpx-vp9" => "vp9",
        "libmp3lame" => "mp3",
        "libopus" => "opus",
        "libvorbis" => "vorbis",
        "flv" => "flv1",
        other => other,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn sample() -> MediaInfo {
        serde_json::from_value(serde_json::json!({"format":{"format_name":"mov,mp4","duration":"1"},"streams":[{"index":0,"codec_type":"video","codec_name":"h264","width":64,"height":64},{"index":1,"codec_type":"audio","codec_name":"aac"}]})).unwrap()
    }
    #[test]
    fn remux_does_not_require_an_encoder() {
        let c = Catalog {
            encoders: Default::default(),
            muxers: ["mp4".into()].into(),
            hardware: Default::default(),
            fingerprint: String::new(),
            checked: 0,
        };
        assert_eq!(
            plan(&sample(), Format::Mp4, &MediaOptions::default(), &c)
                .unwrap()
                .mode,
            Mode::Remux
        );
    }
    #[test]
    fn format_parameters_are_validated_before_encoding() {
        let c = Catalog {
            encoders: ["libx264".into(), "aac".into()].into(),
            muxers: ["mp4".into()].into(),
            hardware: Default::default(),
            fingerprint: String::new(),
            checked: 0,
        };
        let o = MediaOptions {
            mode: Mode::Transcode,
            crf: 60,
            ..Default::default()
        };
        assert!(matches!(
            plan(&sample(), Format::Mp4, &o, &c),
            Err(Error::Usage(_))
        ));
    }
}
