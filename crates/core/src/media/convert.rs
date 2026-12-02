use super::{Catalog, MediaInfo, MediaOptions, Mode, Plan, encoder_codec, local_path, plan, probe};
use crate::{Conversion, Error, Format, Request, Result, ThreadBudget, external::*, staging};
use std::{
    ffi::OsString,
    fs,
    path::Path,
    sync::{
        Condvar, Mutex,
        atomic::{AtomicBool, AtomicU8, Ordering},
    },
    time::Duration,
};
static HEAVY: (Mutex<bool>, Condvar) = (Mutex::new(false), Condvar::new());
struct Heavy;
impl Heavy {
    fn acquire(cancel: &AtomicBool) -> Result<Self> {
        let mut busy = HEAVY
            .0
            .lock()
            .map_err(|_| Error::Input("Video job lock".into()))?;
        while *busy {
            if cancel.load(Ordering::Acquire) {
                return Err(Error::Cancelled);
            }
            busy = HEAVY
                .1
                .wait_timeout(busy, Duration::from_millis(50))
                .map_err(|_| Error::Input("Video job lock".into()))?
                .0;
        }
        *busy = true;
        Ok(Self)
    }
}
impl Drop for Heavy {
    fn drop(&mut self) {
        if let Ok(mut busy) = HEAVY.0.lock() {
            *busy = false;
            HEAVY.1.notify_all();
        }
    }
}
fn selected_audio<'a>(info: &'a MediaInfo, o: &MediaOptions) -> Option<&'a super::Stream> {
    o.audio_stream
        .and_then(|i| info.streams.iter().find(|s| s.index == i))
        .or_else(|| info.audio())
}
pub fn pcm_md5(manager: &EngineManager, path: &Path, cancel: &AtomicBool) -> Result<String> {
    pcm_md5_stream(manager, path, None, cancel)
}
pub fn pcm_md5_stream(
    manager: &EngineManager,
    path: &Path,
    stream: Option<u32>,
    cancel: &AtomicBool,
) -> Result<String> {
    let mut s = ProcessSpec::new(manager.require(EngineId::Ffmpeg)?);
    s.timeout = Duration::from_secs(3600);
    s.output_limit = 65536;
    s.args = [
        "-v",
        "error",
        "-threads",
        "1",
        "-protocol_whitelist",
        "file",
        "-i",
    ]
    .map(Into::into)
    .into();
    super::pin_demuxer(&mut s.args, path)?;
    s.args.push(local_path(path)?.into_os_string());
    let map = stream.map_or_else(|| "0:a:0".to_owned(), |i| format!("0:{i}"));
    s.args
        .extend(["-map", &map, "-vn", "-c:a", "pcm_s32le", "-f", "md5", "-"].map(Into::into));
    let out = run_process(&s, cancel, &|_| {})?;
    let text = String::from_utf8_lossy(&out.stdout).trim().to_owned();
    if !text.starts_with("MD5=") {
        return Err(Error::Verification("PCM hash output".into()));
    }
    Ok(text)
}
fn push(args: &mut Vec<OsString>, items: &[&str]) {
    args.extend(items.iter().map(Into::into));
}
pub fn argv(
    input: &Path,
    output: &Path,
    to: Format,
    o: &MediaOptions,
    p: &Plan,
    info: &MediaInfo,
    threads: usize,
) -> Result<Vec<OsString>> {
    let mut a = Vec::new();
    push(
        &mut a,
        &[
            "-hide_banner",
            "-loglevel",
            "warning",
            "-nostdin",
            "-y",
            "-threads",
            &threads.to_string(),
            "-filter_threads",
            &threads.to_string(),
            "-filter_complex_threads",
            &threads.to_string(),
            "-protocol_whitelist",
            "file",
            "-i",
        ],
    );
    super::pin_demuxer(&mut a, input)?;
    a.push(local_path(input)?.into_os_string());
    push(
        &mut a,
        &["-map_metadata", if o.metadata_keep { "0" } else { "-1" }],
    );
    if !o.metadata_keep {
        push(&mut a, &["-map_metadata:s", "-1", "-map_chapters", "-1"]);
    }
    if p.mode == Mode::Remux {
        for i in &p.mapped {
            push(&mut a, &["-map", &format!("0:{i}")]);
        }
    }
    if p.mode != Mode::Remux && (to.is_video() || to == Format::Frames) {
        push(&mut a, &["-map", "0:v:0"]);
    }
    if p.mode != Mode::Remux
        && to != Format::Gif
        && to != Format::Frames
        && let Some(audio) = selected_audio(info, o)
    {
        push(&mut a, &["-map", &format!("0:{}", audio.index)]);
    }
    if p.mode != Mode::Remux && to.is_audio() {
        for picture in info
            .streams
            .iter()
            .filter(|s| s.attached_picture() && p.mapped.contains(&s.index))
        {
            push(
                &mut a,
                &[
                    "-map",
                    &format!("0:{}", picture.index),
                    "-c:v",
                    "copy",
                    "-disposition:v",
                    "attached_pic",
                ],
            );
        }
    }
    for subtitle in p.subtitles.iter().filter(|_| p.mode != Mode::Remux) {
        push(&mut a, &["-map", &format!("0:{subtitle}")]);
    }
    if !p.subtitles.is_empty() {
        push(&mut a, &["-c:s", "copy"]);
    }
    if p.mode == Mode::Remux {
        push(&mut a, &["-c", "copy"]);
    } else {
        if to == Format::Gif {
            // One real palette pass and palette application; no fake GIF extension.
            let scale = o.width.zip(o.height).map_or(String::new(), |(w, h)| {
                format!(",scale={w}:{h}:flags=lanczos")
            });
            push(
                &mut a,
                &[
                    "-filter_complex",
                    &format!(
                        "[0:v:0]fps={}{} ,split[a][b];[a]palettegen[p];[b][p]paletteuse[v]",
                        o.fps.unwrap_or(10.0),
                        scale
                    ),
                    "-map",
                    "[v]",
                    "-an",
                ],
            );
            // The filtered output replaces the earlier raw-video map.
            let pos = a.windows(2).position(|w| w[0] == "-map" && w[1] == "0:v:0");
            if let Some(pos) = pos {
                a.drain(pos..pos + 2);
            }
        } else if to == Format::Frames {
            let scale = o
                .width
                .zip(o.height)
                .map_or(String::new(), |(w, h)| format!(",scale={w}:{h}"));
            push(
                &mut a,
                &[
                    "-vf",
                    &format!("fps={}{}", o.frames_fps, scale),
                    "-an",
                    "-c:v",
                    if o.frames_jpeg { "mjpeg" } else { "png" },
                ],
            );
        } else if to.is_video() {
            push(
                &mut a,
                &["-c:v", &p.video_codec, "-threads", &threads.to_string()],
            );
            let codec = encoder_codec(&p.video_codec);
            if matches!(codec, "h264" | "hevc" | "av1" | "vp9") {
                if let Some(rate) = o.bitrate_kbps {
                    push(&mut a, &["-b:v", &format!("{rate}k")]);
                } else if p.video_codec.contains("nvenc") {
                    push(&mut a, &["-cq", &o.crf.to_string()]);
                } else if p.video_codec.contains("qsv") {
                    push(&mut a, &["-global_quality", &o.crf.to_string()]);
                } else if p.video_codec.contains("amf") {
                    push(
                        &mut a,
                        &["-qp_i", &o.crf.to_string(), "-qp_p", &o.crf.to_string()],
                    );
                } else {
                    if matches!(codec, "h264" | "hevc") && o.crf > 51 {
                        return Err(Error::Usage("H.264/H.265 CRF 0–51".into()));
                    }
                    push(&mut a, &["-crf", &o.crf.to_string()]);
                }
            }
            if matches!(
                p.video_codec.as_str(),
                "mpeg4" | "wmv2" | "flv" | "mpeg2video"
            ) {
                if let Some(rate) = o.bitrate_kbps {
                    push(&mut a, &["-b:v", &format!("{rate}k")]);
                } else {
                    push(
                        &mut a,
                        &["-q:v", &(1 + u32::from(o.crf) * 30 / 63).to_string()],
                    );
                }
            }
            if p.video_codec == "libx264" {
                push(&mut a, &["-preset", "medium"]);
            }
            if p.video_codec == "libx265" {
                push(
                    &mut a,
                    &["-x265-params", &format!("pools={threads}:frame-threads=1")],
                );
            }
            if p.video_codec == "libaom-av1" {
                push(&mut a, &["-cpu-used", "6"]);
            }
            push(&mut a, &["-pix_fmt", "yuv420p"]);
            if let Some((w, h)) = o.width.zip(o.height) {
                push(&mut a, &["-vf", &format!("scale={w}:{h}")]);
            } else if info.video().is_some_and(|s| {
                s.width.is_some_and(|w| w % 2 == 1) || s.height.is_some_and(|h| h % 2 == 1)
            }) {
                push(&mut a, &["-vf", "scale=trunc(iw/2)*2:trunc(ih/2)*2"]);
            }
            if let Some(fps) = o.fps {
                push(&mut a, &["-r", &fps.to_string()]);
            }
        }
        if to != Format::Gif && to != Format::Frames && info.audio().is_some() {
            let mut codec = p.audio_codec.clone();
            let bits = selected_audio(info, o)
                .and_then(|s| {
                    s.bits_per_raw_sample
                        .as_deref()
                        .and_then(|n| n.parse::<u32>().ok())
                        .or(s.bits_per_sample)
                })
                .unwrap_or(16);
            if o.audio_codec == "auto" && matches!(to, Format::Wav | Format::Aiff) && bits > 16 {
                codec = format!(
                    "pcm_s{}{}",
                    if bits > 24 { 32 } else { 24 },
                    if to == Format::Aiff { "be" } else { "le" }
                );
            }
            push(&mut a, &["-c:a", &codec]);
            if !matches!(encoder_codec(&codec), "flac" | "alac") && !codec.starts_with("pcm_") {
                push(&mut a, &["-b:a", &format!("{}k", o.audio_bitrate_kbps)]);
            }
            if bits > 16 && matches!(to, Format::Flac | Format::Alac) {
                push(&mut a, &["-sample_fmt", "s32p"]);
                if to == Format::Flac {
                    a.pop();
                    a.push("s32".into());
                }
            }
            if let Some(rate) = o.sample_rate {
                push(&mut a, &["-ar", &rate.to_string()]);
            }
            if let Some(channels) = o.channels {
                push(&mut a, &["-ac", &channels.to_string()]);
            }
            if o.loudness {
                push(&mut a, &["-af", "loudnorm=I=-16:TP=-1.5:LRA=11"]);
            }
        }
    }
    push(
        &mut a,
        &[
            "-threads",
            &threads.to_string(),
            "-stats_period",
            &(info.duration() / 1000.0).clamp(0.25, 10.0).to_string(),
            "-progress",
            "pipe:1",
            "-nostats",
            "-f",
            &p.muxer,
        ],
    );
    a.push(output.as_os_str().into());
    Ok(a)
}
fn verify(
    manager: &EngineManager,
    path: &Path,
    input: (&MediaInfo, &Path),
    to: Format,
    p: &Plan,
    o: &MediaOptions,
    cancel: &AtomicBool,
) -> Result<()> {
    let (source, source_path) = input;
    let out = probe(manager, path, cancel)?;
    if out.detected_format()? != to {
        return Err(Error::Verification("Output media container".into()));
    }
    if to.is_video() && out.video().is_none() || to.is_audio() && out.audio().is_none() {
        return Err(Error::Verification("Output stream type".into()));
    }
    let mut timing_source = source.clone();
    if to.is_audio()
        && let Some(audio) = selected_audio(source, o)
    {
        timing_source.format.duration = audio.duration_seconds().map(|v| v.to_string());
        // An audio-only container's duration is a valid fallback; a video
        // container's duration belongs to a different programme stream.
        if timing_source.duration() == 0. && source.video().is_none() {
            timing_source.format.duration = source.format.duration.clone();
        }
    }
    if timing_source.duration() == 0. || out.duration() == 0. {
        let mut src = super::probe_counted(manager, source_path, cancel)?;
        src.streams.retain(|s| {
            if p.mode == Mode::Remux {
                p.mapped.contains(&s.index)
            } else {
                (to.is_video() && Some(s.index) == source.video().map(|v| v.index))
                    || Some(s.index) == selected_audio(source, o).map(|a| a.index)
            }
        });
        super::verify_timing(&src, &super::probe_counted(manager, path, cancel)?)?;
    } else {
        super::verify_timing(&timing_source, &out)?;
    }
    if p.mode == Mode::Remux {
        let expected = source
            .streams
            .iter()
            .filter(|s| p.mapped.contains(&s.index))
            .collect::<Vec<_>>();
        if expected.len() != out.streams.len()
            || expected
                .iter()
                .zip(&out.streams)
                .any(|(a, b)| a.codec_type != b.codec_type || a.codec_name != b.codec_name)
        {
            return Err(Error::Verification("Remux stream count/codec".into()));
        }
    }
    if let Some(v) = out.video() {
        let expected = if p.mode == Mode::Remux {
            source
                .video()
                .and_then(|s| s.codec_name.as_deref())
                .unwrap_or("")
        } else {
            encoder_codec(&p.video_codec)
        };
        if to != Format::Gif && v.codec_name.as_deref() != Some(expected) {
            return Err(Error::Verification("Video codec".into()));
        }
        if let Some((w, h)) = o.width.zip(o.height)
            && (v.width != Some(w) || v.height != Some(h))
        {
            return Err(Error::Verification("Video resolution".into()));
        }
    }
    if let Some(a) = out.audio() {
        let expected = if p.mode == Mode::Remux {
            selected_audio(source, o)
                .and_then(|s| s.codec_name.as_deref())
                .unwrap_or("")
        } else {
            encoder_codec(&p.audio_codec)
        };
        if !expected.starts_with("pcm_") && a.codec_name.as_deref() != Some(expected) {
            return Err(Error::Verification("Audio codec".into()));
        }
        if let Some(rate) = o.sample_rate
            && a.sample_rate.as_deref().and_then(|s| s.parse().ok()) != Some(rate)
        {
            return Err(Error::Verification("Audio sample rate".into()));
        }
        if let Some(n) = o.channels
            && a.channels != Some(u32::from(n))
        {
            return Err(Error::Verification("Audio channels".into()));
        }
    }
    Ok(())
}
pub fn convert_media(
    req: &Request,
    cancel: &AtomicBool,
    budget: &ThreadBudget,
    workers: usize,
    progress: &(dyn Fn(u8) + Sync),
) -> Result<Conversion> {
    req.options.validate()?;
    if req.inputs.len() != 1 {
        return Err(Error::Usage("Media conversion requires one input".into()));
    }
    let source = &req.inputs[0];
    let manager = EngineManager::new(EngineManager::default_root()?);
    let catalog = Catalog::discover(&manager, cancel)?;
    let info = probe(&manager, source, cancel)?;
    let o = &req.options.media;
    let p = plan(&info, req.to, o, &catalog)?;
    let _heavy = if req.to.is_video() || req.to == Format::Frames {
        Some(Heavy::acquire(cancel)?)
    } else {
        None
    };
    let _budget = budget.acquire(workers, cancel)?;
    if let Some(v) = info.video() {
        crate::ResourceLimits::current()?.estimate(
            v.width.unwrap_or(0),
            v.height.unwrap_or(0),
            4,
            8,
        )?;
    }
    let input_bytes = fs::metadata(source)?.len();
    if input_bytes > 128 * 1024 * 1024 * 1024 {
        return Err(Error::Limit("Media input limit is 128 GiB".into()));
    }
    fs::create_dir_all(&req.output_dir)?;
    let dest = req.output_dir.join(req.output_name(req.to.extension())?);
    let (existing, skip) = staging::destination(&dest, req.conflict, &req.inputs)?;
    if skip {
        return Ok(Conversion {
            output: existing.clone(),
            input_bytes,
            output_bytes: fs::metadata(existing)?.len(),
            skipped: true,
            lossless: false,
            message: "Existing output skipped".into(),
        });
    }
    let frames = req.to == Format::Frames;
    if frames && (info.duration() <= 0.0 || info.duration() * o.frames_fps > 10000.0) {
        return Err(Error::Limit(
            "Frames requires a known duration and at most 10000 frames".into(),
        ));
    }
    let file = if frames {
        None
    } else {
        Some(staging::FileStage::new(&req.output_dir)?)
    };
    let dir = if frames {
        Some(staging::ScratchDir::new(&req.output_dir)?)
    } else {
        None
    };
    let target = if let Some(dir) = &dir {
        let parent = local_path(dir.path())?.to_string_lossy().replace('%', "%%");
        std::path::PathBuf::from(format!(
            "{parent}/frame-%06d.{}",
            if o.frames_jpeg { "jpg" } else { "png" }
        ))
    } else {
        local_path(
            file.as_ref()
                .ok_or_else(|| Error::Verification("Output stage".into()))?
                .path(),
        )?
    };
    let pcm_lossless = req.to.is_audio()
        && matches!(
            req.to,
            Format::Wav | Format::Flac | Format::Alac | Format::Aiff
        )
        && !o.loudness
        && o.channels.is_none()
        && o.sample_rate.is_none()
        && !info.audio().is_some_and(|s| {
            s.sample_fmt
                .as_deref()
                .is_some_and(|f| f.starts_with("flt") || f.starts_with("dbl"))
        });
    let lossless = p.dropped.is_empty() && (p.mode == Mode::Remux || pcm_lossless);
    if req.options.lossless && !lossless {
        return Err(Error::Unsupported(
            "Selected media encoding/filter is not lossless".into(),
        ));
    }
    let mut spec = ProcessSpec::new(manager.require(EngineId::Ffmpeg)?);
    spec.timeout = Duration::from_secs(24 * 3600);
    spec.output_limit = 4 * 1024 * 1024;
    spec.args = argv(
        source,
        &target,
        req.to,
        o,
        &p,
        &info,
        crate::current_codec_threads(),
    )?;
    spec.watch = Some(OutputWatch {
        path: dir
            .as_ref()
            .map_or_else(|| target.clone(), |d| d.path().into()),
        max_bytes: 64 * 1024 * 1024 * 1024,
        max_files: 10000,
    });
    let pending = Mutex::new(Vec::<u8>::new());
    let previous = AtomicU8::new(0);
    run_process(&spec, cancel, &|chunk| {
        if let Ok(mut b) = pending.lock() {
            b.extend_from_slice(chunk);
            while let Some(end) = b.iter().position(|c| *c == b'\n') {
                let line = String::from_utf8_lossy(&b[..end]).into_owned();
                b.drain(..=end);
                if let Some(us) = line
                    .trim()
                    .strip_prefix("out_time_us=")
                    .and_then(|n| n.parse::<f64>().ok())
                    && info.duration() > 0.0
                {
                    let n = (us / 1_000_000.0 / info.duration() * 100.0).clamp(0.0, 99.0) as u8;
                    if n > previous.load(Ordering::Acquire) {
                        previous.store(n, Ordering::Release);
                        progress(n);
                    }
                }
            }
            if b.len() > 16384 {
                b.clear();
            }
        }
    })?;
    if cancel.load(Ordering::Acquire) {
        return Err(Error::Cancelled);
    }
    let output_bytes;
    let output;
    let skipped;
    if let Some(dir) = dir {
        let mut count = 0;
        let mut bytes = 0;
        // ffmpeg autorotates by default, so portrait phone videos produce
        // frames in display orientation rather than coded orientation.
        let (expected_width, expected_height) = o.width.zip(o.height).unwrap_or_else(|| {
            let (w, h) = info.video().map_or((None, None), |s| s.display_size());
            (w.unwrap_or(0), h.unwrap_or(0))
        });
        for e in fs::read_dir(dir.path())? {
            let e = e?;
            let image = crate::detect::inspect(&e.path())?;
            if image.width != expected_width || image.height != expected_height {
                return Err(Error::Verification("Frame dimensions".into()));
            }
            crate::detect::decode(&crate::detect::read_limited(&e.path())?)?;
            count += 1;
            bytes += e.metadata()?.len();
        }
        if count == 0 || count > 10000 || f64::from(count) > info.duration() * o.frames_fps + 2.0 {
            return Err(Error::Verification("Frame count".into()));
        }
        output_bytes = bytes;
        (output, skipped) =
            staging::publish_directory(dir, &dest, req.conflict, &req.inputs, cancel)?;
    } else {
        verify(&manager, &target, (&info, source), req.to, &p, o, cancel)?;
        if pcm_lossless
            && pcm_md5_stream(&manager, source, o.audio_stream, cancel)?
                != pcm_md5(&manager, &target, cancel)?
        {
            return Err(Error::Verification("Lossless PCM MD5 mismatch".into()));
        }
        output_bytes = fs::metadata(&target)?.len();
        (output, skipped) = file
            .ok_or_else(|| Error::Verification("Output stage".into()))?
            .publish(&dest, req.conflict, &req.inputs, cancel)?;
    }
    let warning = if req.to.is_audio()
        && matches!(
            req.to,
            Format::Wav | Format::Flac | Format::Alac | Format::Aiff
        )
        && info
            .audio()
            .and_then(|a| a.codec_name.as_deref())
            .is_some_and(|c| !c.starts_with("pcm_") && !matches!(c, "flac" | "alac"))
    {
        "Lossy-to-lossless conversion does not recover lost information."
    } else {
        ""
    };
    Ok(Conversion {
        output,
        input_bytes,
        output_bytes,
        skipped,
        lossless,
        message: format!(
            "{:?}; streams/duration/codec verified. {} {} {}",
            p.mode,
            p.notice,
            warning,
            crate::LOSSLESS_NOTICE
        ),
    })
}
