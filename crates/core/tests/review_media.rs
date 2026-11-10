mod support;
use convertine_core::{external::*, *};
use std::{fs, path::Path, sync::atomic::AtomicBool};
fn manager() -> EngineManager {
    EngineManager::new(external::EngineManager::default_root().unwrap())
}
fn fixture(path: &Path, odd: bool) {
    let m = manager();
    let mut p = ProcessSpec::new(m.require(EngineId::Ffmpeg).unwrap());
    p.args = [
        "-v",
        "error",
        "-f",
        "lavfi",
        "-i",
        if odd {
            "testsrc=size=321x241:rate=10:duration=1"
        } else {
            "testsrc2=size=128x96:rate=10:duration=1"
        },
        "-f",
        "lavfi",
        "-i",
        "sine=frequency=440:duration=1",
        "-f",
        "lavfi",
        "-i",
        "sine=frequency=880:duration=1",
        "-map",
        "0:v",
        "-map",
        "1:a",
        "-map",
        "2:a",
        "-c:v",
        if odd { "ffv1" } else { "libx264" },
        "-c:a",
        "aac",
        "-threads",
        "1",
    ]
    .map(Into::into)
    .to_vec();
    p.args.push(path.as_os_str().into());
    run_process(&p, &AtomicBool::new(false), &|_| {}).unwrap();
}
#[test]
fn m1_remux_preserves_two_audio_tracks() {
    let d = tempfile::tempdir().unwrap();
    let input = d.path().join("multi.mkv");
    fixture(&input, false);
    let r = convert(
        &Request {
            inputs: vec![input],
            to: Format::Mp4,
            output_dir: d.path().join("out"),
            options: Options::default(),
            conflict: Conflict::Rename,
        },
        &AtomicBool::new(false),
    )
    .unwrap();
    let info = media::probe(&manager(), &r.output, &AtomicBool::new(false)).unwrap();
    assert_eq!(
        info.streams
            .iter()
            .filter(|s| s.codec_type.as_deref() == Some("audio"))
            .count(),
        2
    );
    assert!(r.lossless);
}
#[test]
fn l5_odd_video_transcodes() {
    let d = tempfile::tempdir().unwrap();
    let input = d.path().join("odd.mkv");
    fixture(&input, true);
    let r = convert(
        &Request {
            inputs: vec![input],
            to: Format::Mp4,
            output_dir: d.path().join("out"),
            options: Options::default(),
            conflict: Conflict::Rename,
        },
        &AtomicBool::new(false),
    )
    .unwrap();
    let info = media::probe(&manager(), &r.output, &AtomicBool::new(false)).unwrap();
    assert_eq!(
        (info.video().unwrap().width, info.video().unwrap().height),
        (Some(320), Some(240))
    );
}
#[test]
fn l1_protocols_and_l6_legacy_quality_are_explicit() {
    let d = tempfile::tempdir().unwrap();
    let input = d.path().join("input.mkv");
    fs::write(&input, b"fixture").unwrap();
    let info:media::MediaInfo=serde_json::from_value(serde_json::json!({"format":{"duration":"1"},"streams":[{"index":0,"codec_type":"video","codec_name":"h264","width":128,"height":96}]})).unwrap();
    let c = media::Catalog::discover(&manager(), &AtomicBool::new(false)).unwrap();
    for to in [Format::Avi, Format::Wmv, Format::Flv, Format::Mpeg] {
        let o = media::MediaOptions {
            mode: media::Mode::Transcode,
            ..Default::default()
        };
        let plan = media::plan(&info, to, &o, &c).unwrap();
        let argv = media::argv(&input, &d.path().join("out"), to, &o, &plan, &info, 2).unwrap();
        let a = argv.iter().map(|s| s.to_string_lossy()).collect::<Vec<_>>();
        assert!(a.windows(2).any(|w| w == ["-protocol_whitelist", "file"]));
        assert!(a.iter().any(|s| s == "-q:v" || s == "-b:v"));
    }
}
#[test]
fn m6_duration_is_capped_and_unknown_requires_counts() {
    let a: media::MediaInfo =
        serde_json::from_value(serde_json::json!({"format":{"duration":"7200"},"streams":[]}))
            .unwrap();
    let b: media::MediaInfo =
        serde_json::from_value(serde_json::json!({"format":{"duration":"7100"},"streams":[]}))
            .unwrap();
    assert!(media::verify_timing(&a, &b).is_err());
    let a: media::MediaInfo = serde_json::from_value(
        serde_json::json!({"streams":[{"index":0,"codec_type":"video","nb_read_packets":"10"}]}),
    )
    .unwrap();
    let b: media::MediaInfo = serde_json::from_value(
        serde_json::json!({"streams":[{"index":0,"codec_type":"video","nb_read_packets":"9"}]}),
    )
    .unwrap();
    assert!(media::verify_timing(&a, &b).is_err());
    assert!(media::verify_timing(&a, &a).is_ok());
    assert!(
        media::verify_timing(&media::MediaInfo::default(), &media::MediaInfo::default()).is_err()
    );
}

