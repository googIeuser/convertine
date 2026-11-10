mod support;
use convertine_core::{external::*, *};
use std::{
    fs,
    path::Path,
    sync::atomic::{AtomicBool, Ordering},
};

fn manager() -> EngineManager {
    EngineManager::new(external::EngineManager::default_root().unwrap())
}
fn fixture(path: &Path, video: bool, codec: &str) {
    let m = manager();
    let exe = m.require(EngineId::Ffmpeg).unwrap();
    let mut s = ProcessSpec::new(exe);
    let mut args = vec![
        "-hide_banner",
        "-loglevel",
        "error",
        "-f",
        "lavfi",
        "-i",
        if video {
            "testsrc2=size=96x64:rate=10:duration=1.2"
        } else {
            "sine=frequency=440:sample_rate=44100:duration=1.2"
        },
    ];
    if video {
        args.extend([
            "-f",
            "lavfi",
            "-i",
            "sine=frequency=440:sample_rate=44100:duration=1.2",
            "-c:v",
            codec,
            "-c:a",
            "pcm_s16le",
        ]);
    } else {
        args.extend(["-c:a", codec]);
    }
    s.args = args.into_iter().map(Into::into).collect();
    s.args.extend([
        "-threads".into(),
        "1".into(),
        "-y".into(),
        path.as_os_str().into(),
    ]);
    run_process(&s, &AtomicBool::new(false), &|_| {}).unwrap();
}
fn request(path: &Path, to: Format, out: &Path) -> Request {
    Request {
        inputs: vec![path.into()],
        to,
        output_dir: out.into(),
        options: Options::default(),
        conflict: Conflict::Rename,
    }
}

#[test]
fn media_probe_and_lossless_audio_round_trip() {
    let m = manager();
    if m.resolve(EngineId::Ffmpeg).unwrap().is_none() {
        eprintln!("SKIP media integration: FFmpeg missing");
        return;
    }
    let d = tempfile::tempdir().unwrap();
    let wav = d.path().join("-çalışma 文件.wav");
    fixture(&wav, false, "pcm_s16le");
    let info = inspect(&wav).unwrap();
    assert_eq!(info.format, Format::Wav);
    assert_eq!(
        info.media
            .as_ref()
            .unwrap()
            .audio()
            .unwrap()
            .sample_rate
            .as_deref(),
        Some("44100")
    );
    let r = convert(
        &request(&wav, Format::Flac, &d.path().join("out")),
        &AtomicBool::new(false),
    )
    .unwrap();
    assert!(r.lossless);
    assert_eq!(
        media::pcm_md5(&m, &wav, &AtomicBool::new(false)).unwrap(),
        media::pcm_md5(&m, &r.output, &AtomicBool::new(false)).unwrap()
    );
    let mp3 = convert(
        &request(&r.output, Format::Mp3, &d.path().join("mp3")),
        &AtomicBool::new(false),
    )
    .unwrap();
    assert_eq!(
        inspect(&mp3.output)
            .unwrap()
            .media
            .unwrap()
            .audio()
            .unwrap()
            .codec_name
            .as_deref(),
        Some("mp3")
    );
    let back = convert(
        &request(&mp3.output, Format::Flac, &d.path().join("back")),
        &AtomicBool::new(false),
    )
    .unwrap();
    assert!(back.message.contains("does not recover"));
}

#[test]
fn video_remux_transcode_gif_and_frames_are_verified() {
    let m = manager();
    if m.resolve(EngineId::Ffmpeg).unwrap().is_none() {
        eprintln!("SKIP media integration: FFmpeg missing");
        return;
    }
    let d = tempfile::tempdir().unwrap();
    let mkv = d.path().join("source.mkv");
    fixture(&mkv, true, "ffv1");
    let catalog = media::Catalog::discover(&m, &AtomicBool::new(false)).unwrap();
    let mut r = request(&mkv, Format::Mp4, &d.path().join("mp4"));
    let plan = media::plan(
        &inspect(&mkv).unwrap().media.unwrap(),
        r.to,
        &r.options.media,
        &catalog,
    )
    .unwrap();
    assert_eq!(plan.mode, media::Mode::Transcode);
    let mp4 = convert(&r, &AtomicBool::new(false)).unwrap();
    assert_eq!(
        inspect(&mp4.output)
            .unwrap()
            .media
            .unwrap()
            .video()
            .unwrap()
            .codec_name
            .as_deref(),
        Some("h264")
    );
    let mov = convert(
        &request(&mp4.output, Format::Mov, &d.path().join("mov")),
        &AtomicBool::new(false),
    )
    .unwrap();
    let p = media::plan(
        &inspect(&mov.output).unwrap().media.unwrap(),
        Format::Mp4,
        &r.options.media,
        &catalog,
    )
    .unwrap();
    assert_eq!(p.mode, media::Mode::Remux);
    convert(
        &request(&mov.output, Format::Mp4, &d.path().join("remux")),
        &AtomicBool::new(false),
    )
    .unwrap();
    let gif = convert(
        &request(&mp4.output, Format::Gif, &d.path().join("gif")),
        &AtomicBool::new(false),
    )
    .unwrap();
    assert_eq!(inspect(&gif.output).unwrap().format, Format::Gif);
    let audio = convert(
        &request(&mp4.output, Format::Wav, &d.path().join("audio")),
        &AtomicBool::new(false),
    )
    .unwrap();
    assert!(
        inspect(&audio.output)
            .unwrap()
            .media
            .unwrap()
            .video()
            .is_none()
    );
    r.inputs = vec![mp4.output];
    r.to = Format::Frames;
    r.output_dir = d.path().join("frames");
    r.options.media.frames_fps = 2.0;
    let frames = convert(&r, &AtomicBool::new(false)).unwrap();
    let names = fs::read_dir(frames.output)
        .unwrap()
        .map(|p| p.unwrap().path())
        .collect::<Vec<_>>();
    assert!((2..=3).contains(&names.len()));
    for p in names {
        assert_eq!(image::open(p).unwrap().width(), 96);
    }
}

