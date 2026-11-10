use convertine_core::*;
use std::{fs, io::Cursor, path::Path, sync::atomic::AtomicBool, time::Instant};
fn fixture(manager: &external::EngineManager, args: &[&str], path: &Path) -> Result<()> {
    let mut spec = external::ProcessSpec::new(manager.require(external::EngineId::Ffmpeg)?);
    spec.args = args.iter().map(Into::into).collect();
    spec.args.push(path.as_os_str().into());
    spec.timeout = std::time::Duration::from_secs(300);
    external::run_process(&spec, &AtomicBool::new(false), &|_| {})?;
    Ok(())
}
fn batch(root: &Path, label: &str, requests: &[Request]) -> Result<()> {
    let q = Queue::open(&root.join(format!("{label}.sqlite")))?;
    let start = Instant::now();
    q.enqueue_many(requests)?;
    let enqueue = start.elapsed().as_secs_f64();
    let start = Instant::now();
    q.drain(4)?;
    let seconds = start.elapsed().as_secs_f64();
    let jobs = q.list()?;
    let failed = jobs.iter().filter(|j| j.state != "done").count();
    println!(
        "{}",
        serde_json::json!({"batch":label,"jobs":jobs.len(),"workers":4,"enqueue_seconds":enqueue,"conversion_seconds":seconds,"files_per_second":jobs.len() as f64/seconds,"failed":failed,"input_bytes":jobs.iter().filter_map(|j|j.result.as_ref().map(|r|r.input_bytes)).sum::<u64>(),"output_bytes":jobs.iter().filter_map(|j|j.result.as_ref().map(|r|r.output_bytes)).sum::<u64>()})
    );
    if failed > 0 {
        for j in jobs.iter().filter(|j| j.state != "done").take(5) {
            eprintln!("{:?}", j.error);
        }
        return Err(Error::Verification("Throughput batch failure".into()));
    }
    Ok(())
}
fn main() -> Result<()> {
    let d = tempfile::tempdir()?;
    let root = d.path();
    let input = root.join("input");
    fs::create_dir(&input)?;
    let manager = external::EngineManager::new(external::EngineManager::default_root()?);
    let image = image::DynamicImage::ImageRgb8(image::RgbImage::from_fn(64, 48, |x, y| {
        image::Rgb([(x * 4) as u8, (y * 5) as u8, (x + y) as u8])
    }));
    let mut png = Cursor::new(Vec::new());
    image
        .write_to(&mut png, image::ImageFormat::Png)
        .map_err(|e| Error::Input(e.to_string()))?;
    let mut jpeg = Cursor::new(Vec::new());
    image
        .write_to(&mut jpeg, image::ImageFormat::Jpeg)
        .map_err(|e| Error::Input(e.to_string()))?;
    let wav = input.join("fixture.wav");
    fixture(
        &manager,
        &[
            "-v",
            "error",
            "-f",
            "lavfi",
            "-i",
            "sine=frequency=440:duration=0.1",
            "-threads",
            "1",
            "-c:a",
            "pcm_s16le",
        ],
        &wav,
    )?;
    let wav = fs::read(wav)?;
    let mut requests = vec![];
    for i in 0..2000 {
        let (ext, to, bytes) = if i < 800 {
            ("png", Format::Webp, png.get_ref().clone())
        } else if i < 1200 {
            ("jpg", Format::Jxl, jpeg.get_ref().clone())
        } else if i < 1600 {
            (
                "csv",
                Format::Json,
                format!("name,value\nitem{i},{i}\n").into_bytes(),
            )
        } else if i < 1900 {
            (
                "json",
                Format::Yaml,
                format!(r#"{{"n":{i},"text":"Türkçe"}}"#).into_bytes(),
            )
        } else {
            ("wav", Format::Flac, wav.clone())
        };
        let file = input.join(format!("{i}.{ext}"));
        fs::write(&file, bytes)?;
        requests.push(Request {
            inputs: vec![file],
            to,
            output_dir: root.join("small-output"),
            options: Options {
                lossless: to == Format::Webp,
                ..Default::default()
            },
            conflict: Conflict::Rename,
        });
    }
    batch(root, "mixed-2000", &requests)?;
    let video = input.join("large.mkv");
    fixture(
        &manager,
        &[
            "-v",
            "error",
            "-f",
            "lavfi",
            "-i",
            "testsrc2=size=1920x1080:rate=24:duration=10",
            "-c:v",
            "ffv1",
            "-threads",
            "2",
        ],
        &video,
    )?;
    let pcm = input.join("large.wav");
    fixture(
        &manager,
        &[
            "-v",
            "error",
            "-f",
            "lavfi",
            "-i",
            "sine=frequency=550:sample_rate=96000:duration=300",
            "-ac",
            "2",
            "-c:a",
            "pcm_s24le",
            "-threads",
            "1",
        ],
        &pcm,
    )?;
    let h264 = input.join("large.mov");
    fixture(
        &manager,
        &[
            "-v",
            "error",
            "-f",
            "lavfi",
            "-i",
            "testsrc2=size=1920x1080:rate=30:duration=30",
            "-c:v",
            "libx264",
            "-preset",
            "ultrafast",
            "-crf",
            "18",
            "-threads",
            "2",
        ],
        &h264,
    )?;
    let large = [
        (video, Format::Mp4),
        (pcm, Format::Flac),
        (h264, Format::Mp4),
    ]
    .into_iter()
    .map(|(input, to)| Request {
        inputs: vec![input],
        to,
        output_dir: root.join("large-output"),
        options: Options::default(),
        conflict: Conflict::Rename,
    })
    .collect::<Vec<_>>();
    batch(root, "large-media-3", &large)?;
    Ok(())
}