#[test]
fn m1_remux_audio_extraction_reports_dropped_video_as_not_lossless() {
    let d = tempfile::tempdir().unwrap();
    let input = d.path().join("lossless-audio.mkv");
    let mut spec =
        external::ProcessSpec::new(manager().require(external::EngineId::Ffmpeg).unwrap());
    spec.args = [
        "-v",
        "error",
        "-f",
        "lavfi",
        "-i",
        "testsrc2=size=64x48:rate=10:duration=0.3",
        "-f",
        "lavfi",
        "-i",
        "sine=frequency=440:duration=0.3",
        "-c:v",
        "libx264",
        "-c:a",
        "flac",
        "-threads",
        "1",
    ]
    .map(Into::into)
    .to_vec();
    spec.args.push(input.as_os_str().into());
    external::run_process(&spec, &AtomicBool::new(false), &|_| {}).unwrap();
    let result = convert(
        &Request {
            inputs: vec![input],
            to: Format::Flac,
            output_dir: d.path().join("out"),
            options: Options::default(),
            conflict: Conflict::Rename,
        },
        &AtomicBool::new(false),
    )
    .unwrap();
    assert!(!result.lossless);
    assert!(result.message.contains("Dropped streams"));
}

#[test]
fn p4_transcode_pcm_video_extraction_is_not_overall_lossless() {
    let d = tempfile::tempdir().unwrap();
    let input = d.path().join("lossless-audio.mkv");
    let mut spec =
        external::ProcessSpec::new(manager().require(external::EngineId::Ffmpeg).unwrap());
    spec.args = [
        "-v",
        "error",
        "-f",
        "lavfi",
        "-i",
        "testsrc2=size=64x48:rate=10:duration=0.3",
        "-f",
        "lavfi",
        "-i",
        "sine=frequency=440:duration=0.3",
        "-map",
        "0:v",
        "-map",
        "1:a",
        "-map",
        "1:a",
        "-c:v",
        "libx264",
        "-c:a",
        "pcm_s16le",
        "-threads",
        "1",
    ]
    .map(Into::into)
    .to_vec();
    spec.args.push(input.as_os_str().into());
    external::run_process(&spec, &AtomicBool::new(false), &|_| {}).unwrap();
    let result = convert(
        &Request {
            inputs: vec![input],
            to: Format::Flac,
            output_dir: d.path().join("out"),
            options: Options::default(),
            conflict: Conflict::Rename,
        },
        &AtomicBool::new(false),
    )
    .unwrap();
    assert!(!result.lossless);
    assert!(result.message.contains("Dropped streams"));
}

fn ffmpeg_fixture(args: &[&str]) {
    let mut spec = ProcessSpec::new(manager().require(EngineId::Ffmpeg).unwrap());
    spec.args = args.iter().map(Into::into).collect();
    run_process(&spec, &AtomicBool::new(false), &|_| {}).unwrap();
}
#[test]
fn extracts_shorter_audio_stream_from_video() {
    let d = tempfile::tempdir().unwrap();
    let input = d.path().join("short.mkv");
    ffmpeg_fixture(&[
        "-v",
        "error",
        "-f",
        "lavfi",
        "-i",
        "testsrc2=size=64x48:rate=10:duration=4",
        "-f",
        "lavfi",
        "-i",
        "sine=duration=1",
        "-c:v",
        "libx264",
        "-c:a",
        "aac",
        "-threads",
        "1",
        input.to_str().unwrap(),
    ]);
    let r = convert(
        &Request {
            inputs: vec![input],
            to: Format::Mp3,
            output_dir: d.path().join("out"),
            options: Options::default(),
            conflict: Conflict::Rename,
        },
        &AtomicBool::new(false),
    )
    .unwrap();
    let out = media::probe(&manager(), &r.output, &AtomicBool::new(false)).unwrap();
    assert!((out.duration() - 1.02).abs() < 0.1);
}
#[test]
fn lossless_audio_accepts_attached_cover_art() {
    let d = tempfile::tempdir().unwrap();
    let cover = d.path().join("cover.png");
    image::DynamicImage::new_rgb8(16, 16).save(&cover).unwrap();
    let input = d.path().join("cover.m4a");
    ffmpeg_fixture(&[
        "-v",
        "error",
        "-f",
        "lavfi",
        "-i",
        "sine=duration=1",
        "-i",
        cover.to_str().unwrap(),
        "-map",
        "0:a",
        "-map",
        "1:v",
        "-c:a",
        "alac",
        "-c:v",
        "copy",
        "-disposition:v",
        "attached_pic",
        input.to_str().unwrap(),
    ]);
    let r = convert(
        &Request {
            inputs: vec![input],
            to: Format::Flac,
            output_dir: d.path().join("out"),
            options: Options {
                lossless: true,
                ..Options::default()
            },
            conflict: Conflict::Rename,
        },
        &AtomicBool::new(false),
    )
    .unwrap();
    assert!(r.lossless);
}