#[test]
fn media_real_progress_cancel_and_output_cleanup() {
    let m = manager();
    if m.resolve(EngineId::Ffmpeg).unwrap().is_none() {
        eprintln!("SKIP media integration: FFmpeg missing");
        return;
    }
    let d = tempfile::tempdir().unwrap();
    let src = d.path().join("source.mkv");
    fixture(&src, true, "ffv1");
    let mut r = request(&src, Format::Frames, &d.path().join("out"));
    r.options.media.frames_fps = 30.0;
    let cancel = AtomicBool::new(false);
    let seen = std::sync::Mutex::new(Vec::new());
    let result = convert_with_progress(&r, &cancel, system_thread_budget(), 1, &|p| {
        seen.lock().unwrap().push(p);
        if p > 0 {
            cancel.store(true, Ordering::Release);
        }
    });
    assert!(matches!(result, Err(Error::Cancelled)));
    assert!(!seen.lock().unwrap().is_empty());
    assert!(
        fs::read_dir(&r.output_dir).unwrap().next().is_none(),
        "partial left after cancellation"
    );
    let lease = staging::FileStage::new(&r.output_dir).unwrap();
    assert!(lease.path().exists());
    drop(lease);
    assert!(fs::read_dir(&r.output_dir).unwrap().next().is_none());
}

#[test]
fn every_registered_media_target_has_working_defaults() {
    let m = manager();
    if m.resolve(EngineId::Ffmpeg).unwrap().is_none() {
        eprintln!("SKIP media targets: FFmpeg missing");
        return;
    }
    let d = tempfile::tempdir().unwrap();
    let src = d.path().join("input.mkv");
    fixture(&src, true, "ffv1");
    let c = media::Catalog::discover(&m, &AtomicBool::new(false)).unwrap();
    for to in Format::MEDIA {
        if !c.supports(to) {
            continue;
        }
        let r = request(&src, to, &d.path().join(format!("{to:?}")));
        let result = convert(&r, &AtomicBool::new(false));
        assert!(result.is_ok(), "{to:?}: {result:?}");
    }
}

#[test]
fn recovery_preserves_an_old_external_writer_lease() {
    let d = tempfile::tempdir().unwrap();
    let src = d.path().join("src.png");
    image::DynamicImage::new_rgb8(2, 2).save(&src).unwrap();
    let req = request(&src, Format::Jxl, d.path());
    let db = d.path().join("queue.sqlite");
    let q = Queue::open(&db).unwrap();
    q.enqueue(&req).unwrap();
    drop(q);
    let stage = staging::FileStage::new(d.path()).unwrap();
    fs::File::options()
        .write(true)
        .open(stage.path())
        .unwrap()
        .set_times(
            fs::FileTimes::new()
                .set_modified(std::time::SystemTime::now() - std::time::Duration::from_secs(700)),
        )
        .unwrap();
    let _q = Queue::open(&db).unwrap();
    assert!(stage.path().exists());
}
#[test]
fn selected_audio_stream_has_its_own_pcm_hash() {
    let m = manager();
    if m.resolve(EngineId::Ffmpeg).unwrap().is_none() {
        eprintln!("SKIP selected PCM stream: FFmpeg missing");
        return;
    }
    let d = tempfile::tempdir().unwrap();
    let input = d.path().join("two.mkv");
    let cancel = AtomicBool::new(false);
    let mut s = ProcessSpec::new(m.require(EngineId::Ffmpeg).unwrap());
    s.args = [
        "-v",
        "error",
        "-f",
        "lavfi",
        "-i",
        "sine=frequency=440:duration=1",
        "-f",
        "lavfi",
        "-i",
        "sine=frequency=880:duration=1",
        "-map",
        "0:a",
        "-map",
        "1:a",
        "-c:a",
        "pcm_s16le",
    ]
    .map(Into::into)
    .to_vec();
    s.args.push(input.clone().into_os_string());
    run_process(&s, &cancel, &|_| {}).unwrap();
    assert_ne!(
        media::pcm_md5_stream(&m, &input, Some(0), &cancel).unwrap(),
        media::pcm_md5_stream(&m, &input, Some(1), &cancel).unwrap()
    );
    let mut r = request(&input, Format::Flac, &d.path().join("out"));
    r.options.media.audio_stream = Some(1);
    let output = convert(&r, &cancel).unwrap();
    assert!(!output.lossless, "The unselected audio stream was dropped");
    assert!(
        output.message.contains("Dropped streams"),
        "{}",
        output.message
    );
    assert_eq!(
        media::pcm_md5_stream(&m, &input, Some(1), &cancel).unwrap(),
        media::pcm_md5(&m, &output.output, &cancel).unwrap()
    );
}
